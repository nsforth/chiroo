use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime};
use uuid::Uuid;

/// Time bucket width for the statistics timeline, chosen from the range length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Granularity {
    Day,
    Week,
    Month,
}

impl Granularity {
    /// Day buckets for ranges up to 92 days, week buckets up to ~2 years,
    /// month buckets beyond that.
    pub fn for_range(from: &NaiveDateTime, to: &NaiveDateTime) -> Self {
        let days = (*to - *from).num_days();
        if days <= 92 {
            Self::Day
        } else if days <= 730 {
            Self::Week
        } else {
            Self::Month
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
        }
    }

    /// The bucket start containing `date`, aligned to the granularity.
    pub fn floor(&self, date: NaiveDateTime) -> NaiveDateTime {
        match self {
            Self::Day => midnight(date.date()),
            Self::Week => {
                let monday =
                    date - Duration::days(i64::from(date.weekday().num_days_from_monday()));
                midnight(monday.date())
            },
            Self::Month => midnight(
                date.date()
                    .with_day(1)
                    .expect("day 1 exists in every month"),
            ),
        }
    }

    /// The start of the bucket following `bucket` (which must already be floored).
    pub fn next(&self, bucket: NaiveDateTime) -> Option<NaiveDateTime> {
        match self {
            Self::Day => Some(bucket + Duration::days(1)),
            Self::Week => Some(bucket + Duration::days(7)),
            Self::Month => Some(bucket.checked_add_months(chrono::Months::new(1))?),
        }
    }
}

fn midnight(date: NaiveDate) -> NaiveDateTime {
    date.and_hms_opt(0, 0, 0).expect("midnight is a valid time")
}

#[derive(Debug, Clone)]
pub struct ChatStats {
    pub total: i64,
    pub by_scenario: Vec<ScenarioCount>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScenarioCount {
    pub name: String,
    pub count: i64,
}

#[derive(Debug, Clone)]
pub struct ScenarioStats {
    pub total: i64,
    pub completed: i64,
    pub failed: i64,
    pub by_name: Vec<ScenarioStatusCount>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScenarioStatusCount {
    pub name: String,
    pub total: i64,
    pub completed: i64,
    pub failed: i64,
}

#[derive(Debug, Clone)]
pub struct UserStats {
    pub total: i64,
    pub new: i64,
    pub active: i64,
    pub inactive: i64,
}

#[derive(Debug, Clone, Default)]
pub struct TokenTotals {
    pub prompt: i64,
    pub completion: i64,
    pub cached_prompt: i64,
    pub total: i64,
}

/// Per-user token usage over the scenarios created in the window — one of the
/// two sources merged into `UserTokenStats`.
#[derive(Debug, Clone)]
pub struct UserTokenUsage {
    pub user_id: Uuid,
    pub username: String,
    pub name: Option<String>,
    pub scenarios: i64,
    pub prompt: i64,
    pub completion: i64,
    pub cached_prompt: i64,
    pub total: i64,
}

/// Per-user chat count over the chats created in the window — the other
/// source merged into `UserTokenStats`.
#[derive(Debug, Clone)]
pub struct UserChatCount {
    pub user_id: Uuid,
    pub username: String,
    pub name: Option<String>,
    pub chats: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserTokenStats {
    pub user_id: Uuid,
    pub username: String,
    pub name: Option<String>,
    pub chats: i64,
    pub scenarios: i64,
    pub prompt: i64,
    pub completion: i64,
    pub cached_prompt: i64,
    pub total: i64,
}

#[derive(Debug, Clone)]
pub struct VoteStats {
    pub up: i64,
    pub down: i64,
}

#[derive(Debug, Clone)]
pub struct KbDocStats {
    pub kb_id: Uuid,
    pub kb_name: String,
    pub added: i64,
}

#[derive(Debug, Clone)]
pub struct DocStats {
    pub added: i64,
    pub by_kb: Vec<KbDocStats>,
}

#[derive(Debug, Clone)]
pub struct TimelinePoint {
    pub date: NaiveDateTime,
    pub chats: i64,
    pub scenarios: i64,
    pub tokens: i64,
}

#[derive(Debug, Clone)]
pub struct Timeline {
    pub granularity: Granularity,
    pub points: Vec<TimelinePoint>,
}

#[derive(Debug, Clone)]
pub struct StatsReport {
    pub from: NaiveDateTime,
    pub to: NaiveDateTime,
    pub chats: ChatStats,
    pub scenarios: ScenarioStats,
    pub users: UserStats,
    pub tokens: TokenTotals,
    pub per_user: Vec<UserTokenStats>,
    pub votes: VoteStats,
    pub documents: DocStats,
    pub timeline: Timeline,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dt(y: i32, m: u32, d: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(y, m, d)
            .expect("valid date")
            .and_hms_opt(12, 30, 0)
            .expect("valid time")
    }

    fn mid(y: i32, m: u32, d: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(y, m, d)
            .expect("valid date")
            .and_hms_opt(0, 0, 0)
            .expect("valid time")
    }

    #[test]
    fn granularity_follows_range_length() {
        let from = dt(2026, 1, 1);
        assert_eq!(
            Granularity::for_range(&from, &dt(2026, 1, 31)),
            Granularity::Day
        );
        assert_eq!(
            Granularity::for_range(&from, &dt(2026, 3, 31)),
            Granularity::Day
        );
        assert_eq!(
            Granularity::for_range(&from, &dt(2026, 12, 31)),
            Granularity::Week
        );
        assert_eq!(
            Granularity::for_range(&from, &dt(2027, 6, 1)),
            Granularity::Week
        );
        assert_eq!(
            Granularity::for_range(&from, &dt(2030, 1, 1)),
            Granularity::Month
        );
    }

    #[test]
    fn floor_aligns_to_bucket_start() {
        let date = dt(2026, 3, 18); // Wednesday
        assert_eq!(Granularity::Day.floor(date), mid(2026, 3, 18));
        assert_eq!(
            Granularity::Week.floor(date),
            mid(2026, 3, 16),
            "week starts on Monday"
        );
        assert_eq!(Granularity::Month.floor(date), mid(2026, 3, 1));
    }

    #[test]
    fn next_advances_one_bucket() {
        assert_eq!(
            Granularity::Day.next(mid(2026, 3, 18)),
            Some(mid(2026, 3, 19))
        );
        assert_eq!(
            Granularity::Week.next(mid(2026, 3, 16)),
            Some(mid(2026, 3, 23))
        );
        assert_eq!(
            Granularity::Month.next(mid(2026, 12, 1)),
            Some(mid(2027, 1, 1)),
            "month buckets roll over the year"
        );
    }
}
