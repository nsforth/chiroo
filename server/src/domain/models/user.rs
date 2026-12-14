use std::fmt;
use std::str::FromStr;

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
    pub locked: bool,
    pub created_at: NaiveDateTime,
    pub last_login_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone)]
pub struct CreateUser {
    pub sso_id: String,
    pub username: String,
    pub name: Option<String>,
    pub email: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct UpdateUser {
    pub sso_id: String,
    pub name: Option<String>,
    pub email: Option<String>,
    pub avatar_url: Option<String>,
}

impl User {
    /// The user's login in the `{sso_provider}/{username}` form.
    pub fn login(&self) -> String {
        format!("{}/{}", self.sso_provider, self.username)
    }
}

/// Sortable columns of the users table (admin list). Parsed from the
/// camelCase `sortBy` query parameter values; unknown values are rejected
/// at the handler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UserSortField {
    Username,
    Email,
    SsoId,
    Admin,
    CreatedAt,
    LastLoginAt,
}

impl FromStr for UserSortField {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "username" => Ok(Self::Username),
            "email" => Ok(Self::Email),
            "ssoId" => Ok(Self::SsoId),
            "admin" => Ok(Self::Admin),
            "createdAt" => Ok(Self::CreatedAt),
            "lastLoginAt" => Ok(Self::LastLoginAt),
            _ => Err(()),
        }
    }
}

/// Sort direction of a sorted list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SortDirection {
    #[default]
    Asc,
    Desc,
}

impl FromStr for SortDirection {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "asc" => Ok(Self::Asc),
            "desc" => Ok(Self::Desc),
            _ => Err(()),
        }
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
            locked: false,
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
