use domain::error::CoreError;
use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use rusqlite::params;
use std::sync::Arc;

pub use domain::models::user::{RefreshToken, User};

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub struct UserRepository {
    pool: Arc<Pool<SqliteConnectionManager>>,
}

impl UserRepository {
    pub fn new(pool: Arc<Pool<SqliteConnectionManager>>) -> Self {
        Self { pool }
    }

    pub async fn create_user(
        &self,
        username: &str,
        password_hash: &str,
    ) -> Result<User, CoreError> {
        let pool = Arc::clone(&self.pool);
        let username = username.to_string();
        let password_hash = password_hash.to_string();
        tokio::task::spawn_blocking(move || -> Result<User, CoreError> {
            let conn = pool.get().map_err(|e| CoreError::Storage(e.to_string()))?;
            let id = uuid::Uuid::now_v7().to_string();
            let now = now_secs();
            conn.execute(
                "INSERT INTO users (id, username, password_hash, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, username, password_hash, now, now],
            )
                .map_err(|e| CoreError::Storage(e.to_string()))?;
            Ok(User {
                id,
                username,
                password_hash,
            })
        })
            .await
            .map_err(|e| CoreError::Internal(e.to_string()))?
    }

    pub async fn find_by_username(&self, username: &str) -> Result<Option<User>, CoreError> {
        let pool = Arc::clone(&self.pool);
        let username = username.to_string();
        tokio::task::spawn_blocking(move || -> Result<Option<User>, CoreError> {
            let conn = pool.get().map_err(|e| CoreError::Storage(e.to_string()))?;
            let mut stmt = conn
                .prepare("SELECT id, username, password_hash FROM users WHERE username = ?1")
                .map_err(|e| CoreError::Storage(e.to_string()))?;
            let mut rows = stmt
                .query_map(params![username], |row| {
                    Ok(User {
                        id: row.get(0)?,
                        username: row.get(1)?,
                        password_hash: row.get(2)?,
                    })
                })
                .map_err(|e| CoreError::Storage(e.to_string()))?;
            rows.next().transpose().map_err(|e| CoreError::Storage(e.to_string()))
        })
            .await
            .map_err(|e| CoreError::Internal(e.to_string()))?
    }

    pub async fn find_by_id(&self, id: &str) -> Result<Option<User>, CoreError> {
        let pool = Arc::clone(&self.pool);
        let id = id.to_string();
        tokio::task::spawn_blocking(move || -> Result<Option<User>, CoreError> {
            let conn = pool.get().map_err(|e| CoreError::Storage(e.to_string()))?;
            let mut stmt = conn
                .prepare("SELECT id, username, password_hash FROM users WHERE id = ?1")
                .map_err(|e| CoreError::Storage(e.to_string()))?;
            let mut rows = stmt
                .query_map(params![id], |row| {
                    Ok(User {
                        id: row.get(0)?,
                        username: row.get(1)?,
                        password_hash: row.get(2)?,
                    })
                })
                .map_err(|e| CoreError::Storage(e.to_string()))?;
            rows.next().transpose().map_err(|e| CoreError::Storage(e.to_string()))
        })
            .await
            .map_err(|e| CoreError::Internal(e.to_string()))?
    }

    pub async fn store_refresh_token(
        &self,
        user_id: &str,
        token: &str,
        expires_at: i64,
    ) -> Result<(), CoreError> {
        let pool = Arc::clone(&self.pool);
        let user_id = user_id.to_string();
        let token = token.to_string();
        tokio::task::spawn_blocking(move || -> Result<(), CoreError> {
            let conn = pool.get().map_err(|e| CoreError::Storage(e.to_string()))?;
            let id = uuid::Uuid::now_v7().to_string();
            let now = now_secs();
            conn.execute(
                "INSERT INTO refresh_tokens (id, user_id, token, expires_at, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, user_id, token, expires_at, now],
            )
                .map_err(|e| CoreError::Storage(e.to_string()))?;
            Ok(())
        })
            .await
            .map_err(|e| CoreError::Internal(e.to_string()))?
    }

    pub async fn find_by_refresh_token(&self, token: &str) -> Result<Option<RefreshToken>, CoreError> {
        let pool = Arc::clone(&self.pool);
        let token = token.to_string();
        tokio::task::spawn_blocking(move || -> Result<Option<RefreshToken>, CoreError> {
            let conn = pool.get().map_err(|e| CoreError::Storage(e.to_string()))?;
            let mut stmt = conn
                .prepare("SELECT id, user_id, token, expires_at FROM refresh_tokens WHERE token = ?1")
                .map_err(|e| CoreError::Storage(e.to_string()))?;
            let mut rows = stmt
                .query_map(params![token], |row| {
                    Ok(RefreshToken {
                        id: row.get(0)?,
                        user_id: row.get(1)?,
                        token: row.get(2)?,
                        expires_at: row.get(3)?,
                    })
                })
                .map_err(|e| CoreError::Storage(e.to_string()))?;
            rows.next().transpose().map_err(|e| CoreError::Storage(e.to_string()))
        })
            .await
            .map_err(|e| CoreError::Internal(e.to_string()))?
    }

    pub async fn delete_refresh_token(&self, token: &str) -> Result<(), CoreError> {
        let pool = Arc::clone(&self.pool);
        let token = token.to_string();
        tokio::task::spawn_blocking(move || -> Result<(), CoreError> {
            let conn = pool.get().map_err(|e| CoreError::Storage(e.to_string()))?;
            conn.execute("DELETE FROM refresh_tokens WHERE token = ?1", params![token])
                .map_err(|e| CoreError::Storage(e.to_string()))?;
            Ok(())
        })
            .await
            .map_err(|e| CoreError::Internal(e.to_string()))?
    }
}

#[async_trait::async_trait]
impl domain::traits::user::UserRepository for UserRepository {
    async fn create_user(
        &self,
        username: &str,
        password_hash: &str,
    ) -> Result<User, CoreError> {
        UserRepository::create_user(self, username, password_hash).await
    }

    async fn find_by_username(&self, username: &str) -> Result<Option<User>, CoreError> {
        UserRepository::find_by_username(self, username).await
    }

    async fn find_by_id(&self, id: &str) -> Result<Option<User>, CoreError> {
        UserRepository::find_by_id(self, id).await
    }

    async fn store_refresh_token(
        &self,
        user_id: &str,
        token: &str,
        expires_at: i64,
    ) -> Result<(), CoreError> {
        UserRepository::store_refresh_token(self, user_id, token, expires_at).await
    }

    async fn find_by_refresh_token(
        &self,
        token: &str,
    ) -> Result<Option<RefreshToken>, CoreError> {
        UserRepository::find_by_refresh_token(self, token).await
    }

    async fn delete_refresh_token(&self, token: &str) -> Result<(), CoreError> {
        UserRepository::delete_refresh_token(self, token).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn migrated_pool() -> Arc<Pool<SqliteConnectionManager>> {
        let pool = Pool::builder()
            .max_size(1)
            .build(SqliteConnectionManager::memory())
            .expect("memory pool");
        crate::migrations::run_migrations(&pool).expect("migrations");
        Arc::new(pool)
    }

    #[tokio::test]
    async fn user_and_refresh_token_lifecycle() {
        let repo = UserRepository::new(migrated_pool());
        let user = repo.create_user("alice", "hash-1").await.expect("create");
        assert!(repo.create_user("alice", "hash-2").await.is_err());

        let by_name = repo.find_by_username("alice").await.expect("find by name").unwrap();
        assert_eq!(by_name.id, user.id);
        assert!(repo.find_by_username("missing").await.expect("missing").is_none());

        let by_id = repo.find_by_id(&user.id).await.expect("find by id").unwrap();
        assert_eq!(by_id.username, "alice");

        repo.store_refresh_token(&user.id, "tok-1", 9999999999).await.expect("store 1");
        repo.store_refresh_token(&user.id, "tok-2", 9999999999).await.expect("store 2");
        assert!(repo.store_refresh_token(&user.id, "tok-1", 9999999999).await.is_err());

        let found = repo.find_by_refresh_token("tok-1").await.expect("find tok-1").unwrap();
        assert_eq!(found.user_id, user.id);
        repo.delete_refresh_token("tok-1").await.expect("delete tok-1");
        assert!(repo.find_by_refresh_token("tok-1").await.expect("gone").is_none());
        assert!(repo.find_by_refresh_token("tok-2").await.expect("tok-2 stays").is_some());
    }
}
