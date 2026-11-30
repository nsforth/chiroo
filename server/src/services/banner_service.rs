use deadpool_diesel::postgres::Pool;
use tracing::{debug, info, instrument, warn};
use uuid::Uuid;

use crate::domain::models::banner::{Banner, CreateBanner, UpdateBanner};
use crate::errors::AppError;
use crate::infra::errors::InfraError;
use crate::infra::repositories::banner_repository;

#[derive(Clone)]
pub struct BannerService {
    pool: Pool,
}

impl BannerService {
    pub fn new(pool: Pool) -> Self {
        Self { pool }
    }

    #[instrument(skip(self))]
    pub async fn list_all(&self) -> Result<Vec<Banner>, AppError> {
        let result = banner_repository::list_all(&self.pool).await;
        match &result {
            Ok(banners) => debug!(banner_count = banners.len(), status = "success"),
            Err(e) => warn!(error = e.to_string(), status = "failed"),
        }
        Ok(result?)
    }

    #[instrument(skip(self))]
    pub async fn get(&self, id: &Uuid) -> Result<Banner, AppError> {
        let result = banner_repository::get_by_id(&self.pool, *id).await;
        match &result {
            Ok(Some(_)) => info!(status = "success"),
            Ok(None) => warn!(status = "not_found"),
            Err(e) => warn!(error = e.to_string(), status = "failed"),
        }
        result?.ok_or_else(|| AppError::NotFound("banner not found".into()))
    }

    #[instrument(skip(self, input))]
    pub async fn create(&self, input: CreateBanner) -> Result<Banner, AppError> {
        let result = banner_repository::insert(&self.pool, &input).await;
        if let Err(e) = &result {
            warn!(error = e.to_string(), status = "failed");
        }
        let created = result?;
        info!(banner_id = created.id.to_string(), status = "success");
        Ok(created)
    }

    #[instrument(skip(self, banner))]
    pub async fn update(&self, banner: &UpdateBanner) -> Result<Banner, AppError> {
        let result = banner_repository::update(&self.pool, banner).await;
        match &result {
            Ok(updated) => info!(banner_id = updated.id.to_string(), status = "success"),
            Err(InfraError::NotFound(_)) => {
                warn!(banner_id = banner.id.to_string(), status = "not_found")
            },
            Err(e) => warn!(
                banner_id = banner.id.to_string(),
                error = e.to_string(),
                status = "failed"
            ),
        }
        result.map_err(AppError::from)
    }

    #[instrument(skip(self))]
    pub async fn delete(&self, id: &Uuid) -> Result<(), AppError> {
        let result = banner_repository::delete(&self.pool, *id).await;
        match &result {
            Ok(true) => info!(banner_id = id.to_string(), status = "success"),
            Ok(false) => warn!(banner_id = id.to_string(), status = "not_found"),
            Err(e) => warn!(
                banner_id = id.to_string(),
                error = e.to_string(),
                status = "failed"
            ),
        }
        if !result? {
            return Err(AppError::NotFound("banner not found".into()));
        }
        Ok(())
    }
}
