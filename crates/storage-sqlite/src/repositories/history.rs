// crates/storage-sqlite/src/repositories/history.rs
// Repository for `item_versions`: the automatic item history recorded by
// the triggers created in migration V10.
//
// This implementation follows the database access pattern used by the rest
// of this crate (synchronous pool + tokio::task::spawn_blocking).

use std::time::{SystemTime, UNIX_EPOCH};

use domain::error::CoreError;
use domain::models::history::{is_valid_item_type, ItemVersion};
use domain::traits::repository::{Page, Pagination};
use crate::repositories::helpers::{decode_activity_cursor, encode_activity_cursor};
use rusqlite::{params, Connection};
use std::sync::Arc;
use r2d2_sqlite::SqliteConnectionManager;
use r2d2::Pool;
const VERSION_COLUMNS: &str =
    "id, item_type, item_id, user_id, version, operation, data, created_at";

/// Repository over the `item_versions` history table.
pub struct HistoryRepository {
    pool: Arc<Pool<SqliteConnectionManager>>,
}

fn storage_err(err: rusqlite::Error) -> CoreError {
    CoreError::Storage(err.to_string())
}

fn invalid_type(item_type: &str) -> CoreError {
    CoreError::Validation(format!("Unsupported item type: {}", item_type))
}

fn version_not_found(version: i64, item_type: &str, item_id: &str) -> CoreError {
    CoreError::NotFound(format!(
        "Version {} of {} {} not found",
        version, item_type, item_id
    ))
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Physical table backing an item type.
fn table_for(item_type: &str) -> Option<&'static str> {
    match item_type {
        "note" => Some("notes"),
        "clipboard" => Some("clipboard_items"),
        "todo" => Some("todos"),
        "bookmark" => Some("bookmarks"),
        "contact" => Some("contacts"),
        "credential" => Some("credentials"),
        _ => None,
    }
}

/// Columns restored from a snapshot (everything except `id`, `user_id`,
/// `created_at` and `updated_at`, which are handled explicitly).
fn restored_columns(item_type: &str) -> Option<&'static [&'static str]> {
    Some(match item_type {
        "note" => &[
            "title", "content", "is_pinned", "tags", "color_name", "color_hex",
            "is_favorite", "trash_status", "position",
        ],
        "clipboard" => &[
            "content", "persist_to_disk", "tags", "color_name", "color_hex",
            "is_favorite", "trash_status", "position",
        ],
        "todo" => &[
            "title", "description", "completed", "due_date", "tags", "color_name",
            "color_hex", "is_favorite", "trash_status", "position",
        ],
        "bookmark" => &[
            "url", "title", "description", "tags", "color_name", "color_hex",
            "is_favorite", "trash_status", "position",
        ],
        "contact" => &[
            "name", "phones", "emails", "addresses", "notes", "tags", "color_name",
            "color_hex", "is_favorite", "trash_status", "position",
        ],
        "credential" => &[
            "website", "url", "username", "password_encrypted", "notes_encrypted",
            "totp_secret_encrypted", "tags", "color_name", "color_hex",
            "is_favorite", "trash_status", "position",
        ],
        _ => return None,
    })
}

fn row_to_version(row: &rusqlite::Row<'_>) -> rusqlite::Result<ItemVersion> {
    Ok(ItemVersion {
        id: row.get(0)?,
        item_type: row.get(1)?,
        item_id: row.get(2)?,
        user_id: row.get(3)?,
        version: row.get(4)?,
        operation: row.get(5)?,
        data: row.get(6)?,
        created_at: row.get(7)?,
    })
}

fn list_versions_sync(
    conn: &mut Connection,
    user_id: &str,
    item_type: &str,
    item_id: &str,
) -> Result<Vec<ItemVersion>, CoreError> {
    let sql = format!(
        "SELECT {} FROM item_versions WHERE item_type = ?1 AND item_id = ?2 AND user_id = ?3 ORDER BY version DESC",
        VERSION_COLUMNS
    );
    let mut stmt = conn.prepare(&sql).map_err(storage_err)?;
    let rows = stmt
        .query_map(params![item_type, item_id, user_id], row_to_version)
        .map_err(storage_err)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(storage_err)?);
    }
    Ok(out)
}

fn get_version_sync(
    conn: &Connection,
    user_id: &str,
    item_type: &str,
    item_id: &str,
    version: i64,
) -> Result<ItemVersion, CoreError> {
    let sql = format!(
        "SELECT {} FROM item_versions WHERE item_type = ?1 AND item_id = ?2 AND user_id = ?3 AND version = ?4",
        VERSION_COLUMNS
    );
    conn.query_row(&sql, params![item_type, item_id, user_id, version], row_to_version)
        .map_err(|err| match err {
            rusqlite::Error::QueryReturnedNoRows => version_not_found(version, item_type, item_id),
            other => storage_err(other),
        })
}

fn recent_activity_sync(
    conn: &mut Connection,
    user_id: &str,
    item_type: Option<&str>,
    limit: i64,
) -> Result<Vec<ItemVersion>, CoreError> {
    let limit = limit.clamp(1, 200);
    let mut out = Vec::new();
    if let Some(item_type) = item_type.filter(|t| !t.is_empty()) {
        if !is_valid_item_type(item_type) {
            return Err(invalid_type(item_type));
        }
        let sql = format!(
            "SELECT {} FROM item_versions WHERE user_id = ?1 AND item_type = ?2 ORDER BY created_at DESC, version DESC LIMIT ?3",
            VERSION_COLUMNS
        );
        let mut stmt = conn.prepare(&sql).map_err(storage_err)?;
        let rows = stmt
            .query_map(params![user_id, item_type, limit], row_to_version)
            .map_err(storage_err)?;
        for row in rows {
            out.push(row.map_err(storage_err)?);
        }
    } else {
        let sql = format!(
            "SELECT {} FROM item_versions WHERE user_id = ?1 ORDER BY created_at DESC, version DESC LIMIT ?2",
            VERSION_COLUMNS
        );
        let mut stmt = conn.prepare(&sql).map_err(storage_err)?;
        let rows = stmt
            .query_map(params![user_id, limit], row_to_version)
            .map_err(storage_err)?;
        for row in rows {
            out.push(row.map_err(storage_err)?);
        }
    }
    Ok(out)
}

fn max_version_for(
    tx: &rusqlite::Transaction<'_>,
    item_type: &str,
    item_id: &str,
) -> Result<i64, CoreError> {
    tx.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM item_versions WHERE item_type = ?1 AND item_id = ?2",
        params![item_type, item_id],
        |row| row.get(0),
    )
    .map_err(storage_err)
}

fn apply_snapshot_to_live_row(
    tx: &rusqlite::Transaction<'_>,
    user_id: &str,
    item_id: &str,
    table: &str,
    columns: &[&str],
    data: &str,
    now: i64,
) -> Result<(), CoreError> {
    let exists = match tx.query_row(
        &format!("SELECT 1 FROM {} WHERE id = ?1 AND user_id = ?2", table),
        params![item_id, user_id],
        |row| row.get::<_, i64>(0),
    ) {
        Ok(_) => true,
        Err(rusqlite::Error::QueryReturnedNoRows) => false,
        Err(other) => return Err(storage_err(other)),
    };

    if exists {
        let assignments: Vec<String> = columns
            .iter()
            .map(|column| format!("{} = json_extract(?1, '$.{}')", column, column))
            .collect();
        let sql = format!(
            "UPDATE {} SET {}, updated_at = ?2 WHERE id = ?3 AND user_id = ?4",
            table,
            assignments.join(", ")
        );
        tx.execute(&sql, params![data, now, item_id, user_id])
            .map_err(storage_err)?;
    } else {
        let mut column_names: Vec<&str> = vec!["id"];
        column_names.extend(columns.iter().copied());
        column_names.push("created_at");
        let placeholders: Vec<String> = column_names
            .iter()
            .map(|column| format!("json_extract(?1, '$.{}')", column))
            .collect();
        let sql = format!(
            "INSERT INTO {} ({}, updated_at, user_id) VALUES ({}, ?2, ?3)",
            table,
            column_names.join(", "),
            placeholders.join(", ")
        );
        tx.execute(&sql, params![data, now, user_id])
            .map_err(storage_err)?;
    }
    Ok(())
}

fn restore_version_sync(
    conn: &mut Connection,
    user_id: &str,
    item_type: &str,
    item_id: &str,
    version: i64,
    table: &str,
    columns: &[&str],
) -> Result<ItemVersion, CoreError> {
    let tx = conn.transaction().map_err(storage_err)?;

    // 1. Load the requested snapshot (must belong to the user).
    let data: String = tx
        .query_row(
            "SELECT data FROM item_versions WHERE item_type = ?1 AND item_id = ?2 AND version = ?3 AND user_id = ?4",
            params![item_type, item_id, version, user_id],
            |row| row.get(0),
        )
        .map_err(|err| match err {
            rusqlite::Error::QueryReturnedNoRows => version_not_found(version, item_type, item_id),
            other => storage_err(other),
        })?;

    // 2. Version watermark before the restore.
    let max_before = max_version_for(&tx, item_type, item_id)?;

    // 3. Apply the snapshot — update the live row, or resurrect it.
    apply_snapshot_to_live_row(&tx, user_id, item_id, table, columns, &data, now_secs())?;

    // 4. Label the freshly recorded version as a restore.
    let max_after = max_version_for(&tx, item_type, item_id)?;
    if max_after > max_before {
        tx.execute(
            "UPDATE item_versions SET operation = 'restored' WHERE item_type = ?1 AND item_id = ?2 AND version = ?3",
            params![item_type, item_id, max_after],
        )
        .map_err(storage_err)?;
    }
    tx.commit().map_err(storage_err)?;

    let target = if max_after > max_before { max_after } else { version };
    get_version_sync(conn, user_id, item_type, item_id, target)
}

fn purge_history_sync(
    conn: &mut Connection,
    user_id: &str,
    item_type: &str,
    item_id: &str,
) -> Result<u64, CoreError> {
    let purged = conn
        .execute(
            "DELETE FROM item_versions WHERE item_type = ?1 AND item_id = ?2 AND user_id = ?3",
            params![item_type, item_id, user_id],
        )
        .map_err(storage_err)?;
    Ok(purged as u64)
}

impl HistoryRepository {
    pub fn new(pool: Arc<Pool<SqliteConnectionManager>>) -> Self {
        Self { pool }
    }

    /// Runs `f` on the blocking thread pool with a pooled connection.
    async fn with_conn<T, F>(&self, f: F) -> Result<T, CoreError>
    where
        F: FnOnce(&mut Connection) -> Result<T, CoreError> + Send + 'static,
        T: Send + 'static,
    {
        let pool = self.pool.clone();
        let result = tokio::task::spawn_blocking(move || {
            let mut conn = match pool.get() {
                Ok(conn) => conn,
                Err(err) => return Err(CoreError::Storage(err.to_string())),
            };
            f(&mut conn)
        })
        .await
        .map_err(|err| CoreError::Storage(err.to_string()))?;
        result
    }

    /// All versions of one item, newest first.
    pub async fn list_versions(
        &self,
        user_id: &str,
        item_type: &str,
        item_id: &str,
    ) -> Result<Vec<ItemVersion>, CoreError> {
        if !is_valid_item_type(item_type) {
            return Err(invalid_type(item_type));
        }
        let user_id = user_id.to_string();
        let item_type = item_type.to_string();
        let item_id = item_id.to_string();
        self.with_conn(move |conn| {
            list_versions_sync(conn, &user_id, &item_type, &item_id)
        })
        .await
    }

    /// A single version of an item.
    pub async fn get_version(
        &self,
        user_id: &str,
        item_type: &str,
        item_id: &str,
        version: i64,
    ) -> Result<ItemVersion, CoreError> {
        if !is_valid_item_type(item_type) {
            return Err(invalid_type(item_type));
        }
        let user_id = user_id.to_string();
        let item_type = item_type.to_string();
        let item_id = item_id.to_string();
        self.with_conn(move |conn| {
            get_version_sync(conn, &user_id, &item_type, &item_id, version)
        })
        .await
    }

    /// Most recent versions across all (or one) vault type, newest first.
    pub async fn recent_activity(
        &self,
        user_id: &str,
        item_type: Option<&str>,
        limit: i64,
    ) -> Result<Vec<ItemVersion>, CoreError> {
        let item_type = match item_type {
            Some(t) if !t.trim().is_empty() => {
                if !is_valid_item_type(t) {
                    return Err(invalid_type(t));
                }
                Some(t.to_string())
            }
            _ => None,
        };
        let user_id = user_id.to_string();
        self.with_conn(move |conn| {
            recent_activity_sync(conn, &user_id, item_type.as_deref(), limit)
        })
        .await
    }

    /// Restore an item to the given version. The restore itself is recorded
    /// as a new `restored` version, and restoring a hard-deleted item
    /// resurrects it.
    pub async fn restore_version(
        &self,
        user_id: &str,
        item_type: &str,
        item_id: &str,
        version: i64,
    ) -> Result<ItemVersion, CoreError> {
        let table = match table_for(item_type) {
            Some(table) => table,
            None => return Err(invalid_type(item_type)),
        };
        let columns = match restored_columns(item_type) {
            Some(columns) => columns,
            None => return Err(invalid_type(item_type)),
        };
        let user_id = user_id.to_string();
        let item_type = item_type.to_string();
        let item_id = item_id.to_string();
        self.with_conn(move |conn| {
            restore_version_sync(conn, &user_id, &item_type, &item_id, version, table, columns)
        })
        .await
    }

    /// Delete every recorded version of an item. Returns the purged count.
    pub async fn purge_history(
        &self,
        user_id: &str,
        item_type: &str,
        item_id: &str,
    ) -> Result<u64, CoreError> {
        if !is_valid_item_type(item_type) {
            return Err(invalid_type(item_type));
        }
        let user_id = user_id.to_string();
        let item_type = item_type.to_string();
        let item_id = item_id.to_string();
        self.with_conn(move |conn| {
            purge_history_sync(conn, &user_id, &item_type, &item_id)
        })
        .await
    }
}

#[async_trait::async_trait]
impl domain::traits::history::HistoryRepository for HistoryRepository {
    async fn list_versions_paginated(
        &self,
        user_id: &str,
        item_type: &str,
        item_id: &str,
        pagination: Pagination,
    ) -> Result<Page<ItemVersion>, CoreError> {
        if !is_valid_item_type(item_type) {
            return Err(invalid_type(item_type));
        }
        let user_id = user_id.to_string();
        let item_type = item_type.to_string();
        let item_id = item_id.to_string();
        let limit = pagination.limit as i64;
        let before_version: Option<i64> = match pagination.cursor.as_deref() {
            Some(c) => Some(
                c.parse::<i64>()
                    .map_err(|_| CoreError::Validation("Invalid cursor".to_string()))?,
            ),
            None => None,
        };
        self.with_conn(move |conn| {
            let fetch = limit.saturating_add(1);
            let mut versions = Vec::new();
            if let Some(before) = before_version {
                let sql = format!(
                    "SELECT {} FROM item_versions WHERE item_type = ?1 AND item_id = ?2 AND user_id = ?3 AND version < ?4 ORDER BY version DESC LIMIT ?5",
                    VERSION_COLUMNS
                );
                let mut stmt = conn.prepare(&sql).map_err(storage_err)?;
                let rows = stmt
                    .query_map(
                        params![item_type, item_id, user_id, before, fetch],
                        row_to_version,
                    )
                    .map_err(storage_err)?;
                for row in rows {
                    versions.push(row.map_err(storage_err)?);
                }
            } else {
                let sql = format!(
                    "SELECT {} FROM item_versions WHERE item_type = ?1 AND item_id = ?2 AND user_id = ?3 ORDER BY version DESC LIMIT ?4",
                    VERSION_COLUMNS
                );
                let mut stmt = conn.prepare(&sql).map_err(storage_err)?;
                let rows = stmt
                    .query_map(
                        params![item_type, item_id, user_id, fetch],
                        row_to_version,
                    )
                    .map_err(storage_err)?;
                for row in rows {
                    versions.push(row.map_err(storage_err)?);
                }
            }
            let has_more = versions.len() as i64 > limit;
            if has_more {
                versions.truncate(limit as usize);
            }
            let next_cursor = if has_more {
                versions.last().map(|v| v.version.to_string())
            } else {
                None
            };
            Ok(Page {
                items: versions,
                next_cursor,
            })
        })
        .await
    }

    async fn get_version(
        &self,
        user_id: &str,
        item_type: &str,
        item_id: &str,
        version: i64,
    ) -> Result<ItemVersion, CoreError> {
        HistoryRepository::get_version(self, user_id, item_type, item_id, version).await
    }

    async fn recent_activity_paginated(
        &self,
        user_id: &str,
        item_type: Option<&str>,
        pagination: Pagination,
    ) -> Result<Page<ItemVersion>, CoreError> {
        let item_type_filter = match item_type {
            Some(t) if !t.trim().is_empty() => {
                if !is_valid_item_type(t) {
                    return Err(invalid_type(t));
                }
                Some(t.to_string())
            }
            _ => None,
        };
        let user_id = user_id.to_string();
        let limit = pagination.limit as i64;
        let cursor = pagination.cursor.clone();
        self.with_conn(move |conn| {
            let fetch = limit.saturating_add(1);
            let before: Option<(i64, i64, String)> = match cursor.as_deref() {
                Some(c) => Some(decode_activity_cursor(c).ok_or_else(|| {
                    CoreError::Validation("Invalid cursor".to_string())
                })?),
                None => None,
            };
            let mut conditions = vec!["user_id = ?1".to_string()];
            let mut bind: Vec<rusqlite::types::Value> = vec![rusqlite::types::Value::Text(user_id)];
            if let Some(t) = item_type_filter {
                bind.push(rusqlite::types::Value::Text(t));
                conditions.push(format!("item_type = ?{}", bind.len()));
            }
            if let Some((ca, ver, id)) = before {
                let first = bind.len() + 1;
                bind.push(rusqlite::types::Value::Integer(ca));
                bind.push(rusqlite::types::Value::Integer(ver));
                bind.push(rusqlite::types::Value::Text(id));
                conditions.push(format!(
                    "(created_at, version, id) < (?{}, ?{}, ?{})",
                    first,
                    first + 1,
                    first + 2
                ));
            }
            bind.push(rusqlite::types::Value::Integer(fetch));
            let sql = format!(
                "SELECT {} FROM item_versions WHERE {} ORDER BY created_at DESC, version DESC, id DESC LIMIT ?{}",
                VERSION_COLUMNS,
                conditions.join(" AND "),
                bind.len()
            );
            let mut out = Vec::new();
            let mut stmt = conn.prepare(&sql).map_err(storage_err)?;
            let rows = stmt
                .query_map(rusqlite::params_from_iter(bind.iter()), row_to_version)
                .map_err(storage_err)?;
            for row in rows {
                out.push(row.map_err(storage_err)?);
            }
            let has_more = out.len() as i64 > limit;
            if has_more {
                out.truncate(limit as usize);
            }
            let next_cursor = if has_more {
                out.last()
                    .map(|v| encode_activity_cursor(v.created_at, v.version, &v.id))
            } else {
                None
            };
            Ok(Page {
                items: out,
                next_cursor,
            })
        })
        .await
    }

    async fn restore_version(
        &self,
        user_id: &str,
        item_type: &str,
        item_id: &str,
        version: i64,
    ) -> Result<ItemVersion, CoreError> {
        HistoryRepository::restore_version(self, user_id, item_type, item_id, version).await
    }

    async fn purge_history(
        &self,
        user_id: &str,
        item_type: &str,
        item_id: &str,
    ) -> Result<u64, CoreError> {
        HistoryRepository::purge_history(self, user_id, item_type, item_id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use r2d2::Pool;
    use r2d2_sqlite::SqliteConnectionManager;

    fn migrated_pool() -> Pool<SqliteConnectionManager> {
        let pool = Pool::builder()
            .max_size(1)
            .build(SqliteConnectionManager::memory())
            .expect("memory pool");
        {
            let conn = pool.get().expect("conn");
            conn.execute_batch("PRAGMA foreign_keys = ON;").expect("fk pragma");
        }
        crate::migrations::run_migrations(&pool).expect("migrations");
        pool
    }

    #[test]
    fn restore_version_sync_restores_resurrects_and_enforces_tenant_isolation() {
        let pool = migrated_pool();
        let mut conn = pool.get().expect("conn");
        let table = table_for("note").expect("note table");
        let cols = restored_columns("note").expect("note cols");

        conn.execute(
            "INSERT INTO users (id, username, password_hash, created_at, updated_at) VALUES ('u1', 'alice', 'h1', 1, 1), ('u2', 'bob', 'h2', 1, 1)",
            [],
        )
        .expect("seed users");
        conn.execute(
            "INSERT INTO notes (id, user_id, title, content, is_pinned, tags, is_favorite, trash_status, created_at, updated_at, position)
             VALUES ('n1', 'u1', 'v1', 'first', 0, '[]', 0, 'Active', 10, 10, 100.0)",
            [],
        )
        .expect("insert v1");
        conn.execute(
            "UPDATE notes SET title = 'v2', content = 'second', updated_at = 20 WHERE id = 'n1' AND user_id = 'u1'",
            [],
        )
        .expect("update v2");

        let versions = list_versions_sync(&mut conn, "u1", "note", "n1").expect("list versions");
        assert!(versions.len() >= 2, "expected version triggers to record v1 and v2");
        let v1_num = versions.last().expect("v1").version;
        let v2_num = versions.first().expect("v2").version;

        // Cross-tenant and missing-version checks
        assert!(matches!(
            restore_version_sync(&mut conn, "u2", "note", "n1", v1_num, table, cols),
            Err(CoreError::NotFound(_))
        ));
        assert!(matches!(
            restore_version_sync(&mut conn, "u1", "note", "n1", 9999, table, cols),
            Err(CoreError::NotFound(_))
        ));

        // Restore live row back to v1
        let restored = restore_version_sync(&mut conn, "u1", "note", "n1", v1_num, table, cols)
            .expect("restore v1");
        assert_eq!(restored.operation, "restored");
        let live_title: String = conn
            .query_row("SELECT title FROM notes WHERE id = 'n1' AND user_id = 'u1'", [], |r| r.get(0))
            .expect("live title");
        assert_eq!(live_title, "v1");

        // Delete row and resurrect v2 snapshot
        conn.execute("DELETE FROM notes WHERE id = 'n1' AND user_id = 'u1'", [])
            .expect("delete note");
        let resurrected = restore_version_sync(&mut conn, "u1", "note", "n1", v2_num, table, cols)
            .expect("resurrect v2");
        assert_eq!(resurrected.operation, "restored");
        let back_title: String = conn
            .query_row("SELECT title FROM notes WHERE id = 'n1' AND user_id = 'u1'", [], |r| r.get(0))
            .expect("resurrected title");
        assert_eq!(back_title, "v2");
    }

    #[tokio::test]
    async fn recent_activity_paginated_filters_and_paginates() {
        let pool = Arc::new(migrated_pool());
        {
            let conn = pool.get().expect("conn");
            conn.execute(
                "INSERT INTO users (id, username, password_hash, created_at, updated_at) VALUES ('u1', 'alice', 'h1', 1, 1)",
                [],
            )
            .expect("user");
            conn.execute(
                "INSERT INTO notes (id, user_id, title, content, is_pinned, tags, is_favorite, trash_status, created_at, updated_at, position)
                 VALUES ('n1', 'u1', 'a', '1', 0, '[]', 0, 'Active', 10, 10, 1.0),
                        ('n2', 'u1', 'b', '2', 0, '[]', 0, 'Active', 20, 20, 2.0)",
                [],
            )
            .expect("notes");
            conn.execute(
                "INSERT INTO todos (id, user_id, title, description, completed, tags, is_favorite, trash_status, created_at, updated_at, position)
                 VALUES ('t1', 'u1', 'todo', 'd', 0, '[]', 0, 'Active', 30, 30, 1.0)",
                [],
            )
            .expect("todo");
        }
        let repo = HistoryRepository::new(pool);

        let p1 = domain::traits::history::HistoryRepository::recent_activity_paginated(
            &repo,
            "u1",
            None,
            Pagination::new(Some(2), None),
        )
        .await
        .expect("page 1");
        assert_eq!(p1.items.len(), 2);
        assert!(p1.next_cursor.is_some());

        let p2 = domain::traits::history::HistoryRepository::recent_activity_paginated(
            &repo,
            "u1",
            None,
            Pagination::new(Some(2), p1.next_cursor),
        )
        .await
        .expect("page 2");
        assert_eq!(p2.items.len(), 1);
        assert!(p2.next_cursor.is_none());

        let only_notes_p1 = domain::traits::history::HistoryRepository::recent_activity_paginated(
            &repo,
            "u1",
            Some("note"),
            Pagination::new(Some(1), None),
        )
        .await
        .expect("notes p1");
        assert_eq!(only_notes_p1.items.len(), 1);
        assert_eq!(only_notes_p1.items[0].item_type, "note");
        assert!(only_notes_p1.next_cursor.is_some());

        let only_notes_p2 = domain::traits::history::HistoryRepository::recent_activity_paginated(
            &repo,
            "u1",
            Some("note"),
            Pagination::new(Some(1), only_notes_p1.next_cursor),
        )
        .await
        .expect("notes p2");
        assert_eq!(only_notes_p2.items.len(), 1);
        assert_eq!(only_notes_p2.items[0].item_type, "note");

        assert!(matches!(
            domain::traits::history::HistoryRepository::recent_activity_paginated(
                &repo,
                "u1",
                Some("bogus"),
                Pagination::new(Some(5), None),
            )
            .await,
            Err(CoreError::Validation(_))
        ));
        assert!(matches!(
            domain::traits::history::HistoryRepository::recent_activity_paginated(
                &repo,
                "u1",
                None,
                Pagination::new(Some(5), Some("bad-cursor".to_string())),
            )
            .await,
            Err(CoreError::Validation(_))
        ));
    }
}
