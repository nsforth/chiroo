use axum::{
    middleware::Next,
    response::{IntoResponse, Response},
};
use tracing::debug;

use crate::domain::models::auth_user::AuthUser;
use crate::errors::AppError;

/// Guard for the admin API: no extra DB lookup — the auth layer already
/// resolved the full user, so the admin flag is read from `auth_user.user`.
pub async fn admin_middleware(request: axum::extract::Request, next: Next) -> Response {
    let Some(auth_user) = request.extensions().get::<AuthUser>() else {
        return AppError::Unauthorized.into_response();
    };

    if !auth_user.user.admin {
        debug!(status = "forbidden");
        return AppError::Forbidden.into_response();
    }

    next.run(request).await
}
