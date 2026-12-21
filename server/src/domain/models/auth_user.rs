use crate::domain::models::user::User;

#[derive(Clone, Debug)]
pub struct AuthUser {
    /// The authenticated user, resolved once at the auth layer.
    pub user: User,
    /// The server session this request is attached to, if any. `None` for
    /// stateless requests (e.g. a Bearer token with no cookie session).
    pub session_id: Option<String>,
}
