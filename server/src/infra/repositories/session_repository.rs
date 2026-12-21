use std::sync::Arc;

use chrono::NaiveDateTime;
use diesel::deserialize::Queryable;
use diesel::upsert::excluded;
use diesel::{
    ExpressionMethods, Insertable, OptionalExtension, QueryDsl, RunQueryDsl, Selectable,
    SelectableHelper,
};
use secrecy::{ExposeSecret, SecretBox};
use serde::{Deserialize, Serialize};
use tracing::instrument;
use uuid::Uuid;

use crate::domain::models::session::SessionId;
use crate::domain::models::session::{ProviderSessionId, Session};
use crate::domain::models::user::{User, UserId};
use crate::infra::db::schema::{sessions, users};
use crate::infra::errors::{map_infra_error, InfraError};
use crate::infra::repositories::user_repository;
use crate::utils::crypto::{self, KEY_LEN};

#[derive(Serialize, Queryable, Selectable)]
#[diesel(table_name = sessions)]
#[diesel(check_for_backend(diesel::pg::Pg))]
struct SessionDb {
    id: Uuid,
    user_id: Uuid,
    provider_sid: String,
    access_token: Vec<u8>,
    refresh_token: Vec<u8>,
    cookie_token_hash: String,
    created_at: NaiveDateTime,
    expires_at: NaiveDateTime,
}

#[derive(Deserialize, Insertable)]
#[diesel(table_name = sessions)]
struct UpsertSession {
    provider_sid: String,
    user_id: Uuid,
    access_token: Vec<u8>,
    refresh_token: Vec<u8>,
    cookie_token_hash: String,
    expires_at: NaiveDateTime,
}

#[derive(Clone)]
pub struct SessionRepository {
    encryption_key: Arc<SecretBox<[u8; KEY_LEN]>>,
}

impl SessionRepository {
    pub fn new(encryption_key: Arc<SecretBox<[u8; KEY_LEN]>>) -> Self {
        Self { encryption_key }
    }

    fn encrypt_token(&self, token: &SecretBox<str>) -> Result<Vec<u8>, InfraError> {
        crypto::encrypt(token.expose_secret().as_bytes(), &self.encryption_key)
    }

    fn decrypt_token(&self, bytes: &[u8]) -> Result<SecretBox<str>, InfraError> {
        let decrypted = crypto::decrypt(bytes, &self.encryption_key)?;
        String::from_utf8(decrypted)
            .map(|decrypted| SecretBox::from(decrypted))
            .map_err(|e| InfraError::InternalServerError(e.to_string()))
    }

    fn session_from_db(&self, db: SessionDb) -> Result<Session, InfraError> {
        Ok(Session {
            id: SessionId(db.id),
            user_id: UserId(db.user_id),
            provider_sid: ProviderSessionId(db.provider_sid),
            access_token: self.decrypt_token(&db.access_token)?,
            refresh_token: self.decrypt_token(&db.refresh_token)?,
            created_at: db.created_at,
            expires_at: db.expires_at,
        })
    }

    #[instrument(
        level = "debug",
        skip(self, pool, access_token, refresh_token, cookie_token)
    )]
    #[allow(clippy::too_many_arguments)]
    pub async fn upsert(
        &self,
        pool: &deadpool_diesel::postgres::Pool,
        provider_sid: &str,
        user_id: Uuid,
        access_token: &SecretBox<str>,
        refresh_token: &SecretBox<str>,
        cookie_token: &SecretBox<str>,
        expires_at: NaiveDateTime,
    ) -> Result<Session, InfraError> {
        let sid_owned = provider_sid.to_string();
        let at_bytes = self.encrypt_token(access_token)?;
        let rt_bytes = self.encrypt_token(refresh_token)?;
        let cookie_hash = crypto::sha256_hex(cookie_token.expose_secret().as_bytes());

        let conn = pool.get().await.map_err(map_infra_error)?;
        let res = conn
            .interact(move |conn| {
                diesel::insert_into(sessions::table)
                    .values(UpsertSession {
                        provider_sid: sid_owned,
                        user_id,
                        access_token: at_bytes,
                        refresh_token: rt_bytes,
                        cookie_token_hash: cookie_hash,
                        expires_at,
                    })
                    .on_conflict(sessions::provider_sid)
                    .do_update()
                    .set((
                        sessions::user_id.eq(excluded(sessions::user_id)),
                        sessions::access_token.eq(excluded(sessions::access_token)),
                        sessions::refresh_token.eq(excluded(sessions::refresh_token)),
                        sessions::cookie_token_hash.eq(excluded(sessions::cookie_token_hash)),
                        sessions::expires_at.eq(excluded(sessions::expires_at)),
                    ))
                    .returning(SessionDb::as_returning())
                    .get_result(conn)
            })
            .await
            .map_err(map_infra_error)?
            .map_err(map_infra_error)?;

        self.session_from_db(res)
    }

    #[instrument(level = "debug", skip(self, pool))]
    pub async fn find_by_provider_sid(
        &self,
        pool: &deadpool_diesel::postgres::Pool,
        provider_sid: &ProviderSessionId,
    ) -> Result<Option<Session>, InfraError> {
        let sid_owned = provider_sid.0.clone();
        let conn = pool.get().await.map_err(map_infra_error)?;
        let res = conn
            .interact(move |conn| {
                sessions::table
                    .filter(sessions::provider_sid.eq(sid_owned))
                    .select(SessionDb::as_select())
                    .get_result::<SessionDb>(conn)
                    .optional()
            })
            .await
            .map_err(map_infra_error)?
            .map_err(map_infra_error)?;

        match res {
            Some(db) => Ok(Some(self.session_from_db(db)?)),
            None => Ok(None),
        }
    }

    #[instrument(level = "debug", skip(self, pool, cookie_token))]
    pub async fn find_by_cookie_token(
        &self,
        pool: &deadpool_diesel::postgres::Pool,
        cookie_token: &SecretBox<str>,
    ) -> Result<Option<(Session, User)>, InfraError> {
        let hash = crypto::sha256_hex(cookie_token.expose_secret().as_bytes());
        let conn = pool.get().await.map_err(map_infra_error)?;
        let res = conn
            .interact(move |conn| {
                sessions::table
                    .inner_join(users::table)
                    .filter(sessions::cookie_token_hash.eq(hash))
                    .select((SessionDb::as_select(), user_repository::UserDb::as_select()))
                    .get_result::<(SessionDb, user_repository::UserDb)>(conn)
                    .optional()
            })
            .await
            .map_err(map_infra_error)?
            .map_err(map_infra_error)?;

        match res {
            Some((db, user)) => Ok(Some((self.session_from_db(db)?, user.into()))),
            None => Ok(None),
        }
    }
}

#[instrument(level = "debug", skip(pool))]
pub async fn delete_expired(pool: &deadpool_diesel::postgres::Pool) -> Result<usize, InfraError> {
    let conn = pool.get().await.map_err(map_infra_error)?;
    let res = conn
        .interact(|conn| {
            diesel::delete(sessions::table.filter(sessions::expires_at.lt(diesel::dsl::now)))
                .execute(conn)
        })
        .await
        .map_err(map_infra_error)?
        .map_err(map_infra_error)?;

    Ok(res)
}

#[cfg(test)]
mod integration {
    use std::sync::Arc;

    use chacha20poly1305::aead::Generate;
    use chacha20poly1305::Key;
    use deadpool_diesel::postgres::{Manager, Pool};
    use deadpool_diesel::Runtime;
    use diesel_migrations::{embed_migrations, EmbeddedMigrations, MigrationHarness};
    use secrecy::SecretBox;
    use tokio::sync::OnceCell;
    use uuid::Uuid;

    use crate::infra::repositories::session_repository::SessionRepository;
    use crate::infra::repositories::user_repository;
    use crate::utils::crypto::{self, KEY_LEN};

    const MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations/");

    static TEST_POOL: OnceCell<Pool> = OnceCell::const_new();

    fn test_db_url() -> String {
        std::env::var("TEST_DATABASE_URL")
            .unwrap_or_else(|_| "postgres://chiroo:1234@127.0.0.1/chiroo_tests".to_string())
    }

    async fn get_or_create_test_pool() -> Pool {
        TEST_POOL
            .get_or_init(|| async {
                let manager = Manager::new(test_db_url(), Runtime::Tokio1);
                let pool = Pool::builder(manager)
                    .build()
                    .expect("Failed to create test pool");

                let conn = pool.get().await.expect("Failed to get connection");
                conn.interact(|conn| conn.run_pending_migrations(MIGRATIONS).map(|_| ()))
                    .await
                    .expect("interact failed")
                    .expect("migrations failed");

                pool
            })
            .await
            .clone()
    }

    fn make_repo() -> SessionRepository {
        let key: Key = Key::try_generate().unwrap();
        let key_arr: [u8; KEY_LEN] = key.into();
        SessionRepository::new(Arc::new(SecretBox::new(Box::new(key_arr))))
    }

    #[tokio::test]
    #[ignore = "requires Postgres"]
    async fn upsert_then_find_by_cookie_token_and_rotate() {
        let pool = get_or_create_test_pool().await;
        let repo = make_repo();

        let sso_id = format!("sess-test-{}", Uuid::new_v4());
        let username = sso_id.clone();
        let user = user_repository::upsert(&pool, &sso_id, "oidc", None, &username, None, None)
            .await
            .expect("user upsert failed");

        let access_token = SecretBox::from("test-access-token".to_string());
        let refresh_token = SecretBox::from("test-refresh-token".to_string());
        let cookie_token = crypto::random_token().expect("random token");
        let now = chrono::DateTime::from_timestamp(chrono::Utc::now().timestamp(), 0)
            .expect("valid timestamp")
            .naive_utc();
        let expires_at = now + chrono::Duration::hours(1);

        let session = repo
            .upsert(
                &pool,
                "provider-sid-test",
                user.id,
                &access_token,
                &refresh_token,
                &cookie_token,
                expires_at,
            )
            .await
            .expect("session upsert failed");

        let (found, found_user) = repo
            .find_by_cookie_token(&pool, &cookie_token)
            .await
            .expect("find failed")
            .expect("session not found by cookie token");
        assert_eq!(found.id.0, session.id.0);
        assert_eq!(found.user_id.0, user.id);
        assert_eq!(found_user.id.0, user.id);
        assert!(!found_user.locked, "a newly created user is not locked");
        assert!(!found_user.admin, "a newly created user is not an admin");

        let other_token = crypto::random_token().expect("random token");
        let missing = repo
            .find_by_cookie_token(&pool, &other_token)
            .await
            .expect("find failed");
        assert!(missing.is_none(), "unexpected session for an unknown token");

        let rotated_token = crypto::random_token().expect("random token");
        let rotated = repo
            .upsert(
                &pool,
                "provider-sid-test",
                user.id,
                &access_token,
                &refresh_token,
                &rotated_token,
                expires_at,
            )
            .await
            .expect("session re-upsert failed");

        let stale = repo
            .find_by_cookie_token(&pool, &cookie_token)
            .await
            .expect("find failed");
        assert!(stale.is_none(), "stale cookie token must not resolve");

        let (found, _) = repo
            .find_by_cookie_token(&pool, &rotated_token)
            .await
            .expect("find failed")
            .expect("rotated session not found");
        assert_eq!(found.id.0, rotated.id.0);

        // The join must surface the owner's locked flag: lock the user and
        // the same session lookup reports locked = true.
        user_repository::set_locked(&pool, user.id, true)
            .await
            .expect("set_locked failed")
            .expect("user row missing");
        let (_, locked_user) = repo
            .find_by_cookie_token(&pool, &rotated_token)
            .await
            .expect("find failed")
            .expect("session not found after locking");
        assert!(locked_user.locked, "locked flag must come through the join");

        // The admin flag comes through the same join: promote the user and
        // the session lookup reports admin = true.
        user_repository::set_admin(&pool, user.id, true)
            .await
            .expect("set_admin failed")
            .expect("user row missing");
        let (_, admin_user) = repo
            .find_by_cookie_token(&pool, &rotated_token)
            .await
            .expect("find failed")
            .expect("session not found after promoting");
        assert!(admin_user.admin, "admin flag must come through the join");

        user_repository::delete_user(&pool, user.id)
            .await
            .expect("delete_user failed");
    }
}
