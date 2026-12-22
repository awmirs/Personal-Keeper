use actix_web::{web, HttpResponse};
use domain::models::note::Note;
use crate::AppState;
use crate::error::ApiError;
use crate::middleware::auth::AuthUser;
use crate::routes::import_common::{run_bulk_import, ImportSpec, ImportStrategy};
use crate::routes::dto::ListQuery;
use crate::routes::common::{list_page, delete_item, reorder_items, now_unix_secs};
use crate::routes::dto::ReorderRequest;

const NOTE_IMPORT_SPEC: ImportSpec = ImportSpec {
    string_defaults: &["content"],
    bool_fields: &[("is_pinned", false)],
    string_list_fields: &[],
    has_due_date: false,
    has_binary_fields: false,
};

#[cfg_attr(feature = "swagger", derive(utoipa::ToSchema))]
#[derive(serde::Deserialize)]
pub struct CreateNoteRequest {
    pub title: String,
    pub content: String,
}

pub async fn create_note(
    user: AuthUser,
    data: web::Data<AppState>,
    body: web::Json<CreateNoteRequest>,
) -> Result<HttpResponse, ApiError> {
    let next_pos = data.notes_repo.get_next_position(&user.user_id).await?;
    let mut note = Note {
        meta: Default::default(),
        title: body.title.clone(),
        content: body.content.clone(),
        is_pinned: false,
    };
    note.meta.position = next_pos;
    data.notes_repo.save(&user.user_id, &note).await?;
    Ok(HttpResponse::Created().json(&note))
}

// ----- Bulk import (full-fidelity round-trip of exported data) -----

#[cfg_attr(feature = "swagger", derive(utoipa::ToSchema))]
#[derive(serde::Deserialize)]
pub struct ImportNotesRequest {
    pub items: Vec<serde_json::Value>,
    pub strategy: ImportStrategy,
}

/// Bulk import with full fidelity: every item is deserialized into a
/// complete model (ids, tags, colors, favorites, timestamps and ordering
/// are all restored) and upserted through the repository's save(). The
/// strategy decides what happens to items whose id already exists in the
/// vault: skip keeps the existing item, replace overwrites it in place,
/// and copy re-creates it with a fresh id appended after the last item.
pub async fn import_notes(
    user: AuthUser,
    data: web::Data<AppState>,
    body: web::Json<ImportNotesRequest>,
) -> Result<HttpResponse, ApiError> {
    let ImportNotesRequest { items, strategy } = body.into_inner();
    run_bulk_import(
        &*data.notes_repo,
        &user.user_id,
        items,
        strategy,
        &NOTE_IMPORT_SPEC,
        |it| &it.meta,
        |it| &mut it.meta,
    )
    .await
}

pub async fn list_notes(
    user: AuthUser,
    data: web::Data<AppState>,
    query: web::Query<ListQuery>,
) -> Result<HttpResponse, ApiError> {
    list_page(&*data.notes_repo, &user.user_id, &query).await
}

#[cfg_attr(feature = "swagger", derive(utoipa::ToSchema))]
#[derive(serde::Deserialize)]
pub struct UpdateNoteRequest {
    pub title: Option<String>,
    pub content: Option<String>,
}

pub async fn update_note(
    user: AuthUser,
    data: web::Data<AppState>,
    path: web::Path<String>,
    body: web::Json<UpdateNoteRequest>,
) -> Result<HttpResponse, ApiError> {
    let id = path.into_inner();
    let existing = data.notes_repo.find_by_id(&user.user_id, &id).await?
        .ok_or_else(|| ApiError::NotFound("Note not found".to_string()))?;

    let updated = Note {
        meta: domain::models::common::ItemMetadata {
            updated_at: now_unix_secs(),
            ..existing.meta
        },
        title: body.title.clone().unwrap_or(existing.title),
        content: body.content.clone().unwrap_or(existing.content),
        is_pinned: existing.is_pinned,
    };

    data.notes_repo.save(&user.user_id, &updated).await?;
    Ok(HttpResponse::Ok().json(&updated))
}

pub async fn delete_note(
    user: AuthUser,
    data: web::Data<AppState>,
    path: web::Path<String>,
) -> Result<HttpResponse, ApiError> {
    delete_item(&*data.notes_repo, &user.user_id, &path.into_inner()).await
}

// ReorderRequest / PositionEntry are shared across all vaults — see
// `crate::routes::dto`.

pub async fn reorder_notes(
    user: AuthUser,
    data: web::Data<AppState>,
    body: web::Json<ReorderRequest>,
) -> Result<HttpResponse, ApiError> {
    reorder_items(&*data.notes_repo, &user.user_id, &body).await
}

pub fn configure_notes(cfg: &mut web::ServiceConfig) {
    cfg.service(
        web::resource("/notes")
            .route(web::post().to(create_note))
            .route(web::get().to(list_notes)),
    )
    .service(web::resource("/notes/reorder").route(web::put().to(reorder_notes)))
    .service(web::resource("/notes/import").route(web::post().to(import_notes)))
    .service(
        web::resource("/notes/{id}")
            .route(web::put().to(update_note))
            .route(web::delete().to(delete_note)),
    );
}
