use axum::extract::State;
use axum::http::StatusCode;
use axum::response::ErrorResponse;
use axum::Json;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::models::banner::CreateBanner;
use crate::domain::models::banner::{Banner, BannerIcon, BannerKind, UpdateBanner};
use crate::errors::AppError;
use crate::state::AppState;
use crate::utils::parse_optional_rfc3339;
use crate::utils::JsonExtractor;
use crate::utils::PathExtractor;

#[derive(Serialize)]
pub struct BannerResponse {
    pub id: String,
    pub kind: BannerKind,
    pub title: String,
    pub body: String,
    pub link: Option<String>,
    #[serde(rename = "linkTitle")]
    pub link_title: Option<String>,
    pub icon: Option<BannerIcon>,
    pub sticky: bool,
    pub duration: Option<i64>,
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

impl From<&Banner> for BannerResponse {
    fn from(value: &Banner) -> Self {
        Self {
            id: value.id.to_string(),
            kind: value.kind,
            title: value.title.clone(),
            body: value.body.clone(),
            link: value.link.clone(),
            link_title: value.link_title.clone(),
            icon: value.icon,
            sticky: value.sticky,
            duration: value.duration,
            starts_at: value.starts_at.map(|dt| dt.to_rfc3339()),
            ends_at: value.ends_at.map(|dt| dt.to_rfc3339()),
            active: value.is_active(Utc::now()),
            created_at: value.created_at.to_rfc3339(),
            updated_at: value.updated_at.to_rfc3339(),
        }
    }
}

#[derive(Deserialize)]
pub struct BannerRequest {
    pub kind: BannerKind,
    pub title: String,
    pub body: String,
    #[serde(default)]
    pub link: Option<String>,
    #[serde(default, rename = "linkTitle")]
    pub link_title: Option<String>,
    #[serde(default)]
    pub icon: Option<BannerIcon>,
    #[serde(default)]
    pub sticky: bool,
    #[serde(default)]
    pub duration: Option<i64>,
    #[serde(default, rename = "startsAt")]
    pub starts_at: Option<String>,
    #[serde(default, rename = "endsAt")]
    pub ends_at: Option<String>,
}

impl TryFrom<BannerRequest> for CreateBanner {
    type Error = AppError;

    fn try_from(req: BannerRequest) -> Result<Self, Self::Error> {
        let starts_at = parse_optional_rfc3339("startsAt", req.starts_at.as_deref())?;
        let ends_at = parse_optional_rfc3339("endsAt", req.ends_at.as_deref())?;
        CreateBanner::new(
            req.kind,
            req.title,
            req.body,
            req.link,
            req.link_title,
            req.icon,
            req.sticky,
            req.duration,
            starts_at,
            ends_at,
        )
    }
}

pub async fn list_banners(
    State(state): State<AppState>,
) -> Result<Json<Vec<BannerResponse>>, ErrorResponse> {
    let banners = state.banner_service.list_all().await?;
    Ok(Json(banners.iter().map(BannerResponse::from).collect()))
}

pub async fn get_banner(
    State(state): State<AppState>,
    PathExtractor(id): PathExtractor<Uuid>,
) -> Result<Json<BannerResponse>, ErrorResponse> {
    let banner = state.banner_service.get(&id).await?;
    Ok(Json(BannerResponse::from(&banner)))
}

pub async fn create_banner(
    State(state): State<AppState>,
    JsonExtractor(body): JsonExtractor<BannerRequest>,
) -> Result<(StatusCode, Json<BannerResponse>), ErrorResponse> {
    let banner = state
        .banner_service
        .create(CreateBanner::try_from(body)?)
        .await?;
    Ok((StatusCode::CREATED, Json(BannerResponse::from(&banner))))
}

fn to_update_banner(id: Uuid, req: BannerRequest) -> Result<UpdateBanner, AppError> {
    let payload = CreateBanner::try_from(req)?;
    Ok(UpdateBanner::new(id, &payload))
}

pub async fn update_banner(
    State(state): State<AppState>,
    PathExtractor(id): PathExtractor<Uuid>,
    JsonExtractor(body): JsonExtractor<BannerRequest>,
) -> Result<Json<BannerResponse>, ErrorResponse> {
    let banner = to_update_banner(id, body)?;
    let banner = state.banner_service.update(&banner).await?;
    Ok(Json(BannerResponse::from(&banner)))
}

pub async fn delete_banner(
    State(state): State<AppState>,
    PathExtractor(id): PathExtractor<Uuid>,
) -> Result<StatusCode, ErrorResponse> {
    state.banner_service.delete(&id).await?;
    Ok(StatusCode::NO_CONTENT)
}
