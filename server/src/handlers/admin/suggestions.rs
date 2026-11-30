use axum::extract::State;
use axum::http::StatusCode;
use axum::response::ErrorResponse;
use axum::Json;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::models::suggestion::CreateSuggestion;
use crate::domain::models::suggestion::{Suggestion, UpdateSuggestion};
use crate::errors::AppError;
use crate::handlers::suggestions::SuggestionsResponse;
use crate::utils::{parse_optional_rfc3339, JsonExtractor, PathExtractor};
use crate::AppState;

#[derive(Serialize)]
pub struct SuggestionResponse {
    pub id: String,
    pub title: String,
    pub scenario: String,
    pub prompt: String,
    pub explanation: String,
    pub enabled: bool,
    #[serde(rename = "startsAt")]
    pub starts_at: Option<String>,
    #[serde(rename = "endsAt")]
    pub ends_at: Option<String>,
    pub active: bool,
    #[serde(rename = "createdAt")]
    pub created_at: String,
    #[serde(rename = "updatedAt")]
    pub updated_at: String,
}

impl From<&Suggestion> for SuggestionResponse {
    fn from(value: &Suggestion) -> Self {
        Self {
            id: value.id.to_string(),
            title: value.title.clone(),
            scenario: value.scenario.clone(),
            prompt: value.prompt.clone(),
            explanation: value.explanation.clone(),
            enabled: value.enabled,
            starts_at: value.starts_at.map(|dt| dt.to_rfc3339()),
            ends_at: value.ends_at.map(|dt| dt.to_rfc3339()),
            active: value.is_active(Utc::now()),
            created_at: value.created_at.to_rfc3339(),
            updated_at: value.updated_at.to_rfc3339(),
        }
    }
}

#[derive(Deserialize)]
pub struct SuggestionRequest {
    pub title: String,
    pub scenario: String,
    pub prompt: String,
    #[serde(default)]
    pub explanation: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(rename = "startsAt")]
    pub starts_at: Option<String>,
    #[serde(rename = "endsAt")]
    pub ends_at: Option<String>,
}

fn default_true() -> bool {
    true
}

impl TryFrom<SuggestionRequest> for CreateSuggestion {
    type Error = AppError;

    fn try_from(req: SuggestionRequest) -> Result<Self, Self::Error> {
        let starts_at = parse_optional_rfc3339("startsAt", req.starts_at.as_deref())?;
        let ends_at = parse_optional_rfc3339("endsAt", req.ends_at.as_deref())?;
        CreateSuggestion::new(
            req.title,
            req.scenario,
            req.prompt,
            req.explanation,
            req.enabled,
            starts_at,
            ends_at,
        )
    }
}

pub async fn list_suggestions(
    State(state): State<AppState>,
) -> Result<Json<SuggestionsResponse>, ErrorResponse> {
    let suggestions = state.suggestion_service.list_all().await?;
    Ok(Json(suggestions.into()))
}

pub async fn create_suggestion(
    State(state): State<AppState>,
    JsonExtractor(body): JsonExtractor<SuggestionRequest>,
) -> Result<(StatusCode, Json<SuggestionResponse>), ErrorResponse> {
    let suggestion = state
        .suggestion_service
        .create(CreateSuggestion::try_from(body)?)
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(SuggestionResponse::from(&suggestion)),
    ))
}

fn to_update_suggestion(id: Uuid, req: SuggestionRequest) -> Result<UpdateSuggestion, AppError> {
    let payload = CreateSuggestion::try_from(req)?;
    Ok(UpdateSuggestion::new(id, &payload))
}

pub async fn update_suggestion(
    State(state): State<AppState>,
    PathExtractor(id): PathExtractor<Uuid>,
    JsonExtractor(body): JsonExtractor<SuggestionRequest>,
) -> Result<Json<SuggestionResponse>, ErrorResponse> {
    let suggestion = to_update_suggestion(id, body)?;
    let suggestion = state.suggestion_service.update(&suggestion).await?;
    Ok(Json(SuggestionResponse::from(&suggestion)))
}

pub async fn delete_suggestion(
    State(state): State<AppState>,
    PathExtractor(id): PathExtractor<Uuid>,
) -> Result<StatusCode, ErrorResponse> {
    state.suggestion_service.delete(&id).await?;
    Ok(StatusCode::NO_CONTENT)
}
