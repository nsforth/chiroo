use chrono::{DateTime, Utc};
use diesel::deserialize::Queryable;
use diesel::{
    ExpressionMethods, Insertable, OptionalExtension, QueryDsl, RunQueryDsl, Selectable,
    SelectableHelper,
};
use tracing::instrument;
use uuid::Uuid;

use crate::domain::models::banner::{Banner, BannerIcon, BannerKind, CreateBanner, UpdateBanner};
use crate::infra::db::schema::banners;
use crate::infra::errors::{map_infra_error, InfraError};

#[derive(Queryable, Selectable)]
#[diesel(table_name = banners)]
#[diesel(check_for_backend(diesel::pg::Pg))]
struct BannerDb {
    pub id: Uuid,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub link: Option<String>,
    pub link_title: Option<String>,
    pub icon: Option<String>,
    pub sticky: bool,
    pub duration: Option<i32>,
    pub starts_at: Option<DateTime<Utc>>,
    pub ends_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Insertable)]
#[diesel(table_name = banners)]
struct NewBannerDb {
    kind: String,
    title: String,
    body: String,
    link: Option<String>,
    link_title: Option<String>,
    icon: Option<String>,
    sticky: bool,
    duration: Option<i32>,
    starts_at: Option<DateTime<Utc>>,
    ends_at: Option<DateTime<Utc>>,
}

impl From<&CreateBanner> for NewBannerDb {
    fn from(banner: &CreateBanner) -> Self {
        Self {
            kind: banner.kind.as_str().to_string(),
            title: banner.title.clone(),
            body: banner.body.clone(),
            link: banner.link.clone(),
            link_title: banner.link_title.clone(),
            icon: icon_to_str(banner.icon),
            sticky: banner.sticky,
            duration: banner.duration.map(|d| d as i32),
            starts_at: banner.starts_at,
            ends_at: banner.ends_at,
        }
    }
}

fn icon_to_str(icon: Option<BannerIcon>) -> Option<String> {
    icon.map(|icon| icon.as_str().to_string())
}

fn icon_from_str(icon: Option<String>) -> Option<BannerIcon> {
    icon.as_deref().and_then(BannerIcon::from_str)
}

impl TryFrom<BannerDb> for Banner {
    type Error = InfraError;

    fn try_from(db: BannerDb) -> Result<Self, Self::Error> {
        let kind = BannerKind::from_str(&db.kind).ok_or_else(|| {
            InfraError::InternalServerError(format!(
                "corrupt banner kind for banner {}: {}",
                db.id, db.kind
            ))
        })?;
        Ok(Self {
            id: db.id,
            kind,
            title: db.title,
            body: db.body,
            link: db.link,
            link_title: db.link_title,
            icon: icon_from_str(db.icon),
            sticky: db.sticky,
            duration: db.duration.map(i64::from),
            starts_at: db.starts_at,
            ends_at: db.ends_at,
            created_at: db.created_at,
            updated_at: db.updated_at,
        })
    }
}

#[instrument(level = "debug", skip(pool, banner))]
pub async fn insert(
    pool: &deadpool_diesel::postgres::Pool,
    banner: &CreateBanner,
) -> Result<Banner, InfraError> {
    let new_banner = NewBannerDb::from(banner);
    let conn = pool.get().await.map_err(map_infra_error)?;
    let banner_db = conn
        .interact(|conn| {
            diesel::insert_into(banners::table)
                .values(new_banner)
                .returning(BannerDb::as_returning())
                .get_result(conn)
        })
        .await
        .map_err(map_infra_error)?
        .map_err(map_infra_error)?;
    Banner::try_from(banner_db)
}

#[instrument(level = "debug", skip(pool))]
pub async fn list_all(pool: &deadpool_diesel::postgres::Pool) -> Result<Vec<Banner>, InfraError> {
    let conn = pool.get().await.map_err(map_infra_error)?;
    let banners_db = conn
        .interact(|conn| {
            banners::table
                .select(BannerDb::as_select())
                .order_by(banners::created_at.desc())
                .load::<BannerDb>(conn)
        })
        .await
        .map_err(map_infra_error)?
        .map_err(map_infra_error)?;
    banners_db.into_iter().map(Banner::try_from).collect()
}

#[instrument(level = "debug", skip(pool))]
pub async fn get_by_id(
    pool: &deadpool_diesel::postgres::Pool,
    id: Uuid,
) -> Result<Option<Banner>, InfraError> {
    let conn = pool.get().await.map_err(map_infra_error)?;
    let banner_db = conn
        .interact(move |conn| {
            banners::table
                .find(id)
                .select(BannerDb::as_select())
                .get_result::<BannerDb>(conn)
                .optional()
        })
        .await
        .map_err(map_infra_error)?
        .map_err(map_infra_error)?;
    match banner_db {
        Some(db) => Banner::try_from(db).map(Some),
        None => Ok(None),
    }
}

#[instrument(level = "debug", skip(pool, banner))]
pub async fn update(
    pool: &deadpool_diesel::postgres::Pool,
    banner: &UpdateBanner,
) -> Result<Banner, InfraError> {
    let kind = banner.kind.as_str().to_string();
    let title = banner.title.clone();
    let body = banner.body.clone();
    let link = banner.link.clone();
    let link_title = banner.link_title.clone();
    let icon = icon_to_str(banner.icon);
    let sticky = banner.sticky;
    let duration = banner.duration.map(|d| d as i32);
    let starts_at = banner.starts_at;
    let ends_at = banner.ends_at;
    let id = banner.id;
    let conn = pool.get().await.map_err(map_infra_error)?;
    let banner_db = conn
        .interact(move |conn| {
            diesel::update(banners::table.find(id))
                .set((
                    banners::kind.eq(kind),
                    banners::title.eq(title),
                    banners::body.eq(body),
                    banners::link.eq(link),
                    banners::link_title.eq(link_title),
                    banners::icon.eq(icon),
                    banners::sticky.eq(sticky),
                    banners::duration.eq(duration),
                    banners::starts_at.eq(starts_at),
                    banners::ends_at.eq(ends_at),
                    banners::updated_at.eq(diesel::dsl::now),
                ))
                .returning(BannerDb::as_returning())
                .get_result(conn)
        })
        .await
        .map_err(map_infra_error)?
        .map_err(map_infra_error)?;
    Banner::try_from(banner_db)
}

#[instrument(level = "debug", skip(pool))]
pub async fn delete(pool: &deadpool_diesel::postgres::Pool, id: Uuid) -> Result<bool, InfraError> {
    let conn = pool.get().await.map_err(map_infra_error)?;
    let deleted = conn
        .interact(move |conn| diesel::delete(banners::table.find(id)).execute(conn))
        .await
        .map_err(map_infra_error)?
        .map_err(map_infra_error)?;
    Ok(deleted > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db(kind: &str) -> BannerDb {
        BannerDb {
            id: Uuid::new_v4(),
            kind: kind.into(),
            title: "Title".into(),
            body: "Body".into(),
            link: None,
            link_title: None,
            icon: None,
            sticky: false,
            duration: None,
            starts_at: None,
            ends_at: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    #[test]
    fn try_from_converts_valid_kind() {
        let banner = Banner::try_from(db("toast")).expect("valid kind must convert");
        assert_eq!(banner.kind, BannerKind::Toast);
    }

    #[test]
    fn try_from_rejects_corrupt_kind() {
        let err = Banner::try_from(db("bogus")).expect_err("corrupt kind must fail");
        assert!(matches!(
            err,
            InfraError::InternalServerError(message) if message.contains("corrupt banner kind")
        ));
    }
}
