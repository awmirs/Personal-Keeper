use actix_web::{web, HttpResponse};
use domain::models::clipboard::ClipboardItem;
use crate::AppState;
use crate::error::ApiError;
use crate::middleware::auth::AuthUser;
use crate::routes::import_common::{run_bulk_import, ImportSpec, ImportStrategy};
use crate::routes::common::{list_or_search, delete_item, reorder_items};
use crate::routes::dto::ReorderRequest;

const CLIPBOARD_IMPORT_SPEC: ImportSpec = ImportSpec {
    string_defaults: &[],
    bool_fields: &[("persist_to_disk", true)],
    string_list_fields: &[],
    has_due_date: false,
    has_binary_fields: false,
};

#[cfg_attr(feature = "swagger", derive(utoipa::ToSchema))]
#[derive(serde::Deserialize)]
pub struct CreateClipboardRequest {
    pub content: String,
    #[serde(default = "default_persist")]
    pub persist_to_disk: bool,
}

fn default_persist() -> bool {
    true
}

pub async fn create_clipboard(
    user: AuthUser,
    data: web::Data<AppState>,
    body: web::Json<CreateClipboardRequest>,
) -> Result<HttpResponse, ApiError> {
    let next_pos = data.clipboard_repo.get_next_position(&user.user_id).await?;
    let mut item = ClipboardItem {
        meta: Default::default(),
        content: body.content.clone(),
        persist_to_disk: body.persist_to_disk,
    };
    item.meta.position = next_pos;
    data.clipboard_repo.save(&user.user_id, &item).await?;
    Ok(HttpResponse::Created().json(&item))
}

// ----- Bulk import (full-fidelity round-trip of exported data) -----

#[cfg_attr(feature = "swagger", derive(utoipa::ToSchema))]
#[derive(serde::Deserialize)]
pub struct ImportClipboardRequest {
    pub items: Vec<serde_json::Value>,
    pub strategy: ImportStrategy,
}

/// Bulk import with full fidelity: every item is deserialized into a
/// complete model (ids, tags, colors, favorites, timestamps and ordering
/// are all restored) and upserted through the repository's save(). The
/// strategy decides what happens to items whose id already exists in the
/// vault: skip keeps the existing item, replace overwrites it in place,
/// and copy re-creates it with a fresh id appended after the last item.
pub async fn import_clipboard(
    user: AuthUser,
    data: web::Data<AppState>,
    body: web::Json<ImportClipboardRequest>,
) -> Result<HttpResponse, ApiError> {
    let ImportClipboardRequest { items, strategy } = body.into_inner();
    run_bulk_import(
        &*data.clipboard_repo,
        &user.user_id,
        items,
        strategy,
        &CLIPBOARD_IMPORT_SPEC,
        |it| &it.meta,
        |it| &mut it.meta,
    )
    .await
}

#[cfg_attr(feature = "swagger", derive(utoipa::ToSchema))]
#[derive(serde::Deserialize)]
pub struct ClipboardQuery {
    pub search: Option<String>,
    pub limit: Option<u32>,
    pub cursor: Option<String>,
}

pub async fn list_clipboard(
    user: AuthUser,
    data: web::Data<AppState>,
    query: web::Query<ClipboardQuery>,
) -> Result<HttpResponse, ApiError> {
    list_or_search(&*data.clipboard_repo, &user.user_id, query.search.as_deref(), query.limit, query.cursor.clone()).await
}

pub async fn delete_clipboard(
    user: AuthUser,
    data: web::Data<AppState>,
    path: web::Path<String>,
) -> Result<HttpResponse, ApiError> {
    delete_item(&*data.clipboard_repo, &user.user_id, &path.into_inner()).await
}

// ReorderRequest / PositionEntry are shared across all vaults — see
// `crate::routes::dto`.

pub async fn reorder_clipboard(
    user: AuthUser,
    data: web::Data<AppState>,
    body: web::Json<ReorderRequest>,
) -> Result<HttpResponse, ApiError> {
    reorder_items(&*data.clipboard_repo, &user.user_id, &body).await
}

pub fn configure_clipboard(cfg: &mut web::ServiceConfig) {
    cfg.service(
        web::resource("/clipboard")
            .route(web::post().to(create_clipboard))
            .route(web::get().to(list_clipboard)),
    )
    .service(web::resource("/clipboard/reorder").route(web::put().to(reorder_clipboard)))
    .service(web::resource("/clipboard/import").route(web::post().to(import_clipboard)))
    .service(web::resource("/clipboard/{id}").route(web::delete().to(delete_clipboard)));
}
