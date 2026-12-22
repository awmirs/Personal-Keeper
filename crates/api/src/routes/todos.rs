use actix_web::{web, HttpResponse};
use domain::models::todo::Todo;
use crate::AppState;
use crate::error::ApiError;
use crate::middleware::auth::AuthUser;
use crate::routes::import_common::{run_bulk_import, ImportSpec, ImportStrategy};
use crate::routes::common::{list_or_search, delete_item, reorder_items, now_unix_secs};
use crate::routes::dto::ReorderRequest;

const TODO_IMPORT_SPEC: ImportSpec = ImportSpec {
    string_defaults: &["description"],
    bool_fields: &[("completed", false)],
    string_list_fields: &[],
    has_due_date: true,
    has_binary_fields: false,
};

#[cfg_attr(feature = "swagger", derive(utoipa::ToSchema))]
#[derive(serde::Deserialize)]
pub struct CreateTodoRequest {
    pub title: String,
    pub description: Option<String>,
    pub due_date: Option<i64>,
}

pub async fn create_todo(
    user: AuthUser,
    data: web::Data<AppState>,
    body: web::Json<CreateTodoRequest>,
) -> Result<HttpResponse, ApiError> {
    let next_pos = data.todo_repo.get_next_position(&user.user_id).await?;
    let mut todo = Todo {
        meta: Default::default(),
        title: body.title.clone(),
        description: body.description.clone().unwrap_or_default(),
        completed: false,
        due_date: body.due_date,
    };
    todo.meta.position = next_pos;
    data.todo_repo.save(&user.user_id, &todo).await?;
    Ok(HttpResponse::Created().json(&todo))
}

// ----- Bulk import (full-fidelity round-trip of exported data) -----

#[cfg_attr(feature = "swagger", derive(utoipa::ToSchema))]
#[derive(serde::Deserialize)]
pub struct ImportTodosRequest {
    pub items: Vec<serde_json::Value>,
    pub strategy: ImportStrategy,
}

/// Bulk import with full fidelity: every item is deserialized into a
/// complete model (ids, tags, colors, favorites, timestamps and ordering
/// are all restored) and upserted through the repository's save(). The
/// strategy decides what happens to items whose id already exists in the
/// vault: skip keeps the existing item, replace overwrites it in place,
/// and copy re-creates it with a fresh id appended after the last item.
pub async fn import_todos(
    user: AuthUser,
    data: web::Data<AppState>,
    body: web::Json<ImportTodosRequest>,
) -> Result<HttpResponse, ApiError> {
    let ImportTodosRequest { items, strategy } = body.into_inner();
    run_bulk_import(
        &*data.todo_repo,
        &user.user_id,
        items,
        strategy,
        &TODO_IMPORT_SPEC,
        |it| &it.meta,
        |it| &mut it.meta,
    )
    .await
}

#[cfg_attr(feature = "swagger", derive(utoipa::ToSchema))]
#[derive(serde::Deserialize)]
pub struct TodoQuery {
    pub search: Option<String>,
    pub limit: Option<u32>,
    pub cursor: Option<String>,
}

pub async fn list_todos(
    user: AuthUser,
    data: web::Data<AppState>,
    query: web::Query<TodoQuery>,
) -> Result<HttpResponse, ApiError> {
    list_or_search(&*data.todo_repo, &user.user_id, query.search.as_deref(), query.limit, query.cursor.clone()).await
}

#[cfg_attr(feature = "swagger", derive(utoipa::ToSchema))]
#[derive(serde::Deserialize)]
pub struct UpdateTodoRequest {
    pub title: Option<String>,
    pub description: Option<String>,
    pub completed: Option<bool>,
    pub due_date: Option<i64>,
}

pub async fn update_todo(
    user: AuthUser,
    data: web::Data<AppState>,
    path: web::Path<String>,
    body: web::Json<UpdateTodoRequest>,
) -> Result<HttpResponse, ApiError> {
    let id = path.into_inner();
    let existing = data.todo_repo.find_by_id(&user.user_id, &id).await?
        .ok_or_else(|| ApiError::NotFound("Todo not found".to_string()))?;

    let updated = Todo {
        meta: domain::models::common::ItemMetadata {
            updated_at: now_unix_secs(),
            ..existing.meta
        },
        title: body.title.clone().unwrap_or(existing.title),
        description: body.description.clone().unwrap_or(existing.description),
        completed: body.completed.unwrap_or(existing.completed),
        due_date: body.due_date.or(existing.due_date),
    };

    data.todo_repo.save(&user.user_id, &updated).await?;
    Ok(HttpResponse::Ok().json(&updated))
}

pub async fn delete_todo(
    user: AuthUser,
    data: web::Data<AppState>,
    path: web::Path<String>,
) -> Result<HttpResponse, ApiError> {
    delete_item(&*data.todo_repo, &user.user_id, &path.into_inner()).await
}

// ReorderRequest / PositionEntry are shared across all vaults — see
// `crate::routes::dto`.

pub async fn reorder_todos(
    user: AuthUser,
    data: web::Data<AppState>,
    body: web::Json<ReorderRequest>,
) -> Result<HttpResponse, ApiError> {
    reorder_items(&*data.todo_repo, &user.user_id, &body).await
}

pub fn configure_todos(cfg: &mut web::ServiceConfig) {
    cfg.service(
        web::resource("/todos")
            .route(web::post().to(create_todo))
            .route(web::get().to(list_todos)),
    )
    .service(web::resource("/todos/reorder").route(web::put().to(reorder_todos)))
    .service(web::resource("/todos/import").route(web::post().to(import_todos)))
    .service(
        web::resource("/todos/{id}")
            .route(web::put().to(update_todo))
            .route(web::delete().to(delete_todo)),
    );
}
