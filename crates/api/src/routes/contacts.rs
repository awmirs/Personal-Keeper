use actix_web::{web, HttpResponse};
use domain::models::contact::Contact;
use crate::AppState;
use crate::error::ApiError;
use crate::middleware::auth::AuthUser;
use crate::routes::import_common::{run_bulk_import, ImportSpec, ImportStrategy};
use crate::routes::common::{list_or_search, delete_item, reorder_items, now_unix_secs};
use crate::routes::dto::ReorderRequest;

const CONTACT_IMPORT_SPEC: ImportSpec = ImportSpec {
    string_defaults: &["notes"],
    bool_fields: &[],
    string_list_fields: &["phones", "emails", "addresses"],
    has_due_date: false,
    has_binary_fields: false,
};

#[cfg_attr(feature = "swagger", derive(utoipa::ToSchema))]
#[derive(serde::Deserialize)]
pub struct CreateContactRequest {
    pub name: String,
    pub phones: Option<Vec<String>>,
    pub emails: Option<Vec<String>>,
    pub addresses: Option<Vec<String>>,
    pub notes: Option<String>,
}

pub async fn create_contact(
    user: AuthUser,
    data: web::Data<AppState>,
    body: web::Json<CreateContactRequest>,
) -> Result<HttpResponse, ApiError> {
    let next_pos = data.contact_repo.get_next_position(&user.user_id).await?;
    let mut contact = Contact {
        meta: Default::default(),
        name: body.name.clone(),
        phones: body.phones.clone().unwrap_or_default(),
        emails: body.emails.clone().unwrap_or_default(),
        addresses: body.addresses.clone().unwrap_or_default(),
        notes: body.notes.clone().unwrap_or_default(),
    };
    contact.meta.position = next_pos;
    data.contact_repo.save(&user.user_id, &contact).await?;
    Ok(HttpResponse::Created().json(&contact))
}

// ----- Bulk import (full-fidelity round-trip of exported data) -----

#[cfg_attr(feature = "swagger", derive(utoipa::ToSchema))]
#[derive(serde::Deserialize)]
pub struct ImportContactsRequest {
    pub items: Vec<serde_json::Value>,
    pub strategy: ImportStrategy,
}

/// Bulk import with full fidelity: every item is deserialized into a
/// complete model (ids, tags, colors, favorites, timestamps and ordering
/// are all restored) and upserted through the repository's save(). The
/// strategy decides what happens to items whose id already exists in the
/// vault: skip keeps the existing item, replace overwrites it in place,
/// and copy re-creates it with a fresh id appended after the last item.
pub async fn import_contacts(
    user: AuthUser,
    data: web::Data<AppState>,
    body: web::Json<ImportContactsRequest>,
) -> Result<HttpResponse, ApiError> {
    let ImportContactsRequest { items, strategy } = body.into_inner();
    run_bulk_import(
        &*data.contact_repo,
        &user.user_id,
        items,
        strategy,
        &CONTACT_IMPORT_SPEC,
        |it| &it.meta,
        |it| &mut it.meta,
    )
    .await
}

#[cfg_attr(feature = "swagger", derive(utoipa::ToSchema))]
#[derive(serde::Deserialize)]
pub struct ContactQuery {
    pub search: Option<String>,
    pub limit: Option<u32>,
    pub cursor: Option<String>,
}

pub async fn list_contacts(
    user: AuthUser,
    data: web::Data<AppState>,
    query: web::Query<ContactQuery>,
) -> Result<HttpResponse, ApiError> {
    list_or_search(&*data.contact_repo, &user.user_id, query.search.as_deref(), query.limit, query.cursor.clone()).await
}

pub async fn delete_contact(
    user: AuthUser,
    data: web::Data<AppState>,
    path: web::Path<String>,
) -> Result<HttpResponse, ApiError> {
    delete_item(&*data.contact_repo, &user.user_id, &path.into_inner()).await
}

#[cfg_attr(feature = "swagger", derive(utoipa::ToSchema))]
#[derive(serde::Deserialize)]
pub struct UpdateContactRequest {
    pub name: Option<String>,
    pub phones: Option<Vec<String>>,
    pub emails: Option<Vec<String>>,
    pub addresses: Option<Vec<String>>,
    pub notes: Option<String>,
}

pub async fn update_contact(
    user: AuthUser,
    data: web::Data<AppState>,
    path: web::Path<String>,
    body: web::Json<UpdateContactRequest>,
) -> Result<HttpResponse, ApiError> {
    let id = path.into_inner();
    let existing = data.contact_repo.find_by_id(&user.user_id, &id).await?
        .ok_or_else(|| ApiError::NotFound("Contact not found".to_string()))?;

    let updated = Contact {
        meta: domain::models::common::ItemMetadata {
            updated_at: now_unix_secs(),
            ..existing.meta
        },
        name: body.name.clone().unwrap_or(existing.name),
        phones: body.phones.clone().unwrap_or(existing.phones),
        emails: body.emails.clone().unwrap_or(existing.emails),
        addresses: body.addresses.clone().unwrap_or(existing.addresses),
        notes: body.notes.clone().unwrap_or(existing.notes),
    };

    data.contact_repo.save(&user.user_id, &updated).await?;
    Ok(HttpResponse::Ok().json(&updated))
}

// ReorderRequest / PositionEntry are shared across all vaults — see
// `crate::routes::dto`.

pub async fn reorder_contacts(
    user: AuthUser,
    data: web::Data<AppState>,
    body: web::Json<ReorderRequest>,
) -> Result<HttpResponse, ApiError> {
    reorder_items(&*data.contact_repo, &user.user_id, &body).await
}

pub fn configure_contacts(cfg: &mut web::ServiceConfig) {
    cfg.service(
        web::resource("/contacts")
            .route(web::post().to(create_contact))
            .route(web::get().to(list_contacts)),
    )
    .service(web::resource("/contacts/reorder").route(web::put().to(reorder_contacts)))
    .service(web::resource("/contacts/import").route(web::post().to(import_contacts)))
    .service(
        web::resource("/contacts/{id}")
            .route(web::put().to(update_contact))
            .route(web::delete().to(delete_contact)),
    );
}
