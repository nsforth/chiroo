use axum::extract::{Query, State};
use axum::response::ErrorResponse;
use axum::Json;
use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::models::statistics::StatsReport;
use crate::errors::AppError;
use crate::utils::{parse_rfc3339, rfc3339};
use crate::AppState;

const DEFAULT_RANGE_DAYS: i64 = 30;

#[derive(Deserialize)]
pub struct StatsQuery {
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsResponse {
    pub from: String,
    pub to: String,
    pub chats: ChatsStatsResponse,
    pub scenarios: ScenariosStatsResponse,
    pub users: UsersStatsResponse,
    pub tokens: TokensStatsResponse,
    #[serde(rename = "perUser")]
    pub per_user: Vec<UserStatsResponse>,
    pub votes: VotesStatsResponse,
    pub documents: DocumentsStatsResponse,
    pub timeline: TimelineResponse,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatsStatsResponse {
    pub total: i64,
    #[serde(rename = "byScenario")]
    pub by_scenario: Vec<ScenarioCountResponse>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioCountResponse {
    pub scenario: String,
    pub count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScenariosStatsResponse {
    pub total: i64,
    pub completed: i64,
    pub failed: i64,
    #[serde(rename = "byName")]
    pub by_name: Vec<ScenarioByNameResponse>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioByNameResponse {
    pub name: String,
    pub count: i64,
    pub completed: i64,
    pub failed: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsersStatsResponse {
    pub total: i64,
    #[serde(rename = "new")]
    pub new_users: i64,
    pub active: i64,
    pub inactive: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokensStatsResponse {
    pub prompt: i64,
    pub completion: i64,
    #[serde(rename = "cachedPrompt")]
    pub cached_prompt: i64,
    pub total: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserStatsResponse {
    #[serde(rename = "userId")]
    pub user_id: String,
    pub username: String,
    pub name: Option<String>,
    pub chats: i64,
    pub scenarios: i64,
    #[serde(rename = "promptTokens")]
    pub prompt_tokens: i64,
    #[serde(rename = "completionTokens")]
    pub completion_tokens: i64,
    #[serde(rename = "cachedPromptTokens")]
    pub cached_prompt_tokens: i64,
    #[serde(rename = "totalTokens")]
    pub total_tokens: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VotesStatsResponse {
    pub up: i64,
    pub down: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentsStatsResponse {
    pub added: i64,
    #[serde(rename = "byKb")]
    pub by_kb: Vec<KbDocResponse>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KbDocResponse {
    #[serde(rename = "kbId")]
    pub kb_id: String,
    #[serde(rename = "kbName")]
    pub kb_name: String,
    pub added: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineResponse {
    pub granularity: String,
    pub points: Vec<TimelinePointResponse>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelinePointResponse {
    pub date: String,
    pub chats: i64,
    pub scenarios: i64,
    pub tokens: i64,
}

impl From<StatsReport> for StatsResponse {
    fn from(report: StatsReport) -> Self {
        Self {
            from: rfc3339(report.from),
            to: rfc3339(report.to),
            chats: ChatsStatsResponse {
                total: report.chats.total,
                by_scenario: report
                    .chats
                    .by_scenario
                    .into_iter()
                    .map(|s| ScenarioCountResponse {
                        scenario: s.name,
                        count: s.count,
                    })
                    .collect(),
            },
            scenarios: ScenariosStatsResponse {
                total: report.scenarios.total,
                completed: report.scenarios.completed,
                failed: report.scenarios.failed,
                by_name: report
                    .scenarios
                    .by_name
                    .into_iter()
                    .map(|s| ScenarioByNameResponse {
                        name: s.name,
                        count: s.total,
                        completed: s.completed,
                        failed: s.failed,
                    })
                    .collect(),
            },
            users: UsersStatsResponse {
                total: report.users.total,
                new_users: report.users.new,
                active: report.users.active,
                inactive: report.users.inactive,
            },
            tokens: TokensStatsResponse {
                prompt: report.tokens.prompt,
                completion: report.tokens.completion,
                cached_prompt: report.tokens.cached_prompt,
                total: report.tokens.total,
            },
            per_user: report
                .per_user
                .into_iter()
                .map(|u| UserStatsResponse {
                    user_id: u.user_id.to_string(),
                    username: u.username,
                    name: u.name,
                    chats: u.chats,
                    scenarios: u.scenarios,
                    prompt_tokens: u.prompt,
                    completion_tokens: u.completion,
                    cached_prompt_tokens: u.cached_prompt,
                    total_tokens: u.total,
                })
                .collect(),
            votes: VotesStatsResponse {
                up: report.votes.up,
                down: report.votes.down,
            },
            documents: DocumentsStatsResponse {
                added: report.documents.added,
                by_kb: report
                    .documents
                    .by_kb
                    .into_iter()
                    .map(|d| KbDocResponse {
                        kb_id: d.kb_id.to_string(),
                        kb_name: d.kb_name,
                        added: d.added,
                    })
                    .collect(),
            },
            timeline: TimelineResponse {
                granularity: report.timeline.granularity.as_str().to_string(),
                points: report
                    .timeline
                    .points
                    .into_iter()
                    .map(|p| TimelinePointResponse {
                        date: rfc3339(p.date),
                        chats: p.chats,
                        scenarios: p.scenarios,
                        tokens: p.tokens,
                    })
                    .collect(),
            },
        }
    }
}

pub async fn get_stats(
    State(state): State<AppState>,
    Query(query): Query<StatsQuery>,
) -> Result<Json<StatsResponse>, ErrorResponse> {
    let now = Utc::now();
    let to = match &query.to {
        Some(value) => parse_rfc3339("to", value)?.naive_utc(),
        None => now.naive_utc(),
    };
    let from = match &query.from {
        Some(value) => parse_rfc3339("from", value)?.naive_utc(),
        None => to - Duration::days(DEFAULT_RANGE_DAYS),
    };
    if from >= to {
        return Err(AppError::BadRequest("`from` must be earlier than `to`".to_string()).into());
    }

    let report = state.statistics_service.get_stats(from, to).await?;
    Ok(Json(StatsResponse::from(report)))
}
