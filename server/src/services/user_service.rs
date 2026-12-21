use tracing::{info, instrument, warn};

use deadpool_diesel::postgres::Pool;

use crate::domain::models::user::{
    CreateUser, SortDirection, UpdateUser, User, UserId, UserSortField,
};
use crate::errors::AppError;
use crate::infra::repositories::user_repository;
use crate::operation_result::OperationResult;

#[derive(Clone)]
pub struct UserService {
    pool: Pool,
}

impl UserService {
    pub fn new(pool: Pool) -> Self {
        Self { pool }
    }

    #[instrument(skip(self))]
    pub async fn get_user(&self, user_id: UserId) -> Result<User, AppError> {
        let result = user_repository::find_by_id(&self.pool, user_id.0)
            .await?
            .map(Into::into)
            .ok_or_else(|| AppError::NotFound("User not found".into()));
        match &result {
            Ok(_) => info!(status = result.status()),
            Err(e) => warn!(error = e.to_string(), status = result.status()),
        }
        result
    }

    #[instrument(skip(self))]
    pub async fn get_user_by_username(&self, username: &str) -> Result<User, AppError> {
        let result = user_repository::find_by_username(&self.pool, username)
            .await?
            .map(Into::into)
            .ok_or_else(|| AppError::NotFound("User not found".into()));
        match &result {
            Ok(_) => info!(status = result.status()),
            Err(e) => warn!(error = e.to_string(), status = result.status()),
        }
        result
    }

    /// Paginated user list for the admin panel: optional case-insensitive
    /// substring search over username, name, email and SSO id, plus a single
    /// sort column with direction. `page_size` is clamped to 1..=100.
    #[instrument(skip(self))]
    pub async fn list_users(
        &self,
        page: u32,
        page_size: u32,
        query: Option<String>,
        sort_field: UserSortField,
        sort_dir: SortDirection,
    ) -> Result<(Vec<User>, i64), AppError> {
        let page_size = page_size.clamp(1, 100) as i64;
        let offset = (page.saturating_sub(1) as i64) * page_size;
        let result = user_repository::list_paginated(
            &self.pool, query, sort_field, sort_dir, page_size, offset,
        )
        .await
        .map(|(rows, total)| {
            let users = rows.into_iter().map(User::from).collect::<Vec<User>>();
            (users, total)
        })
        .map_err(AppError::from);
        match &result {
            Ok((users, total)) => {
                info!(count = users.len(), total = total, status = result.status())
            },
            Err(e) => warn!(error = e.to_string(), status = result.status()),
        }
        result
    }

    /// Create or update a user by SSO identity (upsert on users.sso_id).
    /// Users are always created as non-admins; the admin flag is granted
    /// exclusively through `set_admin`.
    #[instrument(skip(self, sso_id, username))]
    pub async fn create_user(
        &self,
        sso_id: &str,
        sso_provider: &str,
        username: &str,
        name: Option<&str>,
        email: Option<&str>,
    ) -> Result<User, AppError> {
        let result: Result<User, AppError> = match user_repository::upsert(
            &self.pool,
            sso_id,
            sso_provider,
            name,
            username,
            email,
            None,
        )
        .await
        {
            Ok(db) => Ok(User::from(db)),
            Err(error) => Err(error.into()),
        };
        match &result {
            Ok(user) => info!(user_id = %user.id.0, status = result.status()),
            Err(e) => warn!(error = e.to_string(), status = result.status()),
        }
        result
    }

    #[instrument(skip(self))]
    pub async fn delete_user(&self, user_id: UserId, purge_chats: bool) -> Result<(), AppError> {
        let result: Result<(), AppError> = async {
            let target = user_repository::find_by_id(&self.pool, user_id.0)
                .await?
                .map(User::from)
                .ok_or_else(|| AppError::NotFound("User not found".into()))?;
            if target.admin {
                return Err(AppError::BadRequest(
                    "admin users cannot be deleted; demote the user first".to_string(),
                ));
            }
            let deleted = if purge_chats {
                user_repository::delete_user_with_chats(&self.pool, user_id.0).await
            } else {
                user_repository::delete_user(&self.pool, user_id.0).await
            };
            match deleted {
                Ok(true) => Ok(()),
                Ok(false) => Err(AppError::NotFound("User not found".into())),
                Err(e) => Err(AppError::from(e)),
            }
        }
        .await;
        match &result {
            Ok(()) => info!(purge_chats = purge_chats, status = result.status()),
            Err(e) => warn!(
                purge_chats = purge_chats,
                error = e.to_string(),
                status = result.status()
            ),
        }
        result
    }

    #[instrument(skip(self))]
    pub async fn set_admin(&self, user_id: UserId, admin: bool) -> Result<User, AppError> {
        let result = user_repository::set_admin(&self.pool, user_id.0, admin)
            .await?
            .map(Into::into)
            .ok_or_else(|| AppError::NotFound("User not found".into()));
        match &result {
            Ok(_) => info!(admin = admin, status = result.status()),
            Err(e) => warn!(error = e.to_string(), status = result.status()),
        }
        result
    }

    #[instrument(skip(self))]
    pub async fn set_locked(&self, user_id: UserId, locked: bool) -> Result<User, AppError> {
        let result: Result<User, AppError> = async {
            let target = user_repository::find_by_id(&self.pool, user_id.0)
                .await?
                .map(User::from)
                .ok_or_else(|| AppError::NotFound("User not found".into()))?;
            if target.admin {
                return Err(AppError::BadRequest(
                    "admin users cannot be locked; demote the user first".to_string(),
                ));
            }
            user_repository::set_locked(&self.pool, user_id.0, locked)
                .await?
                .map(Into::into)
                .ok_or_else(|| AppError::NotFound("User not found".into()))
        }
        .await;
        match &result {
            Ok(_) => info!(locked = locked, status = result.status()),
            Err(e) => warn!(
                locked = locked,
                error = e.to_string(),
                status = result.status()
            ),
        }
        result
    }

    #[instrument(skip(self, user))]
    pub async fn create_user_for_admin(&self, user: CreateUser) -> Result<User, AppError> {
        let result: Result<User, AppError> = async {
            let db = user_repository::insert(
                &self.pool,
                &user.sso_id,
                "oidc",
                user.name.as_deref(),
                &user.username,
                user.email.as_deref(),
                user.avatar_url.as_deref(),
            )
            .await?;
            Ok(User::from(db))
        }
        .await;
        match &result {
            Ok(user) => info!(user_id = %user.id.0, status = result.status()),
            Err(e) => warn!(error = e.to_string(), status = result.status()),
        }
        result
    }

    #[instrument(skip(self, update))]
    pub async fn update_user(&self, user_id: UserId, update: UpdateUser) -> Result<User, AppError> {
        let result: Result<User, AppError> = async {
            let target = user_repository::find_by_id(&self.pool, user_id.0)
                .await?
                .map(User::from)
                .ok_or_else(|| AppError::NotFound("User not found".into()))?;
            if target.admin {
                return Err(AppError::BadRequest(
                    "admin users cannot be edited; demote the user first".to_string(),
                ));
            }
            let db = user_repository::update_profile(&self.pool, user_id.0, update).await?;
            db.map(User::from)
                .ok_or_else(|| AppError::NotFound("User not found".into()))
        }
        .await;
        match &result {
            Ok(_) => info!(status = result.status()),
            Err(e) => warn!(error = e.to_string(), status = result.status()),
        }
        result
    }
}

#[cfg(test)]
mod integration {
    use deadpool_diesel::postgres::{Manager, Pool};
    use deadpool_diesel::Runtime;
    use diesel_migrations::{embed_migrations, EmbeddedMigrations, MigrationHarness};
    use tokio::sync::OnceCell;
    use uuid::Uuid;

    use crate::domain::models::chat::ChatId;
    use crate::infra::errors::InfraError;
    use crate::infra::repositories::{chat_repository, user_repository};

    use super::*;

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

    fn make_service(pool: &Pool) -> UserService {
        UserService::new(pool.clone())
    }

    #[tokio::test]
    #[ignore = "requires Postgres"]
    async fn create_user_upserts_by_sso_id() {
        let pool = get_or_create_test_pool().await;
        let service = make_service(&pool);
        let sso_id = format!("test-{}", Uuid::new_v4());

        let uname = format!("jane-{}", sso_id);
        let renamed = format!("jane-doe-{}", sso_id);

        let user = service
            .create_user(
                &sso_id,
                "oidc",
                &uname,
                Some("Jane Doe"),
                Some("jane@example.com"),
            )
            .await
            .expect("create_user");
        assert_eq!(user.username, uname);
        assert_eq!(user.name.as_deref(), Some("Jane Doe"));
        assert_eq!(user.email.as_deref(), Some("jane@example.com"));
        assert!(!user.admin, "create_user must create a non-admin");

        let updated = service
            .create_user(&sso_id, "oidc", &renamed, None, None)
            .await
            .expect("upsert");
        assert_eq!(
            updated.id.0, user.id.0,
            "upsert should keep the same user id"
        );
        assert_eq!(
            updated.username, renamed,
            "second call should update username"
        );
        assert_eq!(updated.name, None, "second call should update name");
        assert!(!updated.admin, "upsert must not change the admin flag");

        let elevated = service.set_admin(user.id, true).await.expect("set_admin");
        assert!(elevated.admin, "set_admin must grant admin access");

        let after_upsert = service
            .create_user(&sso_id, "oidc", &renamed, None, None)
            .await
            .expect("upsert after elevation");
        assert!(
            after_upsert.admin,
            "an upsert (e.g. login) must not revoke admin access"
        );

        // Demote before cleanup: admin users are protected from deletion.
        service
            .set_admin(user.id, false)
            .await
            .expect("demote for cleanup");
        service
            .delete_user(user.id, false)
            .await
            .expect("delete_user");
        assert!(
            user_repository::find_by_id(&pool, user.id.0)
                .await
                .expect("find_by_id")
                .is_none(),
            "user should be gone after cleanup"
        );
    }

    #[tokio::test]
    #[ignore = "requires Postgres"]
    async fn delete_user_without_purge_keeps_chats() {
        let pool = get_or_create_test_pool().await;
        let service = make_service(&pool);
        let sso_id = format!("test-{}", Uuid::new_v4());

        let user = service
            .create_user(&sso_id, "oidc", &format!("keep-{}", sso_id), None, None)
            .await
            .expect("create_user");

        let chat = chat_repository::insert(
            &pool,
            chat_repository::NewChatDb::new(user.id.0, Some("Chat".into())),
        )
        .await
        .expect("insert chat");

        service
            .delete_user(user.id, false)
            .await
            .expect("delete_user");
        assert!(
            user_repository::find_by_id(&pool, user.id.0)
                .await
                .expect("find_by_id")
                .is_none(),
            "user should be gone"
        );
        assert!(
            chat_repository::get_by_id(&pool, ChatId(chat.id), user.clone())
                .await
                .expect("get_by_id")
                .is_some(),
            "chat should survive a non-purge delete"
        );

        let _ = chat_repository::delete(&pool, ChatId(chat.id), user.id).await;
    }

    #[tokio::test]
    #[ignore = "requires Postgres"]
    async fn delete_user_with_purge_removes_chats() {
        let pool = get_or_create_test_pool().await;
        let service = make_service(&pool);
        let sso_id = format!("test-{}", Uuid::new_v4());

        let user = service
            .create_user(&sso_id, "oidc", &format!("purge-{}", sso_id), None, None)
            .await
            .expect("create_user");

        let chat = chat_repository::insert(
            &pool,
            chat_repository::NewChatDb::new(user.id.0, Some("Chat".into())),
        )
        .await
        .expect("insert chat");

        service
            .delete_user(user.id, true)
            .await
            .expect("delete_user");
        assert!(
            user_repository::find_by_id(&pool, user.id.0)
                .await
                .expect("find_by_id")
                .is_none(),
            "user should be gone"
        );
        assert!(
            chat_repository::get_by_id(&pool, ChatId(chat.id), user.clone())
                .await
                .expect("get_by_id")
                .is_none(),
            "chat should be removed with purge"
        );
    }

    #[tokio::test]
    #[ignore = "requires Postgres"]
    async fn list_users_filters_sorts_and_paginates() {
        let pool = get_or_create_test_pool().await;
        let service = make_service(&pool);

        // A unique token isolates these users from other tests that create
        // users concurrently in the shared test database, so every assertion
        // below operates on a stable, controlled set.
        let token = format!("lstest-{}", Uuid::new_v4());
        let suffixes = ["ccc", "aaa", "bbb"];
        let mut created = Vec::new();
        for suffix in suffixes {
            let user = service
                .create_user(
                    &format!("{}-sso-{}", token, suffix),
                    "oidc",
                    &format!("{}-{}", token, suffix),
                    Some(&format!("{} {}", token, suffix)),
                    Some(&format!("{}-{}@example.com", token, suffix)),
                )
                .await
                .expect("create_user");
            created.push(user);
        }
        let username = |suffix: &str| format!("{}-{}", token, suffix);

        // Search by the shared token matches exactly the three controlled
        // users (via username/email/sso_id), ordered by username ascending.
        let (found, total) = service
            .list_users(
                1,
                10,
                Some(token.clone()),
                UserSortField::Username,
                SortDirection::Asc,
            )
            .await
            .expect("list_users by token");
        assert_eq!(total, 3, "the search filter must scope the total count");
        let found_names: Vec<String> = found.iter().map(|u| u.username.clone()).collect();
        assert_eq!(
            found_names,
            vec![username("aaa"), username("bbb"), username("ccc")],
            "username asc must order the controlled users"
        );

        // Descending flips the order.
        let (found_desc, _) = service
            .list_users(
                1,
                10,
                Some(token.clone()),
                UserSortField::Username,
                SortDirection::Desc,
            )
            .await
            .expect("list_users desc");
        let desc_names: Vec<String> = found_desc.iter().map(|u| u.username.clone()).collect();
        assert_eq!(
            desc_names,
            vec![username("ccc"), username("bbb"), username("aaa")],
            "username desc must flip the order"
        );

        // Search by display name matches a single user.
        let (found_by_name, _) = service
            .list_users(
                1,
                10,
                Some(format!("{} aaa", token)),
                UserSortField::Username,
                SortDirection::Asc,
            )
            .await
            .expect("list_users by name");
        assert_eq!(found_by_name.len(), 1);
        assert_eq!(found_by_name[0].username, username("aaa"));

        // Pagination within the filtered set: a page of size 1 returns one row
        // and the full total, and the offset advances through the ordered set.
        let (page1, page_total) = service
            .list_users(
                1,
                1,
                Some(token.clone()),
                UserSortField::Username,
                SortDirection::Asc,
            )
            .await
            .expect("list_users page 1");
        assert_eq!(page1.len(), 1);
        assert_eq!(page_total, 3);
        assert_eq!(page1[0].username, username("aaa"));

        let (page2, _) = service
            .list_users(
                2,
                1,
                Some(token.clone()),
                UserSortField::Username,
                SortDirection::Asc,
            )
            .await
            .expect("list_users page 2");
        assert_eq!(page2.len(), 1);
        assert_eq!(page2[0].username, username("bbb"));

        for user in created {
            service
                .delete_user(user.id, false)
                .await
                .expect("delete_user");
        }
    }

    #[tokio::test]
    #[ignore = "requires Postgres"]
    async fn delete_unknown_user_not_found() {
        let pool = get_or_create_test_pool().await;
        let service = make_service(&pool);
        let unknown = UserId(Uuid::new_v4());

        assert!(
            matches!(
                service.delete_user(unknown, false).await,
                Err(AppError::NotFound(_))
            ),
            "deleting an unknown user should be NotFound"
        );
        assert!(
            matches!(
                service.delete_user(unknown, true).await,
                Err(AppError::NotFound(_))
            ),
            "deleting an unknown user with purge should be NotFound"
        );
    }

    #[tokio::test]
    #[ignore = "requires Postgres"]
    async fn set_locked_roundtrip_and_not_found() {
        let pool = get_or_create_test_pool().await;
        let service = make_service(&pool);
        let sso_id = format!("lock-{}", Uuid::new_v4());
        let user = service
            .create_user(
                &sso_id,
                "oidc",
                &format!("lock-user-{}", sso_id),
                None,
                None,
            )
            .await
            .expect("create_user");
        assert!(!user.locked, "a newly created user is not locked");

        let locked = service.set_locked(user.id, true).await.expect("set_locked");
        assert!(locked.locked, "set_locked(true) must persist");

        let unlocked = service
            .set_locked(user.id, false)
            .await
            .expect("set_locked");
        assert!(!unlocked.locked, "set_locked(false) must persist");

        assert!(
            matches!(
                service.set_locked(UserId(Uuid::new_v4()), true).await,
                Err(AppError::NotFound(_))
            ),
            "locking an unknown user should be NotFound"
        );

        service
            .delete_user(user.id, false)
            .await
            .expect("delete_user");
    }

    #[tokio::test]
    #[ignore = "requires Postgres"]
    async fn update_user_changes_profile_and_rejects_collisions() {
        let pool = get_or_create_test_pool().await;
        let service = make_service(&pool);
        let token = format!("upd-{}", Uuid::new_v4());
        let user = service
            .create_user(
                &format!("{}-sso", token),
                "oidc",
                &format!("{}-name", token),
                Some(&format!("{} old", token)),
                Some(&format!("{}@example.com", token)),
            )
            .await
            .expect("create_user");

        // A second user to collide the sso_id against.
        let other = service
            .create_user(
                &format!("{}-other-sso", token),
                "oidc",
                &format!("{}-other", token),
                None,
                None,
            )
            .await
            .expect("create_user other");

        // Happy path: sso_id, name, email and avatar_url change; username and
        // the admin flag are outside the UpdateUser surface and stay put.
        let updated = service
            .update_user(
                user.id,
                UpdateUser {
                    sso_id: format!("{}-new-sso", token),
                    name: Some(format!("{} new", token)),
                    email: Some(format!("{}-new@example.com", token)),
                    avatar_url: Some(format!("https://example.com/{}/a.png", token)),
                },
            )
            .await
            .expect("update_user");
        assert_eq!(updated.sso_id, format!("{}-new-sso", token));
        assert_eq!(
            updated.name.as_deref(),
            Some(format!("{} new", token).as_str())
        );
        assert_eq!(
            updated.avatar_url.as_deref(),
            Some(format!("https://example.com/{}/a.png", token).as_str())
        );
        assert_eq!(
            updated.username,
            format!("{}-name", token),
            "username must not change"
        );
        assert!(!updated.admin, "update_user must not touch the admin flag");

        // A colliding sso_id (UNIQUE) surfaces as Conflict.
        assert!(
            matches!(
                service
                    .update_user(
                        other.id,
                        UpdateUser {
                            sso_id: format!("{}-new-sso", token),
                            name: None,
                            email: None,
                            avatar_url: None,
                        },
                    )
                    .await,
                Err(AppError::Infra(InfraError::Conflict(_)))
            ),
            "a colliding sso_id must be a Conflict"
        );

        // Unknown user -> NotFound.
        assert!(
            matches!(
                service
                    .update_user(
                        UserId(Uuid::new_v4()),
                        UpdateUser {
                            sso_id: format!("{}-unknown", token),
                            name: None,
                            email: None,
                            avatar_url: None,
                        },
                    )
                    .await,
                Err(AppError::NotFound(_))
            ),
            "updating an unknown user should be NotFound"
        );

        service
            .delete_user(user.id, false)
            .await
            .expect("delete_user");
        service
            .delete_user(other.id, false)
            .await
            .expect("delete_user");
    }

    #[tokio::test]
    #[ignore = "requires Postgres"]
    async fn create_user_for_admin_rejects_duplicates() {
        let pool = get_or_create_test_pool().await;
        let service = make_service(&pool);
        let token = format!("crt-{}", Uuid::new_v4());
        let sso_id = format!("{}-sso", token);
        let username = format!("{}-name", token);

        let created = service
            .create_user_for_admin(CreateUser {
                sso_id: sso_id.clone(),
                username: username.clone(),
                name: Some(format!("{} admin-created", token)),
                email: None,
                avatar_url: None,
            })
            .await
            .expect("create_user_for_admin");
        assert_eq!(created.sso_id, sso_id);
        assert_eq!(created.username, username);
        assert!(!created.admin, "admin-created users are non-admins");
        assert!(!created.locked, "admin-created users are not locked");

        // An existing sso_id is a Conflict (DB unique violation) — unlike the
        // login upsert, the admin create never silently updates an existing
        // user.
        assert!(
            matches!(
                service
                    .create_user_for_admin(CreateUser {
                        sso_id: sso_id.clone(),
                        username: format!("{}-other", token),
                        name: None,
                        email: None,
                        avatar_url: None,
                    })
                    .await,
                Err(AppError::Infra(InfraError::Conflict(_)))
            ),
            "an existing sso_id must be a Conflict"
        );

        // An existing username (different sso_id) is a Conflict too.
        assert!(
            matches!(
                service
                    .create_user_for_admin(CreateUser {
                        sso_id: format!("{}-other-sso", token),
                        username,
                        name: None,
                        email: None,
                        avatar_url: None,
                    })
                    .await,
                Err(AppError::Infra(InfraError::Conflict(_)))
            ),
            "an existing username must be a Conflict"
        );

        service
            .delete_user(created.id, false)
            .await
            .expect("delete_user");
    }

    #[tokio::test]
    #[ignore = "requires Postgres"]
    async fn admin_target_is_protected_from_mutation() {
        let pool = get_or_create_test_pool().await;
        let service = make_service(&pool);
        let sso_id = format!("admprot-{}", Uuid::new_v4());
        let user = service
            .create_user(&sso_id, "oidc", &format!("admprot-{}", sso_id), None, None)
            .await
            .expect("create_user");

        service
            .set_admin(user.id, true)
            .await
            .expect("set_admin(true)");

        assert!(
            matches!(
                service
                    .update_user(
                        user.id,
                        UpdateUser {
                            sso_id: format!("{}-edited", sso_id),
                            name: None,
                            email: None,
                            avatar_url: None,
                        }
                    )
                    .await,
                Err(AppError::BadRequest(_))
            ),
            "editing an admin user should be a BadRequest"
        );
        assert!(
            matches!(
                service.set_locked(user.id, true).await,
                Err(AppError::BadRequest(_))
            ),
            "locking an admin user should be a BadRequest"
        );
        assert!(
            matches!(
                service.delete_user(user.id, false).await,
                Err(AppError::BadRequest(_))
            ),
            "deleting an admin user should be a BadRequest"
        );

        // Demotion makes the user mutable again.
        service
            .set_admin(user.id, false)
            .await
            .expect("set_admin(false)");
        service
            .delete_user(user.id, false)
            .await
            .expect("delete_user after demotion");
        assert!(
            user_repository::find_by_id(&pool, user.id.0)
                .await
                .expect("find_by_id")
                .is_none(),
            "user should be gone after demotion and delete"
        );
    }
}
