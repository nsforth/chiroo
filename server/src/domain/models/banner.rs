use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::errors::AppError;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum BannerKind {
    Toast,
    Modal,
}

impl BannerKind {
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "toast" => Some(Self::Toast),
            "modal" => Some(Self::Modal),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Toast => "toast",
            Self::Modal => "modal",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum BannerIcon {
    Info,
    Warning,
    Error,
}

impl BannerIcon {
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "info" => Some(Self::Info),
            "warning" => Some(Self::Warning),
            "error" => Some(Self::Error),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Banner {
    pub id: Uuid,
    pub kind: BannerKind,
    pub title: String,
    pub body: String,
    pub link: Option<String>,
    pub link_title: Option<String>,
    pub icon: Option<BannerIcon>,
    pub sticky: bool,
    pub duration: Option<i64>,
    pub starts_at: Option<DateTime<Utc>>,
    pub ends_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Banner {
    pub fn is_active(&self, now: DateTime<Utc>) -> bool {
        self.starts_at.map_or(true, |starts| starts <= now)
            && self.ends_at.map_or(true, |ends| ends > now)
    }
}

/// A banner update: the banner `id` plus all mutable fields.
/// No timestamps: an update keeps the stored `created_at`, the repository sets `updated_at`.
#[derive(Debug, Clone)]
pub struct UpdateBanner {
    pub id: Uuid,
    pub kind: BannerKind,
    pub title: String,
    pub body: String,
    pub link: Option<String>,
    pub link_title: Option<String>,
    pub icon: Option<BannerIcon>,
    pub sticky: bool,
    pub duration: Option<i64>,
    pub starts_at: Option<DateTime<Utc>>,
    pub ends_at: Option<DateTime<Utc>>,
}

impl UpdateBanner {
    /// Wraps an already-validated [`CreateBanner`] payload with the banner id to update.
    pub fn new(id: Uuid, payload: &CreateBanner) -> UpdateBanner {
        UpdateBanner {
            id,
            kind: payload.kind,
            title: payload.title.clone(),
            body: payload.body.clone(),
            link: payload.link.clone(),
            link_title: payload.link_title.clone(),
            icon: payload.icon,
            sticky: payload.sticky,
            duration: payload.duration,
            starts_at: payload.starts_at,
            ends_at: payload.ends_at,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CreateBanner {
    pub kind: BannerKind,
    pub title: String,
    pub body: String,
    pub link: Option<String>,
    pub link_title: Option<String>,
    pub icon: Option<BannerIcon>,
    pub sticky: bool,
    pub duration: Option<i64>,
    pub starts_at: Option<DateTime<Utc>>,
    pub ends_at: Option<DateTime<Utc>>,
}

impl CreateBanner {
    pub fn new(
        kind: BannerKind,
        title: String,
        body: String,
        link: Option<String>,
        link_title: Option<String>,
        icon: Option<BannerIcon>,
        sticky: bool,
        duration: Option<i64>,
        starts_at: Option<DateTime<Utc>>,
        ends_at: Option<DateTime<Utc>>,
    ) -> Result<Self, AppError> {
        let banner = Self {
            kind,
            title,
            body,
            link,
            link_title,
            icon,
            sticky,
            duration,
            starts_at,
            ends_at,
        };
        banner.validate()?;
        Ok(banner)
    }

    fn validate(&self) -> Result<(), AppError> {
        if self.title.trim().is_empty() {
            return Err(AppError::BadRequest(
                "banner title must not be empty".into(),
            ));
        }
        if self.kind == BannerKind::Modal && self.body.trim().is_empty() {
            return Err(AppError::BadRequest("banner body must not be empty".into()));
        }
        if self.duration.is_some_and(|d| d < 0) {
            return Err(AppError::BadRequest("banner duration must be >= 0".into()));
        }
        if let (Some(starts_at), Some(ends_at)) = (self.starts_at, self.ends_at) {
            if starts_at > ends_at {
                return Err(AppError::BadRequest(
                    "banner starts_at must be <= ends_at".into(),
                ));
            }
        }
        if let Some(link) = self.link.as_deref() {
            let is_http = url::Url::parse(link)
                .is_ok_and(|url| url.scheme() == "http" || url.scheme() == "https");
            if !is_http {
                return Err(AppError::BadRequest(
                    "banner link must be a valid http(s) URL".into(),
                ));
            }
            if self
                .link_title
                .as_deref()
                .is_none_or(|title| title.trim().is_empty())
            {
                return Err(AppError::BadRequest(
                    "banner link_title is required when link is set".into(),
                ));
            }
        }
        if self.kind == BannerKind::Modal && (self.link.is_some() || self.link_title.is_some()) {
            return Err(AppError::BadRequest(
                "banner links are only supported for toast banners".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, Utc};

    use super::*;

    fn banner(starts_at: Option<&str>, ends_at: Option<&str>) -> Banner {
        let parse = |s: &str| crate::utils::parse_rfc3339("test", s).expect("valid RFC 3339");
        Banner {
            id: Uuid::new_v4(),
            kind: BannerKind::Toast,
            title: "Title".into(),
            body: "Body".into(),
            link: None,
            link_title: None,
            icon: None,
            sticky: false,
            duration: None,
            starts_at: starts_at.map(parse),
            ends_at: ends_at.map(parse),
            created_at: parse("2026-01-01T00:00:00Z"),
            updated_at: parse("2026-01-01T00:00:00Z"),
        }
    }

    fn at(s: &str) -> DateTime<Utc> {
        crate::utils::parse_rfc3339("test", s).expect("valid RFC 3339")
    }

    #[test]
    fn always_active_without_window() {
        let banner = banner(None, None);
        assert!(banner.is_active(at("2020-01-01T00:00:00Z")));
        assert!(banner.is_active(at("2100-01-01T00:00:00Z")));
    }

    #[test]
    fn active_inside_window() {
        let banner = banner(Some("2026-01-01T00:00:00Z"), Some("2026-02-01T00:00:00Z"));
        assert!(!banner.is_active(at("2025-12-31T23:59:59Z")));
        assert!(banner.is_active(at("2026-01-01T00:00:00Z")));
        assert!(banner.is_active(at("2026-01-15T12:00:00Z")));
        assert!(!banner.is_active(at("2026-02-01T00:00:00Z")));
    }

    #[test]
    fn half_open_windows() {
        let started = banner(Some("2026-01-01T00:00:00Z"), None);
        assert!(!started.is_active(at("2025-12-31T00:00:00Z")));
        assert!(started.is_active(at("2026-01-01T00:00:00Z")));

        let ended = banner(None, Some("2026-01-01T00:00:00Z"));
        assert!(ended.is_active(at("2025-12-31T00:00:00Z")));
        assert!(!ended.is_active(at("2026-01-01T00:00:00Z")));
    }

    #[test]
    fn kind_and_icon_round_trip() {
        assert_eq!(BannerKind::from_str("toast"), Some(BannerKind::Toast));
        assert_eq!(BannerKind::from_str("modal"), Some(BannerKind::Modal));
        assert_eq!(BannerKind::from_str("other"), None);
        assert_eq!(BannerKind::Toast.as_str(), "toast");
        assert_eq!(BannerKind::Modal.as_str(), "modal");

        assert_eq!(BannerIcon::from_str("info"), Some(BannerIcon::Info));
        assert_eq!(BannerIcon::from_str("warning"), Some(BannerIcon::Warning));
        assert_eq!(BannerIcon::from_str("error"), Some(BannerIcon::Error));
        assert_eq!(BannerIcon::from_str("bogus"), None);
        assert_eq!(BannerIcon::Error.as_str(), "error");
    }

    #[test]
    fn update_banner_wraps_payload_with_id() {
        let id = Uuid::new_v4();
        let payload = new_banner(BannerKind::Modal, "t2", "b2", None, None, None, None, None)
            .expect("valid payload");
        let update = UpdateBanner::new(id, &payload);
        assert_eq!(update.id, id);
        assert_eq!(update.kind, BannerKind::Modal);
        assert_eq!(update.title, "t2");
        assert_eq!(update.body, "b2");
    }

    fn new_banner(
        kind: BannerKind,
        title: &str,
        body: &str,
        link: Option<&str>,
        link_title: Option<&str>,
        duration: Option<i64>,
        starts_at: Option<&str>,
        ends_at: Option<&str>,
    ) -> Result<CreateBanner, AppError> {
        CreateBanner::new(
            kind,
            title.into(),
            body.into(),
            link.map(str::to_string),
            link_title.map(str::to_string),
            None,
            false,
            duration,
            starts_at.map(at),
            ends_at.map(at),
        )
    }

    #[test]
    fn create_banner_accepts_valid_input() {
        assert!(new_banner(BannerKind::Toast, "t", "b", None, None, None, None, None).is_ok());
        assert!(new_banner(
            BannerKind::Toast,
            "t",
            "b",
            None,
            None,
            None,
            Some("2026-01-01T00:00:00Z"),
            Some("2026-01-02T00:00:00Z")
        )
        .is_ok());
        assert!(new_banner(
            BannerKind::Toast,
            "t",
            "b",
            None,
            None,
            None,
            Some("2026-01-01T00:00:00Z"),
            Some("2026-01-01T00:00:00Z")
        )
        .is_ok());
    }

    #[test]
    fn create_banner_rejects_empty_title() {
        assert!(matches!(
            new_banner(BannerKind::Toast, "   ", "b", None, None, None, None, None),
            Err(AppError::BadRequest(_))
        ));
    }

    #[test]
    fn create_banner_rejects_empty_body_for_modal() {
        assert!(matches!(
            new_banner(BannerKind::Modal, "t", "", None, None, None, None, None),
            Err(AppError::BadRequest(_))
        ));
    }

    #[test]
    fn create_banner_accepts_empty_body_for_toast() {
        assert!(new_banner(BannerKind::Toast, "t", "", None, None, None, None, None).is_ok());
    }

    #[test]
    fn create_banner_rejects_negative_duration() {
        assert!(matches!(
            new_banner(
                BannerKind::Toast,
                "t",
                "b",
                None,
                None,
                Some(-1),
                None,
                None
            ),
            Err(AppError::BadRequest(_))
        ));
    }

    #[test]
    fn create_banner_allows_zero_duration() {
        assert!(new_banner(BannerKind::Toast, "t", "b", None, None, Some(0), None, None).is_ok());
    }

    #[test]
    fn create_banner_rejects_inverted_window() {
        assert!(matches!(
            new_banner(
                BannerKind::Toast,
                "t",
                "b",
                None,
                None,
                None,
                Some("2026-01-02T00:00:00Z"),
                Some("2026-01-01T00:00:00Z")
            ),
            Err(AppError::BadRequest(_))
        ));
    }

    #[test]
    fn create_banner_accepts_toast_with_link() {
        assert!(new_banner(
            BannerKind::Toast,
            "t",
            "b",
            Some("https://example.com"),
            Some("Example"),
            None,
            None,
            None
        )
        .is_ok());
    }

    #[test]
    fn create_banner_rejects_non_http_link_scheme() {
        assert!(matches!(
            new_banner(
                BannerKind::Toast,
                "t",
                "b",
                Some("ftp://example.com"),
                Some("Example"),
                None,
                None,
                None
            ),
            Err(AppError::BadRequest(_))
        ));
    }

    #[test]
    fn create_banner_rejects_unparseable_link() {
        assert!(matches!(
            new_banner(
                BannerKind::Toast,
                "t",
                "b",
                Some("not a url"),
                Some("Example"),
                None,
                None,
                None
            ),
            Err(AppError::BadRequest(_))
        ));
    }

    #[test]
    fn create_banner_rejects_link_without_title() {
        assert!(matches!(
            new_banner(
                BannerKind::Toast,
                "t",
                "b",
                Some("https://example.com"),
                None,
                None,
                None,
                None
            ),
            Err(AppError::BadRequest(_))
        ));
        assert!(matches!(
            new_banner(
                BannerKind::Toast,
                "t",
                "b",
                Some("https://example.com"),
                Some("   "),
                None,
                None,
                None
            ),
            Err(AppError::BadRequest(_))
        ));
    }

    #[test]
    fn create_banner_rejects_modal_with_link() {
        assert!(matches!(
            new_banner(
                BannerKind::Modal,
                "t",
                "b",
                Some("https://example.com"),
                Some("Example"),
                None,
                None,
                None
            ),
            Err(AppError::BadRequest(_))
        ));
    }
}
