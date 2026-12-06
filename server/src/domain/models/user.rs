use std::fmt;

use chrono::NaiveDateTime;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UserId(pub Uuid);

impl fmt::Display for UserId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Debug, Clone)]
pub struct User {
    pub id: UserId,
    pub sso_id: String,
    pub sso_provider: String,
    pub name: Option<String>,
    pub username: String,
    pub email: Option<String>,
    pub avatar_url: Option<String>,
    pub admin: bool,
    pub created_at: NaiveDateTime,
    pub last_login_at: Option<NaiveDateTime>,
}

impl User {
    /// The user's login in the `{sso_provider}/{username}` form.
    pub fn login(&self) -> String {
        format!("{}/{}", self.sso_provider, self.username)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(sso_provider: &str, username: &str) -> User {
        User {
            id: UserId(Uuid::new_v4()),
            sso_id: "sso".into(),
            sso_provider: sso_provider.into(),
            name: None,
            username: username.into(),
            email: None,
            avatar_url: None,
            admin: false,
            created_at: NaiveDateTime::MIN,
            last_login_at: None,
        }
    }

    #[test]
    fn login_uses_provider_slash_username() {
        let u = user("oidc", "ivan.ivanov");
        assert_eq!(u.login(), "oidc/ivan.ivanov");
    }
}
