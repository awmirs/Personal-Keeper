use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};
use std::env;
use std::sync::OnceLock;

/// Eagerly initialize and validate `JWT_SECRET` (call once during server boot).
pub fn ensure_jwt_secret() -> &'static str {
    jwt_secret()
}

fn jwt_secret() -> &'static str {
    static SECRET: OnceLock<String> = OnceLock::new();
    SECRET.get_or_init(|| {
        match env::var("JWT_SECRET") {
            Ok(val) if !val.trim().is_empty() => val,
            _ => {
                #[cfg(not(debug_assertions))]
                panic!("FATAL: JWT_SECRET environment variable must be set in production mode!");
                #[cfg(debug_assertions)]
                "dev-secret-not-for-production".to_string()
            }
        }
    })
}
const ACCESS_TOKEN_MINUTES: u64 = 15;
const REFRESH_TOKEN_DAYS: u64 = 7;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Claims {
    pub sub: String,       // user id
    pub exp: usize,         // expiry (unix timestamp)
    pub iat: usize,         // issued at
    pub token_type: String, // "access" or "refresh"
    #[serde(default)]
    pub jti: String,        // unique token id (prevents same-second collisions)
}

fn current_unix_secs() -> usize {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as usize)
        .unwrap_or(0)
}

fn new_jti() -> String {
    use std::fmt::Write;
    let bytes = rand::random::<[u8; 16]>();
    let mut out = String::with_capacity(32);
    for b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn encode_token(
    user_id: &str,
    token_type: &str,
    ttl_secs: u64,
) -> Result<String, jsonwebtoken::errors::Error> {
    let now = current_unix_secs();
    let claims = Claims {
        sub: user_id.to_string(),
        exp: now + ttl_secs as usize,
        iat: now,
        token_type: token_type.to_string(),
        jti: new_jti(),
    };
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(jwt_secret().as_ref())?,
    )
}

pub fn create_access_token(user_id: &str) -> Result<String, jsonwebtoken::errors::Error> {
    encode_token(user_id, "access", ACCESS_TOKEN_MINUTES * 60)
}

pub fn create_refresh_token(user_id: &str) -> Result<String, jsonwebtoken::errors::Error> {
    encode_token(user_id, "refresh", REFRESH_TOKEN_DAYS * 24 * 60 * 60)
}

pub fn verify_token(token: &str) -> Result<Claims, jsonwebtoken::errors::Error> {
    let token_data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(jwt_secret().as_ref())?,
        &Validation::default(),
    )?;
    Ok(token_data.claims)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn access_and_refresh_tokens_roundtrip_with_unique_jti() {
        let access = create_access_token("user-1").expect("access token");
        let a_claims = verify_token(&access).expect("verify access");
        assert_eq!(a_claims.sub, "user-1");
        assert_eq!(a_claims.token_type, "access");
        assert!(a_claims.exp > a_claims.iat);
        assert_eq!(a_claims.jti.len(), 32);

        let r1 = create_refresh_token("user-1").expect("refresh 1");
        let r2 = create_refresh_token("user-1").expect("refresh 2");
        assert_ne!(r1, r2);
        let c1 = verify_token(&r1).expect("verify r1");
        let c2 = verify_token(&r2).expect("verify r2");
        assert_eq!(c1.token_type, "refresh");
        assert_ne!(c1.jti, c2.jti);
    }

    #[test]
    fn verify_token_rejects_expired_and_tampered_tokens() {
        let expired = Claims {
            sub: "user-1".to_string(),
            exp: 1,
            iat: 0,
            token_type: "access".to_string(),
            jti: new_jti(),
        };
        let tok = encode(
            &Header::default(),
            &expired,
            &EncodingKey::from_secret(jwt_secret().as_ref()).expect("encoding key"),
        )
        .expect("encode expired");
        assert!(verify_token(&tok).is_err());

        let mut valid = create_access_token("user-1").expect("access");
        valid.push('x');
        assert!(verify_token(&valid).is_err());
    }

    #[test]
    fn legacy_claims_without_jti_still_decode() {
        let now = current_unix_secs();
        let legacy = serde_json::json!({
            "sub": "legacy-user",
            "exp": now + 60,
            "iat": now,
            "token_type": "access",
        });
        let tok = encode(
            &Header::default(),
            &legacy,
            &EncodingKey::from_secret(jwt_secret().as_ref()).expect("encoding key"),
        )
        .expect("encode legacy");
        let decoded = verify_token(&tok).expect("verify legacy");
        assert_eq!(decoded.sub, "legacy-user");
        assert_eq!(decoded.jti, "");
    }
}
