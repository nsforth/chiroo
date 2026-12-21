use axum::response::ErrorResponse;
use axum::Json;

use crate::domain::models::auth_user::AuthUser;
use crate::handlers::session::SessionResponse;
use crate::handlers::user::PublicUserResponse;

pub async fn get_session(auth_user: AuthUser) -> Result<Json<SessionResponse>, ErrorResponse> {
    let user = auth_user.user;

    let session = SessionResponse {
        created_at: user.created_at.and_utc().to_rfc3339(),
        id: user.id.to_string(),
        user: Some(PublicUserResponse {
            id: user.id.to_string(),
            name: user.name.unwrap_or_default(),
            username: user.username,
            avatar: user.avatar_url,
            admin: user.admin,
        }),
    };
    Ok(Json(session))
}
