use actix_web::{web, HttpResponse};
use domain::models::bookmark::Bookmark;
use crate::AppState;
use crate::error::ApiError;
use crate::middleware::auth::AuthUser;
use crate::routes::import_common::{run_bulk_import, ImportSpec, ImportStrategy};
use crate::routes::common::{list_or_search, delete_item, reorder_items, now_unix_secs};
use crate::routes::dto::ReorderRequest;

const BOOKMARK_IMPORT_SPEC: ImportSpec = ImportSpec {
    string_defaults: &["title", "description"],
    bool_fields: &[],
    string_list_fields: &[],
    has_due_date: false,
    has_binary_fields: true,
};

#[cfg_attr(feature = "swagger", derive(utoipa::ToSchema))]
#[derive(serde::Deserialize)]
pub struct CreateBookmarkRequest {
    pub url: String,
    pub title: Option<String>,
    pub description: Option<String>,
}

pub async fn create_bookmark(
    user: AuthUser,
    data: web::Data<AppState>,
    body: web::Json<CreateBookmarkRequest>,
) -> Result<HttpResponse, ApiError> {
    let next_pos = data.bookmark_repo.get_next_position(&user.user_id).await?;
    let mut bookmark = Bookmark {
        meta: Default::default(),
        url: body.url.clone(),
        title: body.title.clone().unwrap_or_default(),
        description: body.description.clone().unwrap_or_default(),
        favicon: None,
        thumbnail: None,
    };
    bookmark.meta.position = next_pos;
    data.bookmark_repo.save(&user.user_id, &bookmark).await?;
    Ok(HttpResponse::Created().json(&bookmark))
}

// ----- Bulk import (full-fidelity round-trip of exported data) -----

#[cfg_attr(feature = "swagger", derive(utoipa::ToSchema))]
#[derive(serde::Deserialize)]
pub struct ImportBookmarksRequest {
    pub items: Vec<serde_json::Value>,
    pub strategy: ImportStrategy,
}

/// Bulk import with full fidelity: every item is deserialized into a
/// complete model (ids, tags, colors, favorites, timestamps and ordering
/// are all restored) and upserted through the repository's save(). The
/// strategy decides what happens to items whose id already exists in the
/// vault: skip keeps the existing item, replace overwrites it in place,
/// and copy re-creates it with a fresh id appended after the last item.
pub async fn import_bookmarks(
    user: AuthUser,
    data: web::Data<AppState>,
    body: web::Json<ImportBookmarksRequest>,
) -> Result<HttpResponse, ApiError> {
    let ImportBookmarksRequest { items, strategy } = body.into_inner();
    run_bulk_import(
        &*data.bookmark_repo,
        &user.user_id,
        items,
        strategy,
        &BOOKMARK_IMPORT_SPEC,
        |it| &it.meta,
        |it| &mut it.meta,
    )
    .await
}

#[cfg_attr(feature = "swagger", derive(utoipa::ToSchema))]
#[derive(serde::Deserialize)]
pub struct BookmarkQuery {
    pub search: Option<String>,
    pub limit: Option<u32>,
    pub cursor: Option<String>,
}

pub async fn list_bookmarks(
    user: AuthUser,
    data: web::Data<AppState>,
    query: web::Query<BookmarkQuery>,
) -> Result<HttpResponse, ApiError> {
    list_or_search(&*data.bookmark_repo, &user.user_id, query.search.as_deref(), query.limit, query.cursor.clone()).await
}

pub async fn delete_bookmark(
    user: AuthUser,
    data: web::Data<AppState>,
    path: web::Path<String>,
) -> Result<HttpResponse, ApiError> {
    delete_item(&*data.bookmark_repo, &user.user_id, &path.into_inner()).await
}

#[cfg_attr(feature = "swagger", derive(utoipa::ToSchema))]
#[derive(serde::Deserialize)]
pub struct UpdateBookmarkRequest {
    pub url: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
}

pub async fn update_bookmark(
    user: AuthUser,
    data: web::Data<AppState>,
    path: web::Path<String>,
    body: web::Json<UpdateBookmarkRequest>,
) -> Result<HttpResponse, ApiError> {
    let id = path.into_inner();
    let existing = data.bookmark_repo.find_by_id(&user.user_id, &id).await?
        .ok_or_else(|| ApiError::NotFound("Bookmark not found".to_string()))?;

    let updated = Bookmark {
        meta: domain::models::common::ItemMetadata {
            updated_at: now_unix_secs(),
            ..existing.meta
        },
        url: body.url.clone().unwrap_or(existing.url),
        title: body.title.clone().unwrap_or(existing.title),
        description: body.description.clone().unwrap_or(existing.description),
        favicon: existing.favicon,
        thumbnail: existing.thumbnail,
    };

    data.bookmark_repo.save(&user.user_id, &updated).await?;
    Ok(HttpResponse::Ok().json(&updated))
}

// ReorderRequest / PositionEntry are shared across all vaults — see
// `crate::routes::dto`.

pub async fn reorder_bookmarks(
    user: AuthUser,
    data: web::Data<AppState>,
    body: web::Json<ReorderRequest>,
) -> Result<HttpResponse, ApiError> {
    reorder_items(&*data.bookmark_repo, &user.user_id, &body).await
}

pub fn configure_bookmarks(cfg: &mut web::ServiceConfig) {
    cfg.service(
        web::resource("/bookmarks")
            .route(web::post().to(create_bookmark))
            .route(web::get().to(list_bookmarks)),
    )
    .service(web::resource("/bookmarks/reorder").route(web::put().to(reorder_bookmarks)))
    .service(web::resource("/bookmarks/import").route(web::post().to(import_bookmarks)))
    .service(
        web::resource("/bookmarks/{id}")
            .route(web::put().to(update_bookmark))
            .route(web::delete().to(delete_bookmark)),
    );
}
