use std::collections::HashMap;

use chrono::NaiveDateTime;
use deadpool_diesel::postgres::Pool;
use tracing::{info, instrument, warn};
use uuid::Uuid;

use crate::domain::models::statistics::{
    ChatStats, DocStats, Granularity, ScenarioStats, StatsReport, Timeline, TimelinePoint,
    UserChatCount, UserStats, UserTokenStats, UserTokenUsage,
};
use crate::errors::AppError;
use crate::infra::repositories::statistics_repository;
use crate::operation_result::OperationResult;

/// The admin statistics per-user table shows only the top users by token
/// usage. Hardcoded; the frontend title mentions this number in text.
const PER_USER_TOP_LIMIT: usize = 10;

#[derive(Clone)]
pub struct StatisticsService {
    pool: Pool,
}

impl StatisticsService {
    pub fn new(pool: Pool) -> Self {
        Self { pool }
    }

    #[instrument(skip(self))]
    pub async fn get_stats(
        &self,
        from: NaiveDateTime,
        to: NaiveDateTime,
    ) -> Result<StatsReport, AppError> {
        let result = self.collect_stats(from, to).await;
        match &result {
            Ok(report) => info!(
                chats = report.chats.total,
                scenarios = report.scenarios.total,
                users_active = report.users.active,
                status = result.status(),
            ),
            Err(e) => warn!(error = e.to_string(), status = result.status()),
        }
        result
    }

    async fn collect_stats(
        &self,
        from: NaiveDateTime,
        to: NaiveDateTime,
    ) -> Result<StatsReport, AppError> {
        let granularity = Granularity::for_range(&from, &to);

        let (
            chats_total,
            chats_by_scenario,
            scenarios_by_name,
            users_new,
            users_active,
            users_inactive,
            users_total,
            tokens,
            token_usages,
            chat_counts,
            votes,
            kb_rows,
            tl_chats,
            tl_scenarios,
            tl_tokens,
        ) = tokio::join!(
            statistics_repository::chats_total(&self.pool, from, to),
            statistics_repository::chats_by_scenario(&self.pool, from, to),
            statistics_repository::scenarios_by_status(&self.pool, from, to),
            statistics_repository::users_new(&self.pool, from, to),
            statistics_repository::users_active(&self.pool, from, to),
            statistics_repository::users_inactive_before(&self.pool, from, to),
            statistics_repository::users_total(&self.pool),
            statistics_repository::tokens_total(&self.pool, from, to),
            statistics_repository::tokens_by_user(&self.pool, from, to),
            statistics_repository::chats_by_user(&self.pool, from, to),
            statistics_repository::votes_stats(&self.pool, from, to),
            statistics_repository::documents_by_kb(&self.pool, from, to),
            statistics_repository::timeline_chats(&self.pool, from, to, granularity.as_str()),
            statistics_repository::timeline_scenarios(&self.pool, from, to, granularity.as_str()),
            statistics_repository::timeline_tokens(&self.pool, from, to, granularity.as_str()),
        );

        let scenarios_by_name = scenarios_by_name?;
        let scenario_totals = ScenarioStats {
            total: scenarios_by_name.iter().map(|s| s.total).sum(),
            completed: scenarios_by_name.iter().map(|s| s.completed).sum(),
            failed: scenarios_by_name.iter().map(|s| s.failed).sum(),
            by_name: scenarios_by_name,
        };

        let per_user = merge_per_user(token_usages?, chat_counts?);

        let by_kb = kb_rows?;
        let documents = DocStats {
            added: by_kb.iter().map(|d| d.added).sum(),
            by_kb,
        };

        let timeline = Timeline {
            granularity,
            points: fill_timeline(
                from,
                to,
                granularity,
                &tl_chats?,
                &tl_scenarios?,
                &tl_tokens?,
            ),
        };

        Ok(StatsReport {
            from,
            to,
            chats: ChatStats {
                total: chats_total?,
                by_scenario: chats_by_scenario?,
            },
            scenarios: scenario_totals,
            users: UserStats {
                total: users_total?,
                new: users_new?,
                active: users_active?,
                inactive: users_inactive?,
            },
            tokens: tokens?,
            per_user,
            votes: votes?,
            documents,
            timeline,
        })
    }
}

/// Merge the per-user token and chat aggregations into one row per user:
/// a user appears if they created chats or ran scenarios in the range.
/// Keeps the top `PER_USER_TOP_LIMIT` rows, sorted by total tokens desc,
/// then username for stability.
fn merge_per_user(
    token_usages: Vec<UserTokenUsage>,
    chat_counts: Vec<UserChatCount>,
) -> Vec<UserTokenStats> {
    let mut map: HashMap<Uuid, UserTokenStats> = HashMap::new();

    for count in chat_counts {
        let UserChatCount {
            user_id,
            username,
            name,
            chats,
        } = count;
        let entry = map.entry(user_id).or_insert_with(|| UserTokenStats {
            user_id,
            username,
            name,
            chats: 0,
            scenarios: 0,
            prompt: 0,
            completion: 0,
            cached_prompt: 0,
            total: 0,
        });
        entry.chats = chats;
    }

    for usage in token_usages {
        let UserTokenUsage {
            user_id,
            username,
            name,
            scenarios,
            prompt,
            completion,
            cached_prompt,
            total,
        } = usage;
        let entry = map.entry(user_id).or_insert_with(|| UserTokenStats {
            user_id,
            username,
            name,
            chats: 0,
            scenarios: 0,
            prompt: 0,
            completion: 0,
            cached_prompt: 0,
            total: 0,
        });
        entry.scenarios = scenarios;
        entry.prompt = prompt;
        entry.completion = completion;
        entry.cached_prompt = cached_prompt;
        entry.total = total;
    }

    let mut rows: Vec<UserTokenStats> = map.into_values().collect();
    rows.sort_by(|a, b| {
        b.total
            .cmp(&a.total)
            .then_with(|| a.username.cmp(&b.username))
    });
    rows.truncate(PER_USER_TOP_LIMIT);
    rows
}

/// Fill a continuous bucket series from `from` to `to` (exclusive), with
/// zero-filled buckets where the range has no data.
fn fill_timeline(
    from: NaiveDateTime,
    to: NaiveDateTime,
    granularity: Granularity,
    chats: &HashMap<NaiveDateTime, i64>,
    scenarios: &HashMap<NaiveDateTime, i64>,
    tokens: &HashMap<NaiveDateTime, i64>,
) -> Vec<TimelinePoint> {
    let mut points = Vec::new();
    let mut bucket = granularity.floor(from);
    while bucket < to {
        points.push(TimelinePoint {
            date: bucket,
            chats: chats.get(&bucket).copied().unwrap_or(0),
            scenarios: scenarios.get(&bucket).copied().unwrap_or(0),
            tokens: tokens.get(&bucket).copied().unwrap_or(0),
        });
        match granularity.next(bucket) {
            Some(next) => bucket = next,
            None => break,
        }
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dt(y: i32, m: u32, d: u32, h: u32, min: u32) -> NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(y, m, d)
            .expect("valid date")
            .and_hms_opt(h, min, 0)
            .expect("valid time")
    }

    fn token_row(user_id: Uuid, username: &str, total: i64) -> UserTokenUsage {
        UserTokenUsage {
            user_id,
            username: username.to_string(),
            name: None,
            scenarios: 2,
            prompt: 10,
            completion: 5,
            cached_prompt: 4,
            total,
        }
    }

    fn chat_row(user_id: Uuid, username: &str, chats: i64) -> UserChatCount {
        UserChatCount {
            user_id,
            username: username.to_string(),
            name: None,
            chats,
        }
    }

    #[test]
    fn merge_per_user_unions_both_sources_and_sorts_by_total() {
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        let c = Uuid::new_v4();

        let merged = merge_per_user(
            vec![token_row(a, "alice", 100), token_row(b, "bob", 300)],
            vec![chat_row(c, "carol", 3), chat_row(a, "alice", 1)],
        );

        assert_eq!(merged.len(), 3);
        assert_eq!(merged[0].username, "bob");
        assert_eq!(merged[1].username, "alice");
        assert_eq!(merged[2].username, "carol");

        let alice = &merged[1];
        assert_eq!(alice.chats, 1, "chat counts must merge into the token row");
        assert_eq!(alice.scenarios, 2);
        assert_eq!(alice.total, 100);

        let carol = &merged[2];
        assert_eq!(carol.chats, 3);
        assert_eq!(carol.scenarios, 0);
        assert_eq!(carol.total, 0);
    }

    #[test]
    fn merge_per_user_breaks_total_ties_by_username() {
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        let merged = merge_per_user(
            vec![token_row(b, "zoe", 50), token_row(a, "amy", 50)],
            vec![],
        );
        assert_eq!(merged[0].username, "amy");
        assert_eq!(merged[1].username, "zoe");
    }

    #[test]
    fn merge_per_user_keeps_only_top_limit() {
        let rows: Vec<UserTokenUsage> = (0..12)
            .map(|i| {
                token_row(
                    Uuid::new_v4(),
                    &format!("user{i:02}"),
                    (12 - i) as i64 * 100,
                )
            })
            .collect();

        let merged = merge_per_user(rows, vec![]);

        assert_eq!(merged.len(), PER_USER_TOP_LIMIT);
        assert_eq!(merged[0].username, "user00", "highest total must be first");
        assert_eq!(merged[PER_USER_TOP_LIMIT - 1].username, "user09");
        assert!(
            !merged
                .iter()
                .any(|r| r.username == "user10" || r.username == "user11"),
            "rows beyond the limit must be dropped"
        );
    }

    #[test]
    fn fill_timeline_produces_continuous_zero_filled_series() {
        let mut chats = HashMap::new();
        chats.insert(dt(2026, 3, 17, 0, 0), 5_i64);

        let points = fill_timeline(
            dt(2026, 3, 16, 14, 0),
            dt(2026, 3, 19, 0, 0),
            Granularity::Day,
            &chats,
            &HashMap::new(),
            &HashMap::new(),
        );

        assert_eq!(points.len(), 3, "buckets 16, 17, 18 (`to` is exclusive)");
        assert_eq!(points[0].date, dt(2026, 3, 16, 0, 0));
        assert_eq!(points[0].chats, 0);
        assert_eq!(points[1].chats, 5);
        assert_eq!(points[2].chats, 0);
    }

    #[test]
    fn fill_timeline_empty_range_yields_no_points() {
        let points = fill_timeline(
            dt(2026, 3, 16, 0, 0),
            dt(2026, 3, 16, 0, 0),
            Granularity::Day,
            &HashMap::new(),
            &HashMap::new(),
            &HashMap::new(),
        );
        assert!(points.is_empty());
    }
}
#[cfg(test)]
mod integration {
    use chrono::{NaiveDate, NaiveDateTime};
    use deadpool_diesel::postgres::{Manager, Pool};
    use deadpool_diesel::Runtime;
    use diesel_migrations::{embed_migrations, EmbeddedMigrations, MigrationHarness};
    use tokio::sync::OnceCell;

    use super::*;
    use crate::domain::models::statistics::Granularity;

    const MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations/");

    static TEST_POOL: OnceCell<Pool> = OnceCell::const_new();

    fn test_db_url() -> String {
        std::env::var("TEST_DATABASE_URL")
            .unwrap_or_else(|_| "postgres://chiroo:1234@127.0.0.1/chiroo_tests".to_string())
    }

    async fn get_or_create_test_pool() -> Pool {
        TEST_POOL
            .get_or_init(|| async {
                let manager = Manager::new(test_db_url(), Runtime::Tokio1);
                let pool = Pool::builder(manager)
                    .build()
                    .expect("Failed to create test pool");

                let conn = pool.get().await.expect("Failed to get connection");
                conn.interact(|conn| conn.run_pending_migrations(MIGRATIONS).map(|_| ()))
                    .await
                    .expect("interact failed")
                    .expect("migrations failed");

                pool
            })
            .await
            .clone()
    }

    fn dt(y: i32, m: u32, d: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(y, m, d)
            .expect("valid date")
            .and_hms_opt(0, 0, 0)
            .expect("valid time")
    }

    /// An empty historical window (owned by no other test) must produce a
    /// fully assembled report: zeros everywhere and a continuous, zero-filled
    /// daily timeline.
    #[tokio::test]
    #[ignore = "requires Postgres"]
    async fn get_stats_assembles_report_for_an_empty_window() {
        let pool = get_or_create_test_pool().await;
        let service = StatisticsService::new(pool);

        let from = dt(2026, 5, 10);
        let to = dt(2026, 5, 12);
        let report = service.get_stats(from, to).await.expect("get_stats");

        assert_eq!(report.chats.total, 0);
        assert_eq!(report.chats.by_scenario, vec![]);
        assert_eq!(report.scenarios.total, 0);
        assert_eq!(report.scenarios.by_name, vec![]);
        assert_eq!(report.users.new, 0);
        assert_eq!(report.users.active, 0);
        assert_eq!(report.tokens.total, 0);
        assert_eq!(report.per_user, vec![]);
        assert_eq!((report.votes.up, report.votes.down), (0, 0));
        assert_eq!(report.documents.added, 0);
        assert!(report.documents.by_kb.iter().all(|d| d.added == 0));

        assert_eq!(report.timeline.granularity, Granularity::Day);
        assert_eq!(
            report.timeline.points.len(),
            2,
            "May 10 and May 11 (`to` exclusive)"
        );
        assert!(report
            .timeline
            .points
            .iter()
            .all(|p| { p.chats == 0 && p.scenarios == 0 && p.tokens == 0 }));
    }
}
