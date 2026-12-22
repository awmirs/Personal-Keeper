use actix_web::{web, HttpResponse, Responder};
use crypto::hash::{hash_password, verify_password};
use crypto::jwt::{create_access_token, create_refresh_token, verify_token};

use crate::AppState;

#[cfg_attr(feature = "swagger", derive(utoipa::ToSchema))]
#[derive(serde::Deserialize)]
pub struct RegisterRequest {
    username: String,
    password: String,
}

#[cfg_attr(feature = "swagger", derive(utoipa::ToSchema))]
#[derive(serde::Serialize)]
pub struct AuthResponse {
    access_token: String,
    refresh_token: String,
}

const REFRESH_TOKEN_TTL_SECS: i64 = 7 * 24 * 3600;

async fn issue_tokens(data: &AppState, user_id: &str) -> Result<AuthResponse, HttpResponse> {
    let access = create_access_token(user_id).map_err(|_| {
        HttpResponse::InternalServerError()
            .json(serde_json::json!({ "error": "Failed to create access token" }))
    })?;
    let refresh = create_refresh_token(user_id).map_err(|_| {
        HttpResponse::InternalServerError()
            .json(serde_json::json!({ "error": "Failed to create refresh token" }))
    })?;
    let expires_at = chrono::Utc::now().timestamp() + REFRESH_TOKEN_TTL_SECS;
    data.user_repo
        .store_refresh_token(user_id, &refresh, expires_at)
        .await
        .map_err(|_| {
            HttpResponse::InternalServerError()
                .json(serde_json::json!({ "error": "Failed to persist refresh token" }))
        })?;
    Ok(AuthResponse {
        access_token: access,
        refresh_token: refresh,
    })
}

pub async fn register(
    data: web::Data<AppState>,
    body: web::Json<RegisterRequest>,
) -> impl Responder {
    if body.username.is_empty() || body.password.len() < 8 {
        return HttpResponse::BadRequest()
            .json(serde_json::json!({ "error": "Username must not be empty and password must be at least 8 characters" }));
    }

    let password_hash = match hash_password(&body.password) {
        Ok(h) => h,
        Err(_) => return HttpResponse::InternalServerError().finish(),
    };

    match data.user_repo.create_user(&body.username, &password_hash).await {
        Ok(user) => match issue_tokens(data.get_ref(), &user.id).await {
            Ok(tokens) => HttpResponse::Created().json(tokens),
            Err(resp) => resp,
        },
        Err(e) => HttpResponse::Conflict()
            .json(serde_json::json!({ "error": e.to_string() })),
    }
}

#[cfg_attr(feature = "swagger", derive(utoipa::ToSchema))]
#[derive(serde::Deserialize)]
pub struct LoginRequest {
    username: String,
    password: String,
}

pub async fn login(
    data: web::Data<AppState>,
    body: web::Json<LoginRequest>,
) -> impl Responder {
    let user = match data.user_repo.find_by_username(&body.username).await {
        Ok(Some(u)) => u,
        _ => return HttpResponse::Unauthorized().json(serde_json::json!({ "error": "Invalid credentials" })),
    };

    match verify_password(&body.password, &user.password_hash) {
        Ok(true) => match issue_tokens(data.get_ref(), &user.id).await {
            Ok(tokens) => HttpResponse::Ok().json(tokens),
            Err(resp) => resp,
        },
        _ => HttpResponse::Unauthorized().json(serde_json::json!({ "error": "Invalid credentials" })),
    }
}

#[cfg_attr(feature = "swagger", derive(utoipa::ToSchema))]
#[derive(serde::Deserialize)]
pub struct RefreshRequest {
    refresh_token: String,
}

pub async fn refresh(
    data: web::Data<AppState>,
    body: web::Json<RefreshRequest>,
) -> impl Responder {
    let claims = match verify_token(&body.refresh_token) {
        Ok(c) if c.token_type == "refresh" => c,
        _ => return HttpResponse::Unauthorized().json(serde_json::json!({ "error": "Invalid refresh token" })),
    };

    // Check DB for token existence (optional but secure)
    let stored = data.user_repo.find_by_refresh_token(&body.refresh_token).await;
    if !matches!(stored, Ok(Some(_))) {
        return HttpResponse::Unauthorized().json(serde_json::json!({ "error": "Token not recognized" }));
    }

    // Rotate: delete old, issue new
    let _ = data.user_repo.delete_refresh_token(&body.refresh_token).await;

    match issue_tokens(data.get_ref(), &claims.sub).await {
        Ok(tokens) => HttpResponse::Ok().json(tokens),
        Err(resp) => resp,
    }
}

pub async fn me(
    user: crate::middleware::auth::AuthUser,
    data: web::Data<AppState>,
) -> impl Responder {
    let username = match data.user_repo.find_by_id(&user.user_id).await {
        Ok(Some(u)) => u.username,
        _ => String::new(),
    };
    HttpResponse::Ok().json(serde_json::json!({
        "user_id": user.user_id,
        "username": username,
    }))
}

pub fn configure_auth(cfg: &mut web::ServiceConfig) {
    cfg.service(
        web::scope("/api/auth")
            .route("/register", web::post().to(register))
            .route("/login", web::post().to(login))
            .route("/refresh", web::post().to(refresh))
            // protected sub-scope
            .service(
                web::scope("")
                    .wrap(crate::middleware::auth::Authenticated)
                    .route("/me", web::get().to(me)),
            ),
    );
}
