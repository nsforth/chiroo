use axum::extract::State;
use axum::response::ErrorResponse;
use axum::Json;
use serde::Serialize;

use crate::domain::models::banner::Banner;
use crate::handlers::admin::banners::BannerResponse;
use crate::AppState;

#[derive(Serialize)]
pub struct BannersResponse {
    pub banners: Vec<BannerResponse>,
}

impl From<Vec<Banner>> for BannersResponse {
    fn from(banners: Vec<Banner>) -> Self {
        let banners = banners.iter().map(BannerResponse::from).collect();
        Self { banners }
    }
}

pub async fn list_banners(
    State(state): State<AppState>,
) -> Result<Json<BannersResponse>, ErrorResponse> {
    let banners = state.banner_service.list_all().await?;
    Ok(Json(banners.into()))
}
