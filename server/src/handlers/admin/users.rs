use std::str::FromStr;

use axum::extract::{Query, State};
use axum::response::ErrorResponse;
use axum::Json;
use serde::{Deserialize, Serialize};

use crate::domain::models::user::{SortDirection, User, UserSortField};
use crate::errors::AppError;
use crate::utils::rfc3339;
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
