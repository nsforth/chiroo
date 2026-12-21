use std::sync::Arc;
use std::time::Duration;
use tokio::sync::OnceCell;
use tracing::{debug, info, instrument, warn, Instrument, Span};

use deadpool_diesel::postgres::Pool;
use secrecy::{ExposeSecret, SecretBox};

use crate::config::OidcConfig;
use crate::domain::models::auth_user::AuthUser;
use crate::domain::models::session::Session;
use crate::domain::models::user::User;
use crate::errors::AppError;
use crate::infra::clients::oidc_client::{AccessTokenClaims, OidcClient, TokenStatus};
use crate::infra::errors::InfraError;
use crate::infra::repositories::session_repository::{self, SessionRepository};
use crate::infra::repositories::user_repository;
use crate::operation_result::OperationResult;
use crate::utils::crypto;

pub enum AuthResult {
    Valid(AuthUser),
    Refreshed(AuthUser, SecretBox<str>),
    Expired,
    Invalid,
    Locked,
}

impl OperationResult for AuthResult {
    fn is_success(&self) -> bool {
        matches!(self, AuthResult::Valid(_) | AuthResult::Refreshed(_, _))
    }

    fn status(&self) -> &'static str {
        match self {
            AuthResult::Locked => "user_locked",
            _ => {
                if self.is_success() {
                    "success"
                } else {
                    "failed"
                }
            },
        }
    }
}

impl std::fmt::Display for AuthResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AuthResult::Valid(_) => write!(f, "valid"),
            AuthResult::Refreshed(_, _) => write!(f, "refreshed"),
            AuthResult::Expired => write!(f, "expired"),
            AuthResult::Invalid => write!(f, "invalid"),
            AuthResult::Locked => write!(f, "locked"),
        }
    }
}

#[derive(Clone)]
pub struct AuthService {
    oidc_config: OidcConfig,
    oidc_client: Arc<OnceCell<OidcClient>>,
    pool: Pool,
    session_repo: SessionRepository,
}

impl AuthService {
    pub fn new(session_repo: SessionRepository, oidc_config: OidcConfig, pool: Pool) -> Self {
        Self {
            oidc_config,
            oidc_client: Arc::new(OnceCell::new()),
            pool,
            session_repo,
        }
    }

    async fn get_client(&self) -> Result<&OidcClient, AppError> {
        self.oidc_client
            .get_or_try_init(|| async { OidcClient::new(&self.oidc_config).await })
            .await
    }

    #[instrument(skip(self))]
    pub fn start_background_jobs(self, cleanup_interval: Duration) {
        let span = Span::current();
        tokio::spawn(
            async move {
                let mut interval = tokio::time::interval(cleanup_interval);
                loop {
                    interval.tick().await;
                    if let Err(e) = self.cleanup_expired().await {
                        warn!(error = e.to_string(), status = "cleanup_failed");
                    }
                }
            }
            .instrument(span),
        );
    }

    #[instrument(skip(self))]
    pub async fn build_login_url(&self, redirect: String) -> Result<String, AppError> {
        let client = self.get_client().await?;
        let result = client.build_auth_url(&redirect)?;
        let url = result.url.to_string();
        info!(status = "success");
        Ok(url)
    }

    #[cached::cached(
        ttl_secs = 10,
        max_size = 10_000,
        key = "String",
        convert = r#"{ crypto::sha256_hex(cookie_token.expose_secret().as_bytes()) }"#,
        in_impl = true
    )]
    async fn lookup_session(
        &self,
        cookie_token: &SecretBox<str>,
    ) -> Result<Option<(Session, User)>, InfraError> {
        debug!(status = "cache_miss");
        self.session_repo
            .find_by_cookie_token(&self.pool, cookie_token)
            .await
    }

    #[cached::cached(
        ttl_secs = 10,
        max_size = 10_000,
        key = "String",
        convert = r#"{ sub.to_string() }"#,
        in_impl = true
    )]
    async fn lookup_user_by_sso_id(&self, sub: &str) -> Result<Option<User>, InfraError> {
        debug!(sso_id = %sub, status = "cache_miss");
        Ok(user_repository::find_by_sso_id(&self.pool, sub)
            .await?
            .map(Into::into))
    }

    #[instrument(skip(self))]
    pub async fn verify_or_refresh(&self, cookie_token: &SecretBox<str>) -> AuthResult {
        let result = match self.lookup_session(cookie_token).await {
            Ok(Some((session, user))) => {
                if user.locked {
                    AuthResult::Locked
                } else {
                    match self.verify_access_token(&session.access_token).await {
                        TokenStatus::Valid(_) => AuthResult::Valid(AuthUser {
                            user,
                            session_id: Some(session.id.0.to_string()),
                        }),
                        TokenStatus::Expired(_) => {
                            match self.refresh_session(session, user).await {
                                Ok((new_cookie_token, auth_user)) => {
                                    AuthResult::Refreshed(auth_user, new_cookie_token)
                                },
                                Err(e) => {
                                    warn!(error = e.to_string(), status = "refresh_failed");
                                    AuthResult::Expired
                                },
                            }
                        },
                        TokenStatus::Invalid(reason) => {
                            warn!(error = reason, status = "invalid_token");
                            AuthResult::Invalid
                        },
                    }
                }
            },
            Ok(None) => {
                warn!(status = "not_found");
                AuthResult::Invalid
            },
            Err(e) => {
                warn!(error = e.to_string(), status = "session_lookup_failed");
                AuthResult::Invalid
            },
        };
        // Valid/refreshed auth is routine and goes to debug; failures stay at warn.
        if result.is_success() {
            debug!(auth_result = %result, status = result.status());
        } else {
            warn!(auth_result = %result, status = result.status());
        }
        result
    }

    /// Verify a stateless Bearer credential (OpenAI-compatible and public API).
    /// Resolves the user strictly by `users.sso_id = sub`. No session lookup,
    /// no refresh, no cookies: the returned `AuthUser` has no `session_id`.
    #[instrument(skip(self, token))]
    pub async fn verify_api_token(&self, token: &SecretBox<str>) -> Result<AuthUser, AppError> {
        let client = self.get_client().await?;
        let claims = match client.verify_access_token(token).await {
            TokenStatus::Valid(claims) => claims,
            other => {
                warn!(error = format!("{other:?}"), status = "failed");
                return Err(AppError::Unauthorized);
            },
        };
        let user = match self.lookup_user_by_sso_id(&claims.sub).await {
            Ok(Some(user)) => user,
            Ok(None) => {
                warn!(sso_id = %claims.sub, status = "user_not_found");
                return Err(AppError::Unauthorized);
            },
            Err(e) => return Err(e.into()),
        };
        if user.locked {
            warn!(sso_id = %claims.sub, status = "user_locked");
            return Err(AppError::Unauthorized);
        }
        let result = Ok(AuthUser {
            user,
            session_id: None,
        });
        match &result {
            Ok(_) => info!(status = result.status()),
            Err(e) => warn!(error = e.to_string(), status = result.status()),
        }
        result
    }

    #[instrument(skip(self, code, state))]
    pub async fn handle_callback(
        &self,
        code: &str,
        state: &str,
    ) -> Result<(String, SecretBox<str>, AuthUser), AppError> {
        let client = self.get_client().await?;
        let result = client.exchange_code(code, state).await?;

        let (sub, sid, name, preferred_username, email, picture) =
            if let Some(ref claims) = result.id_claims {
                (
                    claims.sub.clone(),
                    claims.sid.clone(),
                    claims.name.clone(),
                    claims.preferred_username.clone(),
                    claims.email.clone(),
                    claims.picture.clone(),
                )
            } else {
                return Err(AppError::OidcError("No ID claims in token exchange".into()));
            };

        let username = match preferred_username.as_ref().or(email.as_ref()) {
            Some(username) => username.clone(),
            None => format!("user_{sub}"),
        };

        let user: User = user_repository::upsert(
            &self.pool,
            &sub,
            "oidc",
            name.as_deref(),
            &username,
            email.as_deref(),
            picture.as_deref(),
        )
        .await?
        .into();

        if user.locked {
            warn!(sso_id = %sub, status = "user_locked");
            return Err(AppError::Unauthorized);
        }

        let cookie_token = crypto::random_token().map_err(AppError::from)?;

        let session = self
            .session_repo
            .upsert(
                &self.pool,
                &sid,
                user.id.0,
                &result.access_token,
                &result.refresh_token,
                &cookie_token,
                result.session_expires_at,
            )
            .await?;

        self.touch_last_login(session.user_id.0).await;

        let auth_user = AuthUser {
            user,
            session_id: Some(session.id.0.to_string()),
        };

        info!(status = "success");
        Ok((result.redirect_url, cookie_token, auth_user))
    }

    async fn refresh_session(
        &self,
        session: Session,
        user: User,
    ) -> Result<(SecretBox<str>, AuthUser), AppError> {
        let client = self.get_client().await?;
        let result = client.refresh_token(&session.refresh_token).await?;

        let claims = match self.verify_access_token(&result.access_token).await {
            TokenStatus::Valid(claims) => claims,
            _ => return Err(AppError::Unauthorized),
        };
        let Some(new_sid) = claims.sid else {
            return Err(AppError::Unauthorized);
        };

        let cookie_token = crypto::random_token().map_err(AppError::from)?;

        self.session_repo
            .upsert(
                &self.pool,
                &new_sid,
                session.user_id.0,
                &result.access_token,
                &result.refresh_token,
                &cookie_token,
                result.session_expires_at,
            )
            .await?;

        self.touch_last_login(session.user_id.0).await;

        let auth_user = AuthUser {
            user,
            session_id: Some(session.id.0.to_string()),
        };

        Ok((cookie_token, auth_user))
    }

    /// Best-effort `users.last_login_at` update after a successful session
    /// upsert (login or refresh). A failure here must not break authentication.
    async fn touch_last_login(&self, user_id: uuid::Uuid) {
        let at = chrono::Utc::now().naive_utc();
        if let Err(e) = user_repository::set_last_login(&self.pool, user_id, at).await {
            warn!(error = e.to_string(), status = "last_login_update_failed");
        }
    }

    async fn verify_access_token(&self, token: &SecretBox<str>) -> TokenStatus<AccessTokenClaims> {
        match self.get_client().await {
            Ok(client) => client.verify_access_token(token).await,
            Err(e) => TokenStatus::Invalid(e.to_string()),
        }
    }

    #[instrument(skip(self))]
    pub async fn cleanup_expired(&self) -> Result<usize, AppError> {
        let result = session_repository::delete_expired(&self.pool)
            .await
            .map_err(AppError::from);
        match &result {
            Ok(count) if *count > 0usize => info!(deleted = count, status = result.status()),
            // Nothing expired: routine, debug only.
            Ok(count) => debug!(deleted = count, status = result.status()),
            Err(e) => warn!(error = e.to_string(), status = result.status()),
        }
        result
    }
}
