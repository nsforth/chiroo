use chrono::{DateTime, NaiveDateTime, Utc};

use crate::errors::AppError;

/// Parses `value` as an RFC 3339 datetime (e.g. `"2026-01-01T00:00:00Z"`).
/// `field` names the value in the error message (e.g. `"startsAt"`).
pub fn parse_rfc3339(field: &str, value: &str) -> Result<DateTime<Utc>, AppError> {
    DateTime::parse_from_rfc3339(value)
        .map(|dt| dt.with_timezone(&Utc))
        .map_err(|_| AppError::BadRequest(format!("{field} must be a valid RFC 3339 date")))
}

/// Parses an optional RFC 3339 datetime: `None` passes through, `Some(v)` is
/// parsed via `parse_rfc3339` (the error message uses `field`).
pub fn parse_optional_rfc3339(
    field: &str,
    value: Option<&str>,
) -> Result<Option<DateTime<Utc>>, AppError> {
    value.map(|v| parse_rfc3339(field, v)).transpose()
}

/// Formats a naive datetime (conventionally UTC by repo convention) as an
/// RFC 3339 string, for serializing timestamps in API responses.
#[must_use]
pub fn rfc3339(value: NaiveDateTime) -> String {
    value.and_utc().to_rfc3339()
}
