use axum::extract::State;
use axum::response::ErrorResponse;
use axum::Json;
use serde::Serialize;

use crate::domain::models::suggestion::Suggestion;
use crate::handlers::admin::suggestions::SuggestionResponse;
use crate::AppState;

#[derive(Serialize)]
pub struct SuggestionsResponse {
    pub suggestions: Vec<SuggestionResponse>,
}

impl From<Vec<Suggestion>> for SuggestionsResponse {
    fn from(suggestions: Vec<Suggestion>) -> Self {
        let suggestions = suggestions.iter().map(SuggestionResponse::from).collect();
        Self { suggestions }
    }
}

pub async fn list_suggestions(
    State(state): State<AppState>,
) -> Result<Json<SuggestionsResponse>, ErrorResponse> {
    let suggestions = state.suggestion_service.list_all().await?;
    Ok(Json(suggestions.into()))
}
