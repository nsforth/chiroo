use chrono::{DateTime, Utc};
use diesel::deserialize::Queryable;
use diesel::{
    ExpressionMethods, Insertable, OptionalExtension, QueryDsl, RunQueryDsl, Selectable,
    SelectableHelper,
};
use tracing::instrument;
use uuid::Uuid;

use crate::domain::models::suggestion::{CreateSuggestion, Suggestion, UpdateSuggestion};
use crate::infra::db::schema::suggestions;
use crate::infra::errors::{map_infra_error, InfraError};

#[derive(Queryable, Selectable)]
#[diesel(table_name = suggestions)]
#[diesel(check_for_backend(diesel::pg::Pg))]
struct SuggestionDb {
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

#[derive(Insertable)]
#[diesel(table_name = suggestions)]
struct NewSuggestionDb {
    title: String,
    scenario: String,
    prompt: String,
    explanation: String,
    enabled: bool,
    starts_at: Option<DateTime<Utc>>,
    ends_at: Option<DateTime<Utc>>,
}

impl From<&CreateSuggestion> for NewSuggestionDb {
    fn from(suggestion: &CreateSuggestion) -> Self {
        Self {
            title: suggestion.title.clone(),
            scenario: suggestion.scenario.clone(),
            prompt: suggestion.prompt.clone(),
            explanation: suggestion.explanation.clone(),
            enabled: suggestion.enabled,
            starts_at: suggestion.starts_at,
            ends_at: suggestion.ends_at,
        }
    }
}

impl From<SuggestionDb> for Suggestion {
    fn from(db: SuggestionDb) -> Self {
        Self {
            id: db.id,
            title: db.title,
            scenario: db.scenario,
            prompt: db.prompt,
            explanation: db.explanation,
            enabled: db.enabled,
            starts_at: db.starts_at,
            ends_at: db.ends_at,
            created_at: db.created_at,
            updated_at: db.updated_at,
        }
    }
}

#[instrument(level = "debug", skip(pool, suggestion))]
pub async fn insert(
    pool: &deadpool_diesel::postgres::Pool,
    suggestion: &CreateSuggestion,
) -> Result<Suggestion, InfraError> {
    let new_suggestion = NewSuggestionDb::from(suggestion);
    let conn = pool.get().await.map_err(map_infra_error)?;
    let suggestion_db = conn
        .interact(|conn| {
            diesel::insert_into(suggestions::table)
                .values(new_suggestion)
                .returning(SuggestionDb::as_returning())
                .get_result(conn)
        })
        .await
        .map_err(map_infra_error)?
        .map_err(map_infra_error)?;
    Ok(suggestion_db.into())
}

#[instrument(level = "debug", skip(pool))]
pub async fn list_all(
    pool: &deadpool_diesel::postgres::Pool,
) -> Result<Vec<Suggestion>, InfraError> {
    let conn = pool.get().await.map_err(map_infra_error)?;
    let suggestions_db = conn
        .interact(|conn| {
            suggestions::table
                .select(SuggestionDb::as_select())
                .order_by(suggestions::created_at.desc())
                .load::<SuggestionDb>(conn)
        })
        .await
        .map_err(map_infra_error)?
        .map_err(map_infra_error)?;
    Ok(suggestions_db.into_iter().map(Suggestion::from).collect())
}

#[instrument(level = "debug", skip(pool))]
pub async fn get_by_id(
    pool: &deadpool_diesel::postgres::Pool,
    id: Uuid,
) -> Result<Option<Suggestion>, InfraError> {
    let conn = pool.get().await.map_err(map_infra_error)?;
    let suggestion_db = conn
        .interact(move |conn| {
            suggestions::table
                .find(id)
                .select(SuggestionDb::as_select())
                .get_result::<SuggestionDb>(conn)
                .optional()
        })
        .await
        .map_err(map_infra_error)?
        .map_err(map_infra_error)?;
    Ok(suggestion_db.map(Suggestion::from))
}

#[instrument(level = "debug", skip(pool, suggestion))]
pub async fn update(
    pool: &deadpool_diesel::postgres::Pool,
    suggestion: &UpdateSuggestion,
) -> Result<Suggestion, InfraError> {
    let title = suggestion.title.clone();
    let scenario = suggestion.scenario.clone();
    let prompt = suggestion.prompt.clone();
    let explanation = suggestion.explanation.clone();
    let enabled = suggestion.enabled;
    let starts_at = suggestion.starts_at;
    let ends_at = suggestion.ends_at;
    let id = suggestion.id;
    let conn = pool.get().await.map_err(map_infra_error)?;
    let suggestion_db = conn
        .interact(move |conn| {
            diesel::update(suggestions::table.find(id))
                .set((
                    suggestions::title.eq(title),
                    suggestions::scenario.eq(scenario),
                    suggestions::prompt.eq(prompt),
                    suggestions::explanation.eq(explanation),
                    suggestions::enabled.eq(enabled),
                    suggestions::starts_at.eq(starts_at),
                    suggestions::ends_at.eq(ends_at),
                    suggestions::updated_at.eq(diesel::dsl::now),
                ))
                .returning(SuggestionDb::as_returning())
                .get_result(conn)
        })
        .await
        .map_err(map_infra_error)?
        .map_err(map_infra_error)?;
    Ok(suggestion_db.into())
}

#[instrument(level = "debug", skip(pool))]
pub async fn delete(pool: &deadpool_diesel::postgres::Pool, id: Uuid) -> Result<bool, InfraError> {
    let conn = pool.get().await.map_err(map_infra_error)?;
    let deleted = conn
        .interact(move |conn| diesel::delete(suggestions::table.find(id)).execute(conn))
        .await
        .map_err(map_infra_error)?
        .map_err(map_infra_error)?;
    Ok(deleted > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> SuggestionDb {
        SuggestionDb {
            id: Uuid::new_v4(),
            title: "Title".into(),
            scenario: "simple".into(),
            prompt: "Prompt".into(),
            explanation: "Explanation".into(),
            enabled: true,
            starts_at: None,
            ends_at: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    #[test]
    fn from_converts_db_row() {
        let suggestion = Suggestion::from(db());
        assert_eq!(suggestion.title, "Title");
        assert_eq!(suggestion.scenario, "simple");
        assert!(suggestion.enabled);
    }
}
