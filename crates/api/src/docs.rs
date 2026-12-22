// This entire module exists only when the "swagger" feature is enabled.
#[cfg(feature = "swagger")]
use utoipa::openapi::{
    self,
    path::{OperationBuilder, ParameterBuilder, ParameterIn, PathItemBuilder, PathItemType, PathsBuilder},
    request_body::RequestBodyBuilder,
    response::{ResponseBuilder, ResponsesBuilder},
    schema::{ArrayBuilder, ObjectBuilder, SchemaType},
    ContentBuilder, InfoBuilder, OpenApiBuilder, RefOr,
};
#[cfg(feature = "swagger")]
use utoipa::OpenApi;

#[cfg(feature = "swagger")]
#[derive(utoipa::OpenApi)]
#[openapi(
    components(
        schemas(
            // Auth
            crate::routes::auth::RegisterRequest,
            crate::routes::auth::AuthResponse,
            crate::routes::auth::LoginRequest,
            crate::routes::auth::RefreshRequest,

            // Reorder & Position (we only need one instance since they are identical across routes)
            crate::routes::dto::ReorderRequest,
            crate::routes::dto::PositionEntry,

            // Notes
            crate::routes::notes::CreateNoteRequest,
            crate::routes::notes::UpdateNoteRequest,

            // Clipboard
            crate::routes::clipboard::CreateClipboardRequest,

            // Todos
            crate::routes::todos::CreateTodoRequest,
            crate::routes::todos::UpdateTodoRequest,

            // Bookmarks
            crate::routes::bookmarks::CreateBookmarkRequest,
            crate::routes::bookmarks::UpdateBookmarkRequest,

            // Contacts
            crate::routes::contacts::CreateContactRequest,
            crate::routes::contacts::UpdateContactRequest,

            // Credentials
            crate::routes::credentials::UnlockRequest,
            crate::routes::credentials::UnlockResponse,
            crate::routes::credentials::CreateCredentialRequest,
            crate::routes::credentials::UpdateCredentialRequest,

            // Domain Models
            domain::models::note::Note,
            domain::models::clipboard::ClipboardItem,
            domain::models::todo::Todo,
            domain::models::bookmark::Bookmark,
            domain::models::contact::Contact,
            domain::models::credential::Credential,
            domain::models::credential::EncryptedData,
            domain::models::common::TrashStatus,
            domain::models::common::ColorLabel,
            domain::models::common::Tag,
            domain::models::common::ItemMetadata,
        )
    )
)]
/// A dummy struct used specifically to auto-generate the schemas map.
struct ApiSchemas;

#[cfg(feature = "swagger")]
struct VaultDocSpec {
    slug: &'static str,
    tag: &'static str,
    schema: &'static str,
    create_req: &'static str,
    create_summary: &'static str,
    list_summary: &'static str,
    reorder_summary: &'static str,
    delete_summary: &'static str,
    update: Option<(&'static str, &'static str, &'static str)>, // (req_schema, summary, 404_desc)
    get_by_id: Option<(&'static str, &'static str)>,           // (summary, 404_desc)
    has_search: bool,
    requires_unlock: bool,
}

#[cfg(feature = "swagger")]
const VAULT_SPECS: &[VaultDocSpec] = &[
    VaultDocSpec {
        slug: "notes",
        tag: "Notes",
        schema: "Note",
        create_req: "CreateNoteRequest",
        create_summary: "Create a new note",
        list_summary: "List all notes",
        reorder_summary: "Reorder notes",
        delete_summary: "Delete a note",
        update: Some(("UpdateNoteRequest", "Update a note", "Note not found")),
        get_by_id: None,
        has_search: false,
        requires_unlock: false,
    },
    VaultDocSpec {
        slug: "clipboard",
        tag: "Clipboard",
        schema: "ClipboardItem",
        create_req: "CreateClipboardRequest",
        create_summary: "Create a clipboard item",
        list_summary: "List clipboard items (optional search)",
        reorder_summary: "Reorder clipboard items",
        delete_summary: "Delete a clipboard item",
        update: None,
        get_by_id: None,
        has_search: true,
        requires_unlock: false,
    },
    VaultDocSpec {
        slug: "todos",
        tag: "Todos",
        schema: "Todo",
        create_req: "CreateTodoRequest",
        create_summary: "Create a todo",
        list_summary: "List todos (optional search)",
        reorder_summary: "Reorder todos",
        delete_summary: "Delete a todo",
        update: Some(("UpdateTodoRequest", "Update a todo", "Todo not found")),
        get_by_id: None,
        has_search: true,
        requires_unlock: false,
    },
    VaultDocSpec {
        slug: "bookmarks",
        tag: "Bookmarks",
        schema: "Bookmark",
        create_req: "CreateBookmarkRequest",
        create_summary: "Create a bookmark",
        list_summary: "List bookmarks (optional search)",
        reorder_summary: "Reorder bookmarks",
        delete_summary: "Delete a bookmark",
        update: Some(("UpdateBookmarkRequest", "Update a bookmark", "Bookmark not found")),
        get_by_id: None,
        has_search: true,
        requires_unlock: false,
    },
    VaultDocSpec {
        slug: "contacts",
        tag: "Contacts",
        schema: "Contact",
        create_req: "CreateContactRequest",
        create_summary: "Create a contact",
        list_summary: "List contacts (optional search)",
        reorder_summary: "Reorder contacts",
        delete_summary: "Delete a contact",
        update: Some(("UpdateContactRequest", "Update a contact", "Contact not found")),
        get_by_id: None,
        has_search: true,
        requires_unlock: false,
    },
    VaultDocSpec {
        slug: "credentials",
        tag: "Credentials",
        schema: "Credential",
        create_req: "CreateCredentialRequest",
        create_summary: "Create a new credential (vault must be unlocked)",
        list_summary: "List all credentials (no decrypted secrets)",
        reorder_summary: "Reorder credentials",
        delete_summary: "Delete a credential",
        update: Some(("UpdateCredentialRequest", "Update a credential", "Credential not found")),
        get_by_id: Some((
            "Get a single credential with decrypted fields (requires unlock)",
            "Credential not found",
        )),
        has_search: false,
        requires_unlock: true,
    },
];

#[cfg(feature = "swagger")]
fn schema_ref(name: &str) -> RefOr<openapi::schema::Schema> {
    openapi::Ref::from_schema_name(name).into()
}

#[cfg(feature = "swagger")]
fn json_body(name: &str) -> openapi::request_body::RequestBody {
    RequestBodyBuilder::new()
        .content(
            "application/json",
            ContentBuilder::new().schema(openapi::Ref::from_schema_name(name)).build(),
        )
        .build()
}

#[cfg(feature = "swagger")]
fn json_response(schema: RefOr<openapi::schema::Schema>) -> openapi::response::Response {
    ResponseBuilder::new()
        .description("Successful response")
        .content("application/json", ContentBuilder::new().schema(schema).build())
        .build()
}

#[cfg(feature = "swagger")]
fn json_array_response(schema: RefOr<openapi::schema::Schema>) -> openapi::response::Response {
    ResponseBuilder::new()
        .description("Successful response")
        .content(
            "application/json",
            ContentBuilder::new()
                .schema(ArrayBuilder::new().items(schema).build())
                .build(),
        )
        .build()
}

#[cfg(feature = "swagger")]
fn empty_object_schema() -> RefOr<openapi::schema::Schema> {
    ObjectBuilder::new().build().into()
}

#[cfg(feature = "swagger")]
fn desc_response(description: &str) -> openapi::response::Response {
    ResponseBuilder::new().description(description).build()
}

#[cfg(feature = "swagger")]
fn no_content_response() -> openapi::response::Response {
    desc_response("Resource deleted successfully")
}

#[cfg(feature = "swagger")]
fn error_response() -> openapi::response::Response {
    ResponseBuilder::new()
        .description("An unexpected error occurred")
        .content(
            "application/json",
            ContentBuilder::new().schema(ObjectBuilder::new().build()).build(),
        )
        .build()
}

#[cfg(feature = "swagger")]
fn string_schema() -> openapi::schema::Schema {
    ObjectBuilder::new().schema_type(SchemaType::String).build().into()
}

#[cfg(feature = "swagger")]
fn path_param_id() -> openapi::path::Parameter {
    ParameterBuilder::new()
        .name("id")
        .parameter_in(ParameterIn::Path)
        .required(openapi::Required::True)
        .schema(Some(string_schema()))
        .build()
}

#[cfg(feature = "swagger")]
fn query_param_search() -> openapi::path::Parameter {
    ParameterBuilder::new()
        .name("search")
        .parameter_in(ParameterIn::Query)
        .required(openapi::Required::False)
        .schema(Some(string_schema()))
        .build()
}

#[cfg(feature = "swagger")]
fn add_health_path(paths: PathsBuilder) -> PathsBuilder {
    paths.path(
        "/health",
        PathItemBuilder::new()
            .operation(
                PathItemType::Get,
                OperationBuilder::new()
                    .summary(Some("Service health check".to_string()))
                    .tag("Health")
                    .responses(
                        ResponsesBuilder::new()
                            .response("200", json_response(empty_object_schema()))
                            .build(),
                    )
                    .build(),
            )
            .build(),
    )
}

#[cfg(feature = "swagger")]
fn add_auth_paths(paths: PathsBuilder) -> PathsBuilder {
    paths
        .path(
            "/api/auth/register",
            PathItemBuilder::new()
                .operation(
                    PathItemType::Post,
                    OperationBuilder::new()
                        .summary(Some("Register a new user".to_string()))
                        .tag("Auth")
                        .request_body(Some(json_body("RegisterRequest")))
                        .responses(
                            ResponsesBuilder::new()
                                .response("201", json_response(schema_ref("AuthResponse")))
                                .response("400", desc_response("Bad Request"))
                                .response("409", desc_response("Username already exists"))
                                .build(),
                        )
                        .build(),
                )
                .build(),
        )
        .path(
            "/api/auth/login",
            PathItemBuilder::new()
                .operation(
                    PathItemType::Post,
                    OperationBuilder::new()
                        .summary(Some("Log in with username and password".to_string()))
                        .tag("Auth")
                        .request_body(Some(json_body("LoginRequest")))
                        .responses(
                            ResponsesBuilder::new()
                                .response("200", json_response(schema_ref("AuthResponse")))
                                .response("401", desc_response("Invalid credentials"))
                                .build(),
                        )
                        .build(),
                )
                .build(),
        )
        .path(
            "/api/auth/refresh",
            PathItemBuilder::new()
                .operation(
                    PathItemType::Post,
                    OperationBuilder::new()
                        .summary(Some("Refresh access token".to_string()))
                        .tag("Auth")
                        .request_body(Some(json_body("RefreshRequest")))
                        .responses(
                            ResponsesBuilder::new()
                                .response("200", json_response(schema_ref("AuthResponse")))
                                .response("401", desc_response("Invalid refresh token"))
                                .build(),
                        )
                        .build(),
                )
                .build(),
        )
        .path(
            "/api/auth/me",
            PathItemBuilder::new()
                .operation(
                    PathItemType::Get,
                    OperationBuilder::new()
                        .summary(Some("Get current user info".to_string()))
                        .tag("Auth")
                        .responses(
                            ResponsesBuilder::new()
                                .response("200", json_response(empty_object_schema()))
                                .response("401", desc_response("Not authenticated"))
                                .build(),
                        )
                        .build(),
                )
                .build(),
        )
}

#[cfg(feature = "swagger")]
fn add_credential_session_paths(paths: PathsBuilder) -> PathsBuilder {
    paths
        .path(
            "/api/credentials/status",
            PathItemBuilder::new()
                .operation(
                    PathItemType::Get,
                    OperationBuilder::new()
                        .summary(Some("Check vault configuration status".to_string()))
                        .tag("Credentials")
                        .responses(
                            ResponsesBuilder::new()
                                .response("200", json_response(empty_object_schema()))
                                .response("500", error_response())
                                .build(),
                        )
                        .build(),
                )
                .build(),
        )
        .path(
            "/api/credentials/unlock",
            PathItemBuilder::new()
                .operation(
                    PathItemType::Post,
                    OperationBuilder::new()
                        .summary(Some("Unlock vault or set master password".to_string()))
                        .tag("Credentials")
                        .request_body(Some(json_body("UnlockRequest")))
                        .responses(
                            ResponsesBuilder::new()
                                .response("200", json_response(schema_ref("UnlockResponse")))
                                .response("401", desc_response("Invalid master password"))
                                .response("500", error_response())
                                .build(),
                        )
                        .build(),
                )
                .build(),
        )
        .path(
            "/api/credentials/lock",
            PathItemBuilder::new()
                .operation(
                    PathItemType::Post,
                    OperationBuilder::new()
                        .summary(Some("Lock the vault".to_string()))
                        .tag("Credentials")
                        .responses(
                            ResponsesBuilder::new()
                                .response("200", json_response(empty_object_schema()))
                                .response("500", error_response())
                                .build(),
                        )
                        .build(),
                )
                .build(),
        )
}

#[cfg(feature = "swagger")]
fn add_vault_paths(mut paths: PathsBuilder, spec: &VaultDocSpec) -> PathsBuilder {
    let base = format!("/api/{}", spec.slug);

    // POST / GET collection
    let mut create_res = ResponsesBuilder::new()
        .response("201", json_response(schema_ref(spec.schema)));
    if spec.requires_unlock {
        create_res = create_res.response("401", desc_response("Vault locked"));
    }
    create_res = create_res.response("500", error_response());

    let mut list_op = OperationBuilder::new()
        .summary(Some(spec.list_summary.to_string()))
        .tag(spec.tag);
    if spec.has_search {
        list_op = list_op.parameter(query_param_search());
    }
    list_op = list_op.responses(
        ResponsesBuilder::new()
            .response("200", json_array_response(schema_ref(spec.schema)))
            .response("500", error_response())
            .build(),
    );

    paths = paths.path(
        &base,
        PathItemBuilder::new()
            .operation(
                PathItemType::Post,
                OperationBuilder::new()
                    .summary(Some(spec.create_summary.to_string()))
                    .tag(spec.tag)
                    .request_body(Some(json_body(spec.create_req)))
                    .responses(create_res.build())
                    .build(),
            )
            .operation(PathItemType::Get, list_op.build())
            .build(),
    );

    // PUT /reorder
    let mut reorder_res = ResponsesBuilder::new()
        .response("200", json_response(empty_object_schema()));
    if spec.requires_unlock {
        reorder_res = reorder_res.response("401", desc_response("Vault locked"));
    }
    reorder_res = reorder_res.response("500", error_response());

    paths = paths.path(
        format!("{base}/reorder"),
        PathItemBuilder::new()
            .operation(
                PathItemType::Put,
                OperationBuilder::new()
                    .summary(Some(spec.reorder_summary.to_string()))
                    .tag(spec.tag)
                    .request_body(Some(json_body("ReorderRequest")))
                    .responses(reorder_res.build())
                    .build(),
            )
            .build(),
    );

    // GET / PUT / DELETE /{id}
    let mut item_path = PathItemBuilder::new();
    if let Some((summary, not_found)) = spec.get_by_id {
        let mut get_res = ResponsesBuilder::new()
            .response("200", json_response(empty_object_schema()));
        if spec.requires_unlock {
            get_res = get_res.response("401", desc_response("Vault locked"));
        }
        get_res = get_res
            .response("404", desc_response(not_found))
            .response("500", error_response());
        item_path = item_path.operation(
            PathItemType::Get,
            OperationBuilder::new()
                .summary(Some(summary.to_string()))
                .tag(spec.tag)
                .parameter(path_param_id())
                .responses(get_res.build())
                .build(),
        );
    }
    if let Some((req_schema, summary, not_found)) = spec.update {
        let mut update_res = ResponsesBuilder::new()
            .response("200", json_response(schema_ref(spec.schema)));
        if spec.requires_unlock {
            update_res = update_res.response("401", desc_response("Vault locked"));
        }
        update_res = update_res
            .response("404", desc_response(not_found))
            .response("500", error_response());
        item_path = item_path.operation(
            PathItemType::Put,
            OperationBuilder::new()
                .summary(Some(summary.to_string()))
                .tag(spec.tag)
                .parameter(path_param_id())
                .request_body(Some(json_body(req_schema)))
                .responses(update_res.build())
                .build(),
        );
    }
    let mut delete_res = ResponsesBuilder::new().response("204", no_content_response());
    if spec.requires_unlock {
        delete_res = delete_res.response("401", desc_response("Vault locked"));
    }
    delete_res = delete_res.response("500", error_response());
    item_path = item_path.operation(
        PathItemType::Delete,
        OperationBuilder::new()
            .summary(Some(spec.delete_summary.to_string()))
            .tag(spec.tag)
            .parameter(path_param_id())
            .responses(delete_res.build())
            .build(),
    );

    paths.path(format!("{base}/{{id}}"), item_path.build())
}

#[cfg(feature = "swagger")]
/// Build the complete OpenAPI v3 specification for the Personal Keeper API.
fn build_openapi() -> openapi::OpenApi {
    let mut paths = PathsBuilder::new();
    paths = add_health_path(paths);
    paths = add_auth_paths(paths);
    for spec in VAULT_SPECS {
        if spec.slug == "credentials" {
            paths = add_credential_session_paths(paths);
        }
        paths = add_vault_paths(paths, spec);
    }

    let mut api = OpenApiBuilder::new()
        .info(
            InfoBuilder::new()
                .title("Personal Keeper API")
                .version("1.0.0")
                .description(Some("Self-hosted personal knowledge base and vault".to_string()))
                .build(),
        )
        .paths(paths.build())
        .build();

    let generated_schemas = ApiSchemas::openapi();
    api.components = generated_schemas.components;
    api
}

#[cfg(feature = "swagger")]
/// A dummy struct that implements `utoipa::OpenApi` to satisfy the Swagger UI binding.
/// The actual spec comes from `build_openapi()`.
#[derive(Clone)]
pub struct ApiDoc;

#[cfg(feature = "swagger")]
impl OpenApi for ApiDoc {
    fn openapi() -> openapi::OpenApi {
        build_openapi()
    }
}

#[cfg(feature = "swagger")]
/// Returns the Swagger UI service.
pub fn swagger_ui_service() -> utoipa_swagger_ui::SwaggerUi {
    use utoipa_swagger_ui::SwaggerUi;

    SwaggerUi::new("/docs/{_:.*}")
        .url("/docs/openapi.json", ApiDoc::openapi())
}

#[cfg(all(test, feature = "swagger"))]
mod tests {
    use super::*;

    #[test]
    fn openapi_spec_contains_all_expected_paths_and_schemas() {
        let spec = ApiDoc::openapi();
        assert_eq!(spec.paths.paths.len(), 26);
        let components = spec.components.expect("components");
        assert!(components.schemas.contains_key("ReorderRequest"));
        assert!(components.schemas.contains_key("PositionEntry"));
        assert!(components.schemas.contains_key("Credential"));
        assert!(spec.paths.paths.contains_key("/api/credentials/unlock"));
        assert!(spec.paths.paths.contains_key("/api/clipboard/{id}"));
    }
}
