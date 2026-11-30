use deadpool_diesel::postgres::Pool;
use tracing::{debug, info, instrument, warn};
use uuid::Uuid;

use crate::domain::models::suggestion::{CreateSuggestion, Suggestion, UpdateSuggestion};
use crate::errors::AppError;
use crate::infra::errors::InfraError;
use crate::infra::repositories::suggestion_repository;
use crate::services::scenarios::scenario_by_name;

#[derive(Clone)]
pub struct SuggestionService {
    pool: Pool,
}

impl SuggestionService {
    pub fn new(pool: Pool) -> Self {
        Self { pool }
    }

    fn validate_scenario(scenario: &str) -> Result<(), AppError> {
        if scenario_by_name(scenario).is_none() {
            return Err(AppError::BadRequest(format!(
                "unknown scenario \"{scenario}\""
            )));
        }
        Ok(())
    }

    #[instrument(skip(self))]
    pub async fn list_all(&self) -> Result<Vec<Suggestion>, AppError> {
        let result = suggestion_repository::list_all(&self.pool).await;
        match &result {
            Ok(suggestions) => debug!(suggestion_count = suggestions.len(), status = "success"),
            Err(e) => warn!(error = e.to_string(), status = "failed"),
        }
        Ok(result?)
    }

    #[instrument(skip(self))]
    pub async fn get(&self, id: &Uuid) -> Result<Suggestion, AppError> {
        let result = suggestion_repository::get_by_id(&self.pool, *id).await;
        match &result {
            Ok(Some(_)) => info!(status = "success"),
            Ok(None) => warn!(status = "not_found"),
            Err(e) => warn!(error = e.to_string(), status = "failed"),
        }
        result?.ok_or_else(|| AppError::NotFound("suggestion not found".into()))
    }

    #[instrument(skip(self, input))]
    pub async fn create(&self, input: CreateSuggestion) -> Result<Suggestion, AppError> {
        Self::validate_scenario(&input.scenario)?;
        let result = suggestion_repository::insert(&self.pool, &input).await;
        if let Err(e) = &result {
            warn!(error = e.to_string(), status = "failed");
        }
        let created = result?;
        info!(suggestion_id = created.id.to_string(), status = "success");
        Ok(created)
    }

    #[instrument(skip(self, suggestion))]
    pub async fn update(&self, suggestion: &UpdateSuggestion) -> Result<Suggestion, AppError> {
        Self::validate_scenario(&suggestion.scenario)?;
        let result = suggestion_repository::update(&self.pool, suggestion).await;
        match &result {
            Ok(updated) => info!(suggestion_id = updated.id.to_string(), status = "success"),
            Err(InfraError::NotFound(_)) => {
                warn!(
                    suggestion_id = suggestion.id.to_string(),
                    status = "not_found"
                )
            },
            Err(e) => warn!(
                suggestion_id = suggestion.id.to_string(),
                error = e.to_string(),
                status = "failed"
            ),
        }
        result.map_err(AppError::from)
    }

    #[instrument(skip(self))]
    pub async fn delete(&self, id: &Uuid) -> Result<(), AppError> {
        let result = suggestion_repository::delete(&self.pool, *id).await;
        match &result {
            Ok(true) => info!(suggestion_id = id.to_string(), status = "success"),
            Ok(false) => warn!(suggestion_id = id.to_string(), status = "not_found"),
            Err(e) => warn!(
                suggestion_id = id.to_string(),
                error = e.to_string(),
                status = "failed"
            ),
        }
        if !result? {
            return Err(AppError::NotFound("suggestion not found".into()));
        }
        Ok(())
    }
}
