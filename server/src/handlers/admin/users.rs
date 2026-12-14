use std::str::FromStr;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::ErrorResponse;
use axum::Json;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::models::user::{
    CreateUser, SortDirection, UpdateUser, User, UserId, UserSortField,
};
use crate::errors::AppError;
use crate::utils::{rfc3339, JsonExtractor, PathExtractor};
use crate::AppState;

fn default_page() -> u32 {
    1
}

fn default_page_size() -> u32 {
    25
}

fn default_sort_by() -> String {
    "username".to_string()
}

fn default_sort_order() -> String {
    "asc".to_string()
}

#[derive(Deserialize)]
pub struct ListUsersQuery {
    #[serde(default = "default_page")]
    pub page: u32,
    #[serde(rename = "pageSize", default = "default_page_size")]
    pub page_size: u32,
    pub q: Option<String>,
    #[serde(rename = "sortBy", default = "default_sort_by")]
    pub sort_by: String,
    #[serde(rename = "sortOrder", default = "default_sort_order")]
    pub sort_order: String,
}

#[derive(Serialize)]
pub struct AdminUserResponse {
    pub id: String,
    pub username: String,
    pub name: Option<String>,
    pub email: Option<String>,
    #[serde(rename = "ssoId")]
    pub sso_id: String,
    #[serde(rename = "avatarUrl")]
    pub avatar_url: Option<String>,
    pub admin: bool,
    pub locked: bool,
    #[serde(rename = "createdAt")]
    pub created_at: String,
    #[serde(rename = "lastLoginAt")]
    pub last_login_at: Option<String>,
}

impl From<User> for AdminUserResponse {
    fn from(user: User) -> Self {
        Self {
            id: user.id.0.to_string(),
            username: user.username,
            name: user.name,
            email: user.email,
            sso_id: user.sso_id,
            avatar_url: user.avatar_url,
            admin: user.admin,
            locked: user.locked,
            created_at: rfc3339(user.created_at),
            last_login_at: user.last_login_at.map(rfc3339),
        }
    }
}

#[derive(Serialize)]
pub struct UserPageResponse {
    pub items: Vec<AdminUserResponse>,
    pub total: i64,
}

pub async fn list_users(
    State(state): State<AppState>,
    Query(query): Query<ListUsersQuery>,
) -> Result<Json<UserPageResponse>, ErrorResponse> {
    if query.page < 1 {
        return Err(AppError::BadRequest("page must be >= 1".to_string()).into());
    }
    let sort_field = UserSortField::from_str(&query.sort_by)
        .map_err(|_| AppError::BadRequest(format!("unknown sortBy field: {}", query.sort_by)))?;
    let sort_dir = SortDirection::from_str(&query.sort_order)
        .map_err(|_| AppError::BadRequest(format!("unknown sortOrder: {}", query.sort_order)))?;

    let (users, total) = state
        .user_service
        .list_users(query.page, query.page_size, query.q, sort_field, sort_dir)
        .await?;
    let items = users.into_iter().map(AdminUserResponse::from).collect();
    Ok(Json(UserPageResponse { items, total }))
}

#[derive(Deserialize)]
pub struct CreateUserRequest {
    #[serde(rename = "ssoId")]
    pub sso_id: String,
    pub username: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default, rename = "avatarUrl")]
    pub avatar_url: Option<String>,
}

fn optional_trim(v: Option<String>) -> Option<String> {
    v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

impl TryFrom<CreateUserRequest> for CreateUser {
    type Error = AppError;

    fn try_from(req: CreateUserRequest) -> Result<Self, Self::Error> {
        let sso_id = req.sso_id.trim().to_string();
        let username = req.username.trim().to_string();
        if sso_id.is_empty() {
            return Err(AppError::BadRequest("ssoId must not be empty".into()));
        }
        if username.is_empty() {
            return Err(AppError::BadRequest("username must not be empty".into()));
        }
        Ok(CreateUser {
            sso_id,
            username,
            name: optional_trim(req.name),
            email: optional_trim(req.email),
            avatar_url: optional_trim(req.avatar_url),
        })
    }
}

#[derive(Deserialize)]
pub struct UpdateUserRequest {
    #[serde(rename = "ssoId")]
    pub sso_id: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default, rename = "avatarUrl")]
    pub avatar_url: Option<String>,
}

impl TryFrom<UpdateUserRequest> for UpdateUser {
    type Error = AppError;

    fn try_from(req: UpdateUserRequest) -> Result<Self, Self::Error> {
        let sso_id = req.sso_id.trim().to_string();
        if sso_id.is_empty() {
            return Err(AppError::BadRequest("ssoId must not be empty".into()));
        }
        Ok(UpdateUser {
            sso_id,
            name: optional_trim(req.name),
            email: optional_trim(req.email),
            avatar_url: optional_trim(req.avatar_url),
        })
    }
}

#[derive(Deserialize)]
pub struct SetLockedRequest {
    pub locked: bool,
}

#[derive(Deserialize)]
pub struct DeleteUserQuery {
    #[serde(rename = "purgeChats", default)]
    pub purge_chats: bool,
}

pub async fn create_user(
    State(state): State<AppState>,
    JsonExtractor(body): JsonExtractor<CreateUserRequest>,
) -> Result<(StatusCode, Json<AdminUserResponse>), ErrorResponse> {
    let user = state
        .user_service
        .create_user_for_admin(CreateUser::try_from(body)?)
        .await?;
    Ok((StatusCode::CREATED, Json(AdminUserResponse::from(user))))
}

pub async fn update_user(
    State(state): State<AppState>,
    PathExtractor(id): PathExtractor<Uuid>,
    JsonExtractor(body): JsonExtractor<UpdateUserRequest>,
) -> Result<Json<AdminUserResponse>, ErrorResponse> {
    let user = state
        .user_service
        .update_user(UserId(id), UpdateUser::try_from(body)?)
        .await?;
    Ok(Json(AdminUserResponse::from(user)))
}

pub async fn delete_user(
    State(state): State<AppState>,
    PathExtractor(id): PathExtractor<Uuid>,
    Query(query): Query<DeleteUserQuery>,
) -> Result<StatusCode, ErrorResponse> {
    state
        .user_service
        .delete_user(UserId(id), query.purge_chats)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn set_locked(
    State(state): State<AppState>,
    PathExtractor(id): PathExtractor<Uuid>,
    JsonExtractor(body): JsonExtractor<SetLockedRequest>,
) -> Result<Json<AdminUserResponse>, ErrorResponse> {
    let user = state
        .user_service
        .set_locked(UserId(id), body.locked)
        .await?;
    Ok(Json(AdminUserResponse::from(user)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_request_trims_and_validates() {
        // A valid request is trimmed; optional fields keep their value.
        let user = CreateUser::try_from(CreateUserRequest {
            sso_id: "  sso-1  ".into(),
            username: " alice ".into(),
            name: Some("  Alice  ".into()),
            email: Some(" a@b.c ".into()),
            avatar_url: Some("  https://a/b  ".into()),
        })
        .expect("valid create request");
        assert_eq!(user.sso_id, "sso-1");
        assert_eq!(user.username, "alice");
        assert_eq!(user.name.as_deref(), Some("Alice"));
        assert_eq!(user.email.as_deref(), Some("a@b.c"));
        assert_eq!(user.avatar_url.as_deref(), Some("https://a/b"));

        // An empty ssoId is a BadRequest.
        assert!(
            matches!(
                CreateUser::try_from(CreateUserRequest {
                    sso_id: "   ".into(),
                    username: "alice".into(),
                    name: None,
                    email: None,
                    avatar_url: None,
                }),
                Err(AppError::BadRequest(_))
            ),
            "empty ssoId must be a BadRequest"
        );

        // A whitespace-only username is a BadRequest.
        assert!(
            matches!(
                CreateUser::try_from(CreateUserRequest {
                    sso_id: "sso-1".into(),
                    username: "  \t ".into(),
                    name: None,
                    email: None,
                    avatar_url: None,
                }),
                Err(AppError::BadRequest(_))
            ),
            "whitespace-only username must be a BadRequest"
        );

        // Whitespace-only optional fields map to None.
        let user = CreateUser::try_from(CreateUserRequest {
            sso_id: "sso-1".into(),
            username: "alice".into(),
            name: Some("   ".into()),
            email: Some("  \t ".into()),
            avatar_url: Some(" ".into()),
        })
        .expect("valid create request with empty optionals");
        assert_eq!(user.name, None);
        assert_eq!(user.email, None);
        assert_eq!(user.avatar_url, None);
    }

    #[test]
    fn update_request_trims_and_validates() {
        // A valid request is trimmed; optional fields keep their value.
        let user = UpdateUser::try_from(UpdateUserRequest {
            sso_id: "  sso-2  ".into(),
            name: Some("  Bob  ".into()),
            email: Some(" b@c.d ".into()),
            avatar_url: Some("  https://a/c  ".into()),
        })
        .expect("valid update request");
        assert_eq!(user.sso_id, "sso-2");
        assert_eq!(user.name.as_deref(), Some("Bob"));
        assert_eq!(user.email.as_deref(), Some("b@c.d"));
        assert_eq!(user.avatar_url.as_deref(), Some("https://a/c"));

        // An empty ssoId is a BadRequest.
        assert!(
            matches!(
                UpdateUser::try_from(UpdateUserRequest {
                    sso_id: "  ".into(),
                    name: None,
                    email: None,
                    avatar_url: None,
                }),
                Err(AppError::BadRequest(_))
            ),
            "empty ssoId must be a BadRequest"
        );

        // Whitespace-only optional fields map to None.
        let user = UpdateUser::try_from(UpdateUserRequest {
            sso_id: "sso-2".into(),
            name: Some("   ".into()),
            email: Some("\t ".into()),
            avatar_url: Some("".into()),
        })
        .expect("valid update request with empty optionals");
        assert_eq!(user.name, None);
        assert_eq!(user.email, None);
        assert_eq!(user.avatar_url, None);
    }
}
