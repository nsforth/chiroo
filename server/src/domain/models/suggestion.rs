use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::errors::AppError;

#[derive(Clone, Debug)]
pub struct Suggestion {
    pub id: Uuid,
    pub title: String,
    pub scenario: String,
    pub prompt: String,
    pub explanation: String,
    pub enabled: bool,
    pub starts_at: Option<DateTime<Utc>>,
    pub ends_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Suggestion {
    pub fn is_active(&self, now: DateTime<Utc>) -> bool {
        self.enabled
            && self.starts_at.map_or(true, |starts| starts <= now)
            && self.ends_at.map_or(true, |ends| ends > now)
    }
}

/// A suggestion update: the suggestion `id` plus all mutable fields.
/// No timestamps: an update keeps the stored `created_at`, the repository sets `updated_at`.
#[derive(Debug, Clone)]
pub struct UpdateSuggestion {
    pub id: Uuid,
    pub title: String,
    pub scenario: String,
    pub prompt: String,
    pub explanation: String,
    pub enabled: bool,
    pub starts_at: Option<DateTime<Utc>>,
    pub ends_at: Option<DateTime<Utc>>,
}

impl UpdateSuggestion {
    /// Wraps an already-validated [`CreateSuggestion`] payload with the suggestion id to update.
    pub fn new(id: Uuid, payload: &CreateSuggestion) -> UpdateSuggestion {
        UpdateSuggestion {
            id,
            title: payload.title.clone(),
            scenario: payload.scenario.clone(),
            prompt: payload.prompt.clone(),
            explanation: payload.explanation.clone(),
            enabled: payload.enabled,
            starts_at: payload.starts_at,
            ends_at: payload.ends_at,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CreateSuggestion {
    pub title: String,
    pub scenario: String,
    pub prompt: String,
    pub explanation: String,
    pub enabled: bool,
    pub starts_at: Option<DateTime<Utc>>,
    pub ends_at: Option<DateTime<Utc>>,
}

impl CreateSuggestion {
    pub fn new(
        title: String,
        scenario: String,
        prompt: String,
        explanation: String,
        enabled: bool,
        starts_at: Option<DateTime<Utc>>,
        ends_at: Option<DateTime<Utc>>,
    ) -> Result<Self, AppError> {
        let suggestion = Self {
            title,
            scenario,
            prompt,
            explanation,
            enabled,
            starts_at,
            ends_at,
        };
        suggestion.validate()?;
        Ok(suggestion)
    }

    fn validate(&self) -> Result<(), AppError> {
        if self.title.trim().is_empty() {
            return Err(AppError::BadRequest(
                "suggestion title must not be empty".into(),
            ));
        }
        if self.prompt.trim().is_empty() {
            return Err(AppError::BadRequest(
                "suggestion prompt must not be empty".into(),
            ));
        }
        if let (Some(starts_at), Some(ends_at)) = (self.starts_at, self.ends_at) {
            if starts_at > ends_at {
                return Err(AppError::BadRequest(
                    "suggestion starts_at must be <= ends_at".into(),
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, Utc};

    use super::*;

    fn suggestion(enabled: bool, starts_at: Option<&str>, ends_at: Option<&str>) -> Suggestion {
        let parse = |s: &str| crate::utils::parse_rfc3339("test", s).expect("valid RFC 3339");
        Suggestion {
            id: Uuid::new_v4(),
            title: "Title".into(),
            scenario: "simple".into(),
            prompt: "Prompt".into(),
            explanation: "Explanation".into(),
            enabled,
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
        let suggestion = suggestion(true, None, None);
        assert!(suggestion.is_active(at("2020-01-01T00:00:00Z")));
        assert!(suggestion.is_active(at("2100-01-01T00:00:00Z")));
    }

    #[test]
    fn active_inside_window() {
        let suggestion = suggestion(
            true,
            Some("2026-01-01T00:00:00Z"),
            Some("2026-02-01T00:00:00Z"),
        );
        assert!(!suggestion.is_active(at("2025-12-31T23:59:59Z")));
        assert!(suggestion.is_active(at("2026-01-01T00:00:00Z")));
        assert!(suggestion.is_active(at("2026-01-15T12:00:00Z")));
        assert!(!suggestion.is_active(at("2026-02-01T00:00:00Z")));
    }

    #[test]
    fn disabled_is_never_active() {
        let suggestion = suggestion(false, None, None);
        assert!(!suggestion.is_active(at("2026-01-15T12:00:00Z")));
    }

    #[test]
    fn update_suggestion_wraps_payload_with_id() {
        let id = Uuid::new_v4();
        let payload = new_suggestion("t2", "deep_research", "p2", "e2", false, None, None)
            .expect("valid payload");
        let update = UpdateSuggestion::new(id, &payload);
        assert_eq!(update.id, id);
        assert_eq!(update.title, "t2");
        assert_eq!(update.scenario, "deep_research");
        assert_eq!(update.prompt, "p2");
        assert_eq!(update.explanation, "e2");
        assert!(!update.enabled);
    }

    fn new_suggestion(
        title: &str,
        scenario: &str,
        prompt: &str,
        explanation: &str,
        enabled: bool,
        starts_at: Option<&str>,
        ends_at: Option<&str>,
    ) -> Result<CreateSuggestion, AppError> {
        CreateSuggestion::new(
            title.into(),
            scenario.into(),
            prompt.into(),
            explanation.into(),
            enabled,
            starts_at.map(at),
            ends_at.map(at),
        )
    }

    #[test]
    fn create_suggestion_accepts_valid_input() {
        assert!(new_suggestion("t", "simple", "p", "", true, None, None).is_ok());
        assert!(new_suggestion(
            "t",
            "deep_research",
            "p",
            "e",
            false,
            Some("2026-01-01T00:00:00Z"),
            Some("2026-01-02T00:00:00Z")
        )
        .is_ok());
        assert!(new_suggestion(
            "t",
            "simple",
            "p",
            "e",
            true,
            Some("2026-01-01T00:00:00Z"),
            Some("2026-01-01T00:00:00Z")
        )
        .is_ok());
    }

    #[test]
    fn create_suggestion_rejects_empty_title() {
        assert!(matches!(
            new_suggestion("   ", "simple", "p", "e", true, None, None),
            Err(AppError::BadRequest(_))
        ));
    }

    #[test]
    fn create_suggestion_rejects_empty_prompt() {
        assert!(matches!(
            new_suggestion("t", "simple", "   ", "e", true, None, None),
            Err(AppError::BadRequest(_))
        ));
    }

    #[test]
    fn create_suggestion_rejects_inverted_window() {
        assert!(matches!(
            new_suggestion(
                "t",
                "simple",
                "p",
                "e",
                true,
                Some("2026-01-02T00:00:00Z"),
                Some("2026-01-01T00:00:00Z")
            ),
            Err(AppError::BadRequest(_))
        ));
    }
}
