// The QueryableByName derive generates initializers whose spans are
// attributed back to the field definitions, tripping this lint; the
// generated code itself is correct.
#![allow(clippy::redundant_field_names)]
use std::collections::HashMap;

use chrono::NaiveDateTime;
use diesel::deserialize::QueryableByName;
use diesel::sql_types::{BigInt, Nullable, Text, Timestamp, Timestamptz, Uuid as UuidSql};
use diesel::{BoolExpressionMethods, ExpressionMethods, QueryDsl, RunQueryDsl};
use tracing::instrument;
use uuid::Uuid;

use crate::domain::models::statistics::{
    KbDocStats, ScenarioCount, ScenarioStatusCount, TokenTotals, UserChatCount, UserTokenUsage,
    VoteStats,
};
use crate::infra::db::schema::{chats, users};
use crate::infra::errors::{map_infra_error, InfraError};

type Pool = deadpool_diesel::postgres::Pool;

/// Internal SQL projection for [`chats_by_scenario`].
#[derive(QueryableByName)]
struct ScenarioChatCountRow {
    #[diesel(sql_type = Text)]
    name: String,
    #[diesel(sql_type = BigInt)]
    cnt: i64,
}

/// Per-scenario counts of distinct chats created in the range.
///
/// A chat counts for every scenario name it has at least one scenario of
/// (created in the range), so the counts may overlap across names.
#[instrument(level = "debug", skip(pool))]
pub async fn chats_by_scenario(
    pool: &Pool,
    from: NaiveDateTime,
    to: NaiveDateTime,
) -> Result<Vec<ScenarioCount>, InfraError> {
    let conn = pool.get().await.map_err(map_infra_error)?;
    let res = conn
        .interact(move |conn| {
            diesel::sql_query(
                "SELECT s.name, COUNT(DISTINCT c.id) AS cnt
                 FROM chats c
                 JOIN scenarios s ON s.chat_id = c.id
                 WHERE c.created_at >= $1 AND c.created_at < $2
                   AND s.created_at >= $1 AND s.created_at < $2
                 GROUP BY s.name
                 ORDER BY cnt DESC, s.name",
            )
            .bind::<Timestamptz, _>(from)
            .bind::<Timestamptz, _>(to)
            .load::<ScenarioChatCountRow>(conn)
        })
        .await
        .map_err(map_infra_error)?
        .map_err(map_infra_error)?;

    Ok(res
        .into_iter()
        .map(|r| ScenarioCount {
            name: r.name,
            count: r.cnt,
        })
        .collect())
}

#[instrument(level = "debug", skip(pool))]
pub async fn chats_total(
    pool: &Pool,
    from: NaiveDateTime,
    to: NaiveDateTime,
) -> Result<i64, InfraError> {
    let conn = pool.get().await.map_err(map_infra_error)?;
    let res = conn
        .interact(move |conn| {
            chats::table
                .filter(chats::created_at.ge(from).and(chats::created_at.lt(to)))
                .select(diesel::dsl::count_star())
                .first(conn)
        })
        .await
        .map_err(map_infra_error)?
        .map_err(map_infra_error)?;

    Ok(res)
}

/// Internal SQL projection for [`scenarios_by_status`].
#[derive(QueryableByName)]
struct ScenarioStatusRow {
    #[diesel(sql_type = Text)]
    name: String,
    #[diesel(sql_type = BigInt)]
    total: i64,
    #[diesel(sql_type = BigInt)]
    completed: i64,
    #[diesel(sql_type = BigInt)]
    failed: i64,
}

#[instrument(level = "debug", skip(pool))]
pub async fn scenarios_by_status(
    pool: &Pool,
    from: NaiveDateTime,
    to: NaiveDateTime,
) -> Result<Vec<ScenarioStatusCount>, InfraError> {
    let conn = pool.get().await.map_err(map_infra_error)?;
    let res = conn
        .interact(move |conn| {
            diesel::sql_query(
                "SELECT name,
                        COUNT(*) AS total,
                        COUNT(*) FILTER (WHERE status = 'completed') AS completed,
                        COUNT(*) FILTER (WHERE status = 'failed') AS failed
                 FROM scenarios
                 WHERE created_at >= $1 AND created_at < $2
                 GROUP BY name
                 ORDER BY total DESC, name",
            )
            .bind::<Timestamptz, _>(from)
            .bind::<Timestamptz, _>(to)
            .load::<ScenarioStatusRow>(conn)
        })
        .await
        .map_err(map_infra_error)?
        .map_err(map_infra_error)?;

    Ok(res
        .into_iter()
        .map(|r| ScenarioStatusCount {
            name: r.name,
            total: r.total,
            completed: r.completed,
            failed: r.failed,
        })
        .collect())
}

#[instrument(level = "debug", skip(pool))]
pub async fn users_new(
    pool: &Pool,
    from: NaiveDateTime,
    to: NaiveDateTime,
) -> Result<i64, InfraError> {
    let conn = pool.get().await.map_err(map_infra_error)?;
    let res = conn
        .interact(move |conn| {
            users::table
                .filter(users::created_at.ge(from).and(users::created_at.lt(to)))
                .select(diesel::dsl::count_star())
                .first(conn)
        })
        .await
        .map_err(map_infra_error)?
        .map_err(map_infra_error)?;

    Ok(res)
}

#[instrument(level = "debug", skip(pool))]
pub async fn users_active(
    pool: &Pool,
    from: NaiveDateTime,
    to: NaiveDateTime,
) -> Result<i64, InfraError> {
    let conn = pool.get().await.map_err(map_infra_error)?;
    let res = conn
        .interact(move |conn| {
            users::table
                .filter(
                    users::last_login_at
                        .ge(from)
                        .and(users::last_login_at.lt(to)),
                )
                .select(diesel::dsl::count_star())
                .first(conn)
        })
        .await
        .map_err(map_infra_error)?
        .map_err(map_infra_error)?;

    Ok(res)
}

/// Users that existed by the end of the range and never signed in during it:
/// their last login is before `from` or they never signed in at all.
#[instrument(level = "debug", skip(pool))]
pub async fn users_inactive_before(
    pool: &Pool,
    from: NaiveDateTime,
    to: NaiveDateTime,
) -> Result<i64, InfraError> {
    let conn = pool.get().await.map_err(map_infra_error)?;
    let res = conn
        .interact(move |conn| {
            users::table
                .filter(
                    users::created_at.lt(to).and(
                        users::last_login_at
                            .is_null()
                            .or(users::last_login_at.lt(from)),
                    ),
                )
                .select(diesel::dsl::count_star())
                .first(conn)
        })
        .await
        .map_err(map_infra_error)?
        .map_err(map_infra_error)?;

    Ok(res)
}

#[instrument(level = "debug", skip(pool))]
pub async fn users_total(pool: &Pool) -> Result<i64, InfraError> {
    let conn = pool.get().await.map_err(map_infra_error)?;
    let res = conn
        .interact(move |conn| users::table.select(diesel::dsl::count_star()).first(conn))
        .await
        .map_err(map_infra_error)?
        .map_err(map_infra_error)?;

    Ok(res)
}

/// Internal SQL projection for [`tokens_total`].
#[derive(QueryableByName)]
struct TokenTotalsRow {
    #[diesel(sql_type = BigInt)]
    prompt: i64,
    #[diesel(sql_type = BigInt)]
    completion: i64,
    #[diesel(sql_type = BigInt)]
    cached: i64,
    #[diesel(sql_type = BigInt)]
    total: i64,
}

#[instrument(level = "debug", skip(pool))]
pub async fn tokens_total(
    pool: &Pool,
    from: NaiveDateTime,
    to: NaiveDateTime,
) -> Result<TokenTotals, InfraError> {
    let conn = pool.get().await.map_err(map_infra_error)?;
    let res = conn
        .interact(move |conn| {
            diesel::sql_query(
                "SELECT COALESCE(SUM((token_usage->>'promptTokens')::bigint), 0)::bigint AS prompt,
                        COALESCE(SUM((token_usage->>'completionTokens')::bigint), 0)::bigint AS completion,
                        COALESCE(SUM((token_usage->>'cachedPromptTokens')::bigint), 0)::bigint AS cached,
                        COALESCE(SUM((token_usage->>'totalTokens')::bigint), 0)::bigint AS total
                 FROM scenarios
                 WHERE created_at >= $1 AND created_at < $2
                   AND token_usage IS NOT NULL",
            )
            .bind::<Timestamptz, _>(from)
            .bind::<Timestamptz, _>(to)
            .load::<TokenTotalsRow>(conn)
        })
        .await
        .map_err(map_infra_error)?
        .map_err(map_infra_error)?;

    Ok(res.first().map_or_default(|r| TokenTotals {
        prompt: r.prompt,
        completion: r.completion,
        cached_prompt: r.cached,
        total: r.total,
    }))
}

/// Internal SQL projection for [`tokens_by_user`]; mapped to `UserTokenUsage`
/// before leaving the repository.
#[derive(QueryableByName)]
struct UserTokenRow {
    #[diesel(sql_type = UuidSql)]
    user_id: Uuid,
    #[diesel(sql_type = Text)]
    username: String,
    #[diesel(sql_type = Nullable<Text>)]
    name: Option<String>,
    #[diesel(sql_type = BigInt)]
    scenarios: i64,
    #[diesel(sql_type = BigInt)]
    prompt: i64,
    #[diesel(sql_type = BigInt)]
    completion: i64,
    #[diesel(sql_type = BigInt)]
    cached: i64,
    #[diesel(sql_type = BigInt)]
    total: i64,
}

#[instrument(level = "debug", skip(pool))]
pub async fn tokens_by_user(
    pool: &Pool,
    from: NaiveDateTime,
    to: NaiveDateTime,
) -> Result<Vec<UserTokenUsage>, InfraError> {
    let conn = pool.get().await.map_err(map_infra_error)?;
    let res = conn
        .interact(move |conn| {
            diesel::sql_query(
                "SELECT u.id AS user_id,
                        u.username,
                        u.name,
                        COUNT(s.id) AS scenarios,
                        COALESCE(SUM((s.token_usage->>'promptTokens')::bigint), 0)::bigint AS prompt,
                        COALESCE(SUM((s.token_usage->>'completionTokens')::bigint), 0)::bigint AS completion,
                        COALESCE(SUM((s.token_usage->>'cachedPromptTokens')::bigint), 0)::bigint AS cached,
                        COALESCE(SUM((s.token_usage->>'totalTokens')::bigint), 0)::bigint AS total
                 FROM scenarios s
                 JOIN chats c ON c.id = s.chat_id
                 JOIN users u ON u.id = c.owner
                 WHERE s.created_at >= $1 AND s.created_at < $2
                 GROUP BY u.id, u.username, u.name
                 ORDER BY total DESC, u.username",
            )
            .bind::<Timestamptz, _>(from)
            .bind::<Timestamptz, _>(to)
            .load::<UserTokenRow>(conn)
        })
        .await
        .map_err(map_infra_error)?
        .map_err(map_infra_error)?;

    Ok(res
        .into_iter()
        .map(|r| UserTokenUsage {
            user_id: r.user_id,
            username: r.username,
            name: r.name,
            scenarios: r.scenarios,
            prompt: r.prompt,
            completion: r.completion,
            cached_prompt: r.cached,
            total: r.total,
        })
        .collect())
}

/// Internal SQL projection for [`chats_by_user`]; mapped to `UserChatCount`
/// before leaving the repository.
#[derive(QueryableByName)]
struct UserChatRow {
    #[diesel(sql_type = UuidSql)]
    user_id: Uuid,
    #[diesel(sql_type = Text)]
    username: String,
    #[diesel(sql_type = Nullable<Text>)]
    name: Option<String>,
    #[diesel(sql_type = BigInt)]
    chats: i64,
}

#[instrument(level = "debug", skip(pool))]
pub async fn chats_by_user(
    pool: &Pool,
    from: NaiveDateTime,
    to: NaiveDateTime,
) -> Result<Vec<UserChatCount>, InfraError> {
    let conn = pool.get().await.map_err(map_infra_error)?;
    let res = conn
        .interact(move |conn| {
            diesel::sql_query(
                "SELECT u.id AS user_id,
                        u.username,
                        u.name,
                        COUNT(c.id) AS chats
                 FROM chats c
                 JOIN users u ON u.id = c.owner
                 WHERE c.created_at >= $1 AND c.created_at < $2
                 GROUP BY u.id, u.username, u.name",
            )
            .bind::<Timestamptz, _>(from)
            .bind::<Timestamptz, _>(to)
            .load::<UserChatRow>(conn)
        })
        .await
        .map_err(map_infra_error)?
        .map_err(map_infra_error)?;

    Ok(res
        .into_iter()
        .map(|r| UserChatCount {
            user_id: r.user_id,
            username: r.username,
            name: r.name,
            chats: r.chats,
        })
        .collect())
}

/// Internal SQL projection for [`votes_stats`].
#[derive(QueryableByName)]
struct VoteCountsRow {
    #[diesel(sql_type = BigInt)]
    up_votes: i64,
    #[diesel(sql_type = BigInt)]
    down_votes: i64,
}

#[instrument(level = "debug", skip(pool))]
pub async fn votes_stats(
    pool: &Pool,
    from: NaiveDateTime,
    to: NaiveDateTime,
) -> Result<VoteStats, InfraError> {
    let conn = pool.get().await.map_err(map_infra_error)?;
    let res = conn
        .interact(move |conn| {
            diesel::sql_query(
                "SELECT COUNT(*) FILTER (WHERE is_upvoted) AS up_votes,
                        COUNT(*) FILTER (WHERE NOT is_upvoted) AS down_votes
                 FROM votes
                 WHERE created_at >= $1 AND created_at < $2",
            )
            .bind::<Timestamptz, _>(from)
            .bind::<Timestamptz, _>(to)
            .load::<VoteCountsRow>(conn)
        })
        .await
        .map_err(map_infra_error)?
        .map_err(map_infra_error)?;

    Ok(res
        .first()
        .map_or(VoteStats { up: 0, down: 0 }, |r| VoteStats {
            up: r.up_votes,
            down: r.down_votes,
        }))
}

/// Internal SQL projection for [`documents_by_kb`].
#[derive(QueryableByName)]
struct KbDocCountRow {
    #[diesel(sql_type = UuidSql)]
    kb_id: Uuid,
    #[diesel(sql_type = Text)]
    kb_name: String,
    #[diesel(sql_type = BigInt)]
    added: i64,
}

#[instrument(level = "debug", skip(pool))]
pub async fn documents_by_kb(
    pool: &Pool,
    from: NaiveDateTime,
    to: NaiveDateTime,
) -> Result<Vec<KbDocStats>, InfraError> {
    let conn = pool.get().await.map_err(map_infra_error)?;
    let res = conn
        .interact(move |conn| {
            diesel::sql_query(
                "SELECT kb.id AS kb_id,
                        kb.name AS kb_name,
                        COUNT(d.id) AS added
                 FROM knowledge_bases kb
                 LEFT JOIN documents d
                   ON d.kb_id = kb.id
                  AND d.created_at >= $1 AND d.created_at < $2
                 GROUP BY kb.id, kb.name
                 ORDER BY added DESC, kb_name",
            )
            .bind::<Timestamptz, _>(from)
            .bind::<Timestamptz, _>(to)
            .load::<KbDocCountRow>(conn)
        })
        .await
        .map_err(map_infra_error)?
        .map_err(map_infra_error)?;

    Ok(res
        .into_iter()
        .map(|r| KbDocStats {
            kb_id: r.kb_id,
            kb_name: r.kb_name,
            added: r.added,
        })
        .collect())
}

#[derive(QueryableByName)]
struct BucketRow {
    #[diesel(sql_type = Timestamp)]
    bucket: NaiveDateTime,
    #[diesel(sql_type = BigInt)]
    cnt: i64,
}

const CHAT_BUCKETS_SQL: &str =
    "SELECT date_trunc($3, created_at AT TIME ZONE 'UTC') AS bucket, COUNT(*) AS cnt
     FROM chats
     WHERE created_at >= $1 AND created_at < $2
     GROUP BY date_trunc($3, created_at AT TIME ZONE 'UTC')
     ORDER BY bucket";

const SCENARIO_BUCKETS_SQL: &str =
    "SELECT date_trunc($3, created_at AT TIME ZONE 'UTC') AS bucket, COUNT(*) AS cnt
     FROM scenarios
     WHERE created_at >= $1 AND created_at < $2
     GROUP BY date_trunc($3, created_at AT TIME ZONE 'UTC')
     ORDER BY bucket";

const TOKEN_BUCKETS_SQL: &str = "SELECT date_trunc($3, created_at AT TIME ZONE 'UTC') AS bucket,
            COALESCE(SUM((token_usage->>'totalTokens')::bigint), 0)::bigint AS cnt
     FROM scenarios
     WHERE created_at >= $1 AND created_at < $2
       AND token_usage IS NOT NULL
     GROUP BY date_trunc($3, created_at AT TIME ZONE 'UTC')
     ORDER BY bucket";

async fn load_bucket_counts(
    pool: &Pool,
    from: NaiveDateTime,
    to: NaiveDateTime,
    granularity: &str,
    sql: &'static str,
) -> Result<HashMap<NaiveDateTime, i64>, InfraError> {
    let granularity = granularity.to_string();
    let conn = pool.get().await.map_err(map_infra_error)?;
    let res = conn
        .interact(move |conn| {
            diesel::sql_query(sql)
                .bind::<Timestamptz, _>(from)
                .bind::<Timestamptz, _>(to)
                .bind::<Text, _>(granularity)
                .load::<BucketRow>(conn)
        })
        .await
        .map_err(map_infra_error)?
        .map_err(map_infra_error)?;

    Ok(res.into_iter().map(|r| (r.bucket, r.cnt)).collect())
}

#[instrument(level = "debug", skip(pool))]
pub async fn timeline_chats(
    pool: &Pool,
    from: NaiveDateTime,
    to: NaiveDateTime,
    granularity: &str,
) -> Result<HashMap<NaiveDateTime, i64>, InfraError> {
    load_bucket_counts(pool, from, to, granularity, CHAT_BUCKETS_SQL).await
}

#[instrument(level = "debug", skip(pool))]
pub async fn timeline_scenarios(
    pool: &Pool,
    from: NaiveDateTime,
    to: NaiveDateTime,
    granularity: &str,
) -> Result<HashMap<NaiveDateTime, i64>, InfraError> {
    load_bucket_counts(pool, from, to, granularity, SCENARIO_BUCKETS_SQL).await
}

#[instrument(level = "debug", skip(pool))]
pub async fn timeline_tokens(
    pool: &Pool,
    from: NaiveDateTime,
    to: NaiveDateTime,
    granularity: &str,
) -> Result<HashMap<NaiveDateTime, i64>, InfraError> {
    load_bucket_counts(pool, from, to, granularity, TOKEN_BUCKETS_SQL).await
}
#[cfg(test)]
mod integration {
    use super::*;
    use chrono::{Duration, NaiveDate, NaiveDateTime};
    use deadpool_diesel::postgres::{Manager, Pool};
    use deadpool_diesel::Runtime;
    use diesel::sql_types::{Json, Text as TextSql, Timestamptz as TzSql, Uuid as UuidSql};
    use diesel::{sql_query, RunQueryDsl};
    use diesel_migrations::{embed_migrations, EmbeddedMigrations, MigrationHarness};
    use serde_json::json;
    use tokio::sync::OnceCell;
    use uuid::Uuid;

    use crate::domain::models::chat::Chat;
    use crate::domain::models::knowledge_base::CreateKnowledgeBase;
    use crate::domain::models::messages::Message;
    use crate::domain::models::scenario::{Scenario, ScenarioStatus};
    use crate::domain::models::statistics::{ScenarioCount, ScenarioStatusCount};
    use crate::domain::models::token_usage::TokenUsage;
    use crate::infra::repositories::chat_repository::{self, NewChatDb};
    use crate::infra::repositories::knowledge_base_repository;
    use crate::infra::repositories::scenario_repository;
    use crate::infra::repositories::user_repository;
    use crate::infra::repositories::vote_repository::{self, NewVoteDb};

    const MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations/");

    static TEST_POOL: OnceCell<Pool> = OnceCell::const_new();

    /// Statistics tests share one database and their windows are disjoint, but
    /// some queries (`users_inactive_before`) scan the whole `users` table, so
    /// fixtures of one test would leak into another's assertions when run in
    /// parallel. The lock serializes them.
    static TEST_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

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

    async fn delete_between(
        pool: &Pool,
        table: &'static str,
        from: NaiveDateTime,
        to: NaiveDateTime,
    ) {
        let sql = format!("DELETE FROM {table} WHERE created_at >= $1 AND created_at < $2");
        let conn = pool.get().await.expect("pool get");
        conn.interact(move |conn| {
            sql_query(sql.as_str())
                .bind::<TzSql, _>(from)
                .bind::<TzSql, _>(to)
                .execute(conn)
        })
        .await
        .expect("interact failed")
        .expect("delete failed");
    }

    async fn set_created_at(pool: &Pool, table: &'static str, id: Uuid, at: NaiveDateTime) {
        let sql = format!("UPDATE {table} SET created_at = $1 WHERE id = $2");
        let conn = pool.get().await.expect("pool get");
        conn.interact(move |conn| {
            sql_query(sql.as_str())
                .bind::<TzSql, _>(at)
                .bind::<UuidSql, _>(id)
                .execute(conn)
        })
        .await
        .expect("interact failed")
        .expect("update created_at failed");
    }

    async fn insert_document(pool: &Pool, id: &str, kb_id: Uuid, created: NaiveDateTime) {
        let id = id.to_string();
        let conn = pool.get().await.expect("pool get");
        conn.interact(move |conn| {
            sql_query(
                "INSERT INTO documents
                    (id, kb_id, title, url, version, mime_type, metadata, created_at, updated_at)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $8)",
            )
            .bind::<TextSql, _>(id)
            .bind::<UuidSql, _>(kb_id)
            .bind::<TextSql, _>("stats fixture")
            .bind::<TextSql, _>("")
            .bind::<TextSql, _>("v1")
            .bind::<TextSql, _>("text/plain")
            .bind::<Json, _>(json!({}))
            .bind::<TzSql, _>(created)
            .execute(conn)
        })
        .await
        .expect("interact failed")
        .expect("insert document failed");
    }

    /// Remove fixtures of a previous run: every statistics test owns a unique
    /// historical window, and all of its fixture rows (users, chats, knowledge
    /// bases) carry `created_at` inside the window widened by 5 days on each
    /// side. Windows are disjoint, so the cleanup can never touch another
    /// test's data. Chat deletion cascades to scenarios/rounds/votes, KB
    /// deletion cascades to documents.
    async fn cleanup_window(pool: &Pool, w0: NaiveDateTime, w1: NaiveDateTime) {
        let lo = w0 - Duration::days(5);
        let hi = w1 + Duration::days(5);
        delete_between(pool, "chats", lo, hi).await;
        delete_between(pool, "users", lo, hi).await;
        delete_between(pool, "knowledge_bases", lo, hi).await;
    }

    async fn make_user(pool: &Pool, created: Option<NaiveDateTime>) -> Uuid {
        let suffix = Uuid::new_v4();
        let user = user_repository::upsert(
            pool,
            &format!("stats-{suffix}"),
            "oidc",
            None,
            &format!("stats-{suffix}"),
            None,
            None,
        )
        .await
        .expect("upsert user");
        if let Some(at) = created {
            set_created_at(pool, "users", user.id, at).await;
        }
        user.id
    }

    async fn make_chat(pool: &Pool, owner: Uuid, created: NaiveDateTime) -> Chat {
        let chat: Chat = chat_repository::insert(pool, NewChatDb::new(owner, None))
            .await
            .expect("insert chat")
            .into();
        set_created_at(pool, "chats", chat.id.0, created).await;
        chat
    }

    async fn make_scenario(
        pool: &Pool,
        chat: &Chat,
        name: &str,
        status: ScenarioStatus,
        usage: Option<TokenUsage>,
        created: NaiveDateTime,
    ) -> Uuid {
        let mut scenario = Scenario::new(
            chat.id,
            name.to_string(),
            status,
            Message::user(chat.id, "question".to_string()),
        );
        scenario.usage = usage;
        let scenario = scenario_repository::insert_scenario(pool, &scenario)
            .await
            .expect("insert scenario");
        set_created_at(pool, "scenarios", scenario.id.0, created).await;
        scenario.id.0
    }

    async fn make_kb(pool: &Pool, created: NaiveDateTime) -> Uuid {
        let kb = knowledge_base_repository::insert(
            pool,
            &CreateKnowledgeBase {
                name: format!("stats-kb-{}", Uuid::new_v4()),
                description: String::new(),
                public: false,
                metadata: json!({}),
                language: None,
                indexes: None,
                acl: false,
            },
        )
        .await
        .expect("insert kb");
        set_created_at(pool, "knowledge_bases", kb.id.0, created).await;
        kb.id.0
    }

    #[tokio::test]
    #[ignore = "requires Postgres"]
    async fn chat_scenario_token_and_vote_metrics_respect_the_window() {
        let _lock = TEST_LOCK.lock().await;
        let pool = get_or_create_test_pool().await;
        let w0 = dt(2026, 1, 5);
        let w1 = dt(2026, 1, 15);
        cleanup_window(&pool, w0, w1).await;

        let user = make_user(&pool, Some(w0 + Duration::days(1))).await;
        let chat_in = make_chat(&pool, user, w0 + Duration::days(2)).await;
        let chat_before = make_chat(&pool, user, w0 - Duration::days(1)).await;
        // `from` is inclusive: a chat created exactly at `from` must be counted.
        let _chat_at_from = make_chat(&pool, user, w0).await;
        // `to` is exclusive: a chat created exactly at `to` must not be counted.
        let _chat_at_to = make_chat(&pool, user, w1).await;

        let s_simple = make_scenario(
            &pool,
            &chat_in,
            "simple",
            ScenarioStatus::Completed,
            Some(TokenUsage {
                prompt_tokens: 100,
                completion_tokens: 50,
                total_tokens: 150,
                cached_prompt_tokens: 30,
                max_prompt_tokens: 100,
            }),
            w0 + Duration::days(2),
        )
        .await;
        let s_dr = make_scenario(
            &pool,
            &chat_in,
            "deep_research",
            ScenarioStatus::Failed,
            None,
            w0 + Duration::days(3),
        )
        .await;
        let s_old = make_scenario(
            &pool,
            &chat_before,
            "simple",
            ScenarioStatus::Completed,
            None,
            w0 - Duration::days(1),
        )
        .await;

        // Votes are keyed by (chat, scenario): one vote per scenario, so the
        // up- and down-votes live on different scenarios.
        for (scenario_id, chat_id, up, at) in [
            (s_simple, chat_in.id.0, true, w0 + Duration::days(4)),
            (s_dr, chat_in.id.0, false, w0 + Duration::days(5)),
            // A vote outside the window must not be counted.
            (s_old, chat_before.id.0, true, w0 - Duration::days(1)),
        ] {
            vote_repository::upsert_vote(
                &pool,
                NewVoteDb {
                    chat_id,
                    scenario_id,
                    is_upvoted: up,
                    created_at: at,
                },
            )
            .await
            .expect("upsert vote");
        }

        assert_eq!(
            chats_total(&pool, w0, w1).await.unwrap(),
            2,
            "`from` inclusive (chat at `from`), `to` exclusive (chat at `to` dropped)"
        );

        let mut by_scenario = chats_by_scenario(&pool, w0, w1).await.unwrap();
        by_scenario.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(
            by_scenario,
            vec![
                ScenarioCount {
                    name: "deep_research".into(),
                    count: 1
                },
                ScenarioCount {
                    name: "simple".into(),
                    count: 1
                },
            ]
        );

        let mut by_status = scenarios_by_status(&pool, w0, w1).await.unwrap();
        by_status.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(
            by_status,
            vec![
                ScenarioStatusCount {
                    name: "deep_research".into(),
                    total: 1,
                    completed: 0,
                    failed: 1
                },
                ScenarioStatusCount {
                    name: "simple".into(),
                    total: 1,
                    completed: 1,
                    failed: 0
                },
            ]
        );

        let tokens = tokens_total(&pool, w0, w1).await.unwrap();
        assert_eq!(
            (
                tokens.prompt,
                tokens.completion,
                tokens.cached_prompt,
                tokens.total
            ),
            (100, 50, 30, 150)
        );

        let token_rows = tokens_by_user(&pool, w0, w1).await.unwrap();
        assert_eq!(token_rows.len(), 1);
        assert_eq!(token_rows[0].user_id, user);
        assert_eq!(token_rows[0].scenarios, 2);
        assert_eq!(token_rows[0].prompt, 100);
        assert_eq!(token_rows[0].completion, 50);
        assert_eq!(token_rows[0].cached_prompt, 30);
        assert_eq!(token_rows[0].total, 150);

        let chat_rows = chats_by_user(&pool, w0, w1).await.unwrap();
        assert_eq!(chat_rows.len(), 1);
        assert_eq!(chat_rows[0].user_id, user);
        assert_eq!(chat_rows[0].chats, 2);

        let votes = votes_stats(&pool, w0, w1).await.unwrap();
        assert_eq!((votes.up, votes.down), (1, 1));

        let tl_chats = timeline_chats(&pool, w0, w1, "day").await.unwrap();
        assert_eq!(tl_chats.len(), 2);
        assert_eq!(tl_chats[&w0], 1);
        assert_eq!(tl_chats[&(w0 + Duration::days(2))], 1);

        // `w0` (2026-01-05) is a Monday, so both in-window chats truncate into
        // the same week bucket. Pins the Postgres `date_trunc('week')` alignment
        // against the Rust-side `Granularity::floor` and the UTC bucket keys.
        let tl_week = timeline_chats(&pool, w0, w1, "week").await.unwrap();
        assert_eq!(tl_week.len(), 1);
        assert_eq!(tl_week[&w0], 2);

        let tl_scenarios = timeline_scenarios(&pool, w0, w1, "day").await.unwrap();
        assert_eq!(tl_scenarios.len(), 2);
        assert_eq!(tl_scenarios[&(w0 + Duration::days(2))], 1);
        assert_eq!(tl_scenarios[&(w0 + Duration::days(3))], 1);

        let tl_tokens = timeline_tokens(&pool, w0, w1, "day").await.unwrap();
        assert_eq!(tl_tokens.len(), 1);
        assert_eq!(tl_tokens[&(w0 + Duration::days(2))], 150);
    }

    #[tokio::test]
    #[ignore = "requires Postgres"]
    async fn user_metrics_classify_new_active_and_inactive() {
        let _lock = TEST_LOCK.lock().await;
        let pool = get_or_create_test_pool().await;
        let w0 = dt(2026, 2, 10);
        let w1 = dt(2026, 2, 20);
        cleanup_window(&pool, w0, w1).await;

        // `users_inactive_before` scans the whole table, so fixtures of other
        // (serialized) tests may legitimately match; assert the delta instead.
        let base_inactive = users_inactive_before(&pool, w0, w1).await.unwrap();

        // Created inside the window, never signed in.
        let _u_new = make_user(&pool, Some(w0 + Duration::days(1))).await;
        // Created before the window, signed in during it.
        let u_active = make_user(&pool, Some(w0 - Duration::days(4))).await;
        user_repository::set_last_login(&pool, u_active, w0 + Duration::days(2))
            .await
            .expect("set last login");
        // Created and last seen before the window.
        let u_dormant = make_user(&pool, Some(w0 - Duration::days(2))).await;
        user_repository::set_last_login(&pool, u_dormant, w0 - Duration::days(1))
            .await
            .expect("set last login");
        // Created before the window, never signed in.
        let _u_never = make_user(&pool, Some(w0 - Duration::days(1))).await;
        // Created after the window: never had a chance to be active in it.
        let _u_future = make_user(&pool, Some(w1 + Duration::days(1))).await;

        assert_eq!(users_new(&pool, w0, w1).await.unwrap(), 1);
        assert_eq!(users_active(&pool, w0, w1).await.unwrap(), 1);
        // +3: u_new, u_dormant and u_never; u_active signed in inside the
        // window, u_future did not exist yet at its end.
        let after_inactive = users_inactive_before(&pool, w0, w1).await.unwrap();
        assert_eq!(after_inactive, base_inactive + 3);
        assert!(users_total(&pool).await.unwrap() >= 5);
    }

    #[tokio::test]
    #[ignore = "requires Postgres"]
    async fn documents_by_kb_reports_every_kb_with_window_counts() {
        let _lock = TEST_LOCK.lock().await;
        let pool = get_or_create_test_pool().await;
        let w0 = dt(2026, 3, 10);
        let w1 = dt(2026, 3, 20);
        cleanup_window(&pool, w0, w1).await;

        let kb_with_docs = make_kb(&pool, w0).await;
        insert_document(
            &pool,
            &format!("doc-{}", Uuid::new_v4()),
            kb_with_docs,
            w0 + Duration::days(1),
        )
        .await;
        insert_document(
            &pool,
            &format!("doc-{}", Uuid::new_v4()),
            kb_with_docs,
            w0 + Duration::days(2),
        )
        .await;
        // Out of window: not counted.
        insert_document(
            &pool,
            &format!("doc-{}", Uuid::new_v4()),
            kb_with_docs,
            w0 - Duration::days(2),
        )
        .await;

        let kb_empty = make_kb(&pool, w0 + Duration::days(1)).await;

        let rows = documents_by_kb(&pool, w0, w1).await.unwrap();
        let row = rows
            .iter()
            .find(|r| r.kb_id == kb_with_docs)
            .expect("kb with docs");
        assert_eq!(row.added, 2);
        let row = rows.iter().find(|r| r.kb_id == kb_empty).expect("empty kb");
        assert_eq!(row.added, 0);
    }

    /// Bucket keys must stay UTC-aligned even when the database session
    /// timezone is not UTC: the bucket SQL truncates `created_at AT TIME ZONE
    /// 'UTC'`, and the returned keys must match the UTC-naive keys the service
    /// zero-fills with. Runs the real bucket SQL on a connection pinned to a
    /// non-UTC session timezone.
    #[tokio::test]
    #[ignore = "requires Postgres"]
    async fn bucket_keys_are_utc_in_non_utc_sessions() {
        let _lock = TEST_LOCK.lock().await;
        let pool = get_or_create_test_pool().await;
        let w0 = dt(2026, 6, 1);
        let w1 = dt(2026, 6, 8);
        cleanup_window(&pool, w0, w1).await;

        let user = make_user(&pool, Some(w0 + Duration::days(1))).await;
        make_chat(&pool, user, w0 + Duration::days(1)).await;

        let conn = pool.get().await.expect("pool get");
        let buckets = conn
            .interact(move |conn| {
                diesel::sql_query("SET timezone = 'Europe/Moscow'").execute(conn)?;
                let res = sql_query(CHAT_BUCKETS_SQL)
                    .bind::<TzSql, _>(w0)
                    .bind::<TzSql, _>(w1)
                    .bind::<TextSql, _>("day")
                    .load::<BucketRow>(conn);
                diesel::sql_query("SET timezone = 'UTC'").execute(conn)?;
                res
            })
            .await
            .expect("interact failed")
            .expect("bucket query failed");

        assert_eq!(buckets.len(), 1);
        assert_eq!(
            (buckets[0].bucket, buckets[0].cnt),
            (w0 + Duration::days(1), 1)
        );
    }

    #[tokio::test]
    #[ignore = "requires Postgres"]
    async fn set_last_login_records_the_timestamp() {
        let _lock = TEST_LOCK.lock().await;
        let pool = get_or_create_test_pool().await;
        let w0 = dt(2026, 4, 10);
        let w1 = dt(2026, 4, 20);
        cleanup_window(&pool, w0, w1).await;

        let user_id = make_user(&pool, Some(w0 + Duration::days(1))).await;
        let fresh = user_repository::find_by_id(&pool, user_id)
            .await
            .unwrap()
            .expect("user");
        assert!(
            fresh.last_login_at.is_none(),
            "upsert must not set last_login_at"
        );

        let at = w0 + Duration::days(2);
        user_repository::set_last_login(&pool, user_id, at)
            .await
            .expect("set_last_login");
        let updated = user_repository::find_by_id(&pool, user_id)
            .await
            .unwrap()
            .expect("user");
        assert_eq!(updated.last_login_at, Some(at));

        // Monotonicity: writing an older timestamp afterwards must not regress
        // the field (compare-and-set predicate in `set_last_login`).
        user_repository::set_last_login(&pool, user_id, w0)
            .await
            .expect("set_last_login older");
        let after_older = user_repository::find_by_id(&pool, user_id)
            .await
            .unwrap()
            .expect("user");
        assert_eq!(
            after_older.last_login_at,
            Some(at),
            "last_login_at must never move backwards"
        );
    }
}
