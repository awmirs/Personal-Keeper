use crate::pool::DbPool;
use domain::error::CoreError;
use domain::models::common::{ColorLabel, ItemMetadata, Tag, TrashStatus};
use domain::traits::repository::{Page, Pagination};
use rusqlite::{params, Row};
use std::sync::Arc;

#[derive(Clone, Copy)]
pub(crate) struct VaultTable {
    pub table: &'static str,
    pub fts_table: &'static str,
    pub columns: &'static str,
}

impl VaultTable {
    fn qualified_columns(self) -> String {
        self.columns
            .split(',')
            .map(|c| format!("t.{}", c.trim()))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

pub(crate) async fn run_blocking<T, F>(pool: &Arc<DbPool>, f: F) -> Result<T, CoreError>
where
    T: Send + 'static,
    F: FnOnce(&rusqlite::Connection) -> Result<T, CoreError> + Send + 'static,
{
    let pool = Arc::clone(pool);
    tokio::task::spawn_blocking(move || {
        let conn = pool.get().map_err(|e| CoreError::Storage(e.to_string()))?;
        f(&conn)
    })
    .await
    .map_err(|e| CoreError::Internal(e.to_string()))?
}

type RowMapper<T> = fn(&Row<'_>) -> Result<T, rusqlite::Error>;

fn collect_rows<T>(
    rows: rusqlite::MappedRows<'_, RowMapper<T>>,
) -> Result<Vec<T>, CoreError> {
    let mut items = Vec::new();
    for row in rows {
        items.push(row.map_err(|e| CoreError::Storage(e.to_string()))?);
    }
    Ok(items)
}

fn finish_page<T>(
    mut items: Vec<T>,
    limit: i64,
    meta_of: fn(&T) -> &ItemMetadata,
) -> Page<T> {
    let has_more = items.len() as i64 > limit;
    if has_more {
        items.truncate(limit as usize);
    }
    let next_cursor = if has_more {
        items.last().map(|it| {
            let meta = meta_of(it);
            encode_cursor(meta.position, &meta.id.to_string())
        })
    } else {
        None
    };
    Page { items, next_cursor }
}

pub(crate) async fn find_by_id_in<T>(
    pool: &Arc<DbPool>,
    spec: VaultTable,
    user_id: &str,
    id: &str,
    mapper: RowMapper<T>,
) -> Result<Option<T>, CoreError>
where
    T: Send + 'static,
{
    let id = id.to_string();
    let user_id = user_id.to_string();
    let sql = format!(
        "SELECT {cols} FROM {table} WHERE id = ?1 AND user_id = ?2",
        cols = spec.columns,
        table = spec.table,
    );
    run_blocking(pool, move |conn| {
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        let mut rows = stmt
            .query_map(params![id, user_id], mapper)
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        match rows.next() {
            Some(Ok(item)) => Ok(Some(item)),
            Some(Err(e)) => Err(CoreError::Storage(e.to_string())),
            None => Ok(None),
        }
    })
    .await
}

pub(crate) async fn list_paginated_in<T>(
    pool: &Arc<DbPool>,
    spec: VaultTable,
    user_id: &str,
    pagination: Pagination,
    mapper: RowMapper<T>,
    meta_of: fn(&T) -> &ItemMetadata,
) -> Result<Page<T>, CoreError>
where
    T: Send + 'static,
{
    let user_id = user_id.to_string();
    let limit = pagination.limit as i64;
    let cursor = pagination.cursor;
    run_blocking(pool, move |conn| {
        let fetch = limit.saturating_add(1);
        let items = match cursor {
            Some(c) => {
                let (pos, id) = decode_cursor(&c)
                    .ok_or_else(|| CoreError::Validation("Invalid cursor".to_string()))?;
                let sql = format!(
                    "SELECT {cols} FROM {table} WHERE user_id = ?1 AND (position, id) > (?2, ?3) ORDER BY position ASC, id ASC LIMIT ?4",
                    cols = spec.columns,
                    table = spec.table,
                );
                let mut stmt = conn
                    .prepare(&sql)
                    .map_err(|e| CoreError::Storage(e.to_string()))?;
                let rows = stmt
                    .query_map(params![user_id, pos, id, fetch], mapper)
                    .map_err(|e| CoreError::Storage(e.to_string()))?;
                collect_rows(rows)?
            }
            None => {
                let sql = format!(
                    "SELECT {cols} FROM {table} WHERE user_id = ?1 ORDER BY position ASC, id ASC LIMIT ?2",
                    cols = spec.columns,
                    table = spec.table,
                );
                let mut stmt = conn
                    .prepare(&sql)
                    .map_err(|e| CoreError::Storage(e.to_string()))?;
                let rows = stmt
                    .query_map(params![user_id, fetch], mapper)
                    .map_err(|e| CoreError::Storage(e.to_string()))?;
                collect_rows(rows)?
            }
        };
        Ok(finish_page(items, limit, meta_of))
    })
    .await
}

pub(crate) async fn delete_from(
    pool: &Arc<DbPool>,
    spec: VaultTable,
    user_id: &str,
    id: &str,
) -> Result<(), CoreError> {
    let id = id.to_string();
    let user_id = user_id.to_string();
    let sql = format!("DELETE FROM {table} WHERE id = ?1 AND user_id = ?2", table = spec.table);
    run_blocking(pool, move |conn| {
        conn.execute(&sql, params![id, user_id])
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(())
    })
    .await
}

pub(crate) async fn search_paginated_in<T>(
    pool: &Arc<DbPool>,
    spec: VaultTable,
    user_id: &str,
    query: &str,
    pagination: Pagination,
    mapper: RowMapper<T>,
    meta_of: fn(&T) -> &ItemMetadata,
) -> Result<Page<T>, CoreError>
where
    T: Send + 'static,
{
    let fts = fts5_query(query);
    if fts.is_empty() {
        return Ok(Page::empty());
    }
    let user_id = user_id.to_string();
    let limit = pagination.limit as i64;
    let cursor = pagination.cursor;
    run_blocking(pool, move |conn| {
        let fetch = limit.saturating_add(1);
        let qcols = spec.qualified_columns();
        let items = match cursor {
            Some(c) => {
                let (pos, id) = decode_cursor(&c)
                    .ok_or_else(|| CoreError::Validation("Invalid cursor".to_string()))?;
                let sql = format!(
                    "SELECT {qcols} FROM {table} t                      JOIN {fts_table} ON {fts_table}.rowid = t.rowid                      WHERE t.user_id = ?1 AND {fts_table} MATCH ?2 AND (t.position, t.id) > (?3, ?4)                      ORDER BY t.position ASC, t.id ASC LIMIT ?5",
                    table = spec.table,
                    fts_table = spec.fts_table,
                );
                let mut stmt = conn
                    .prepare(&sql)
                    .map_err(|e| CoreError::Storage(e.to_string()))?;
                let rows = stmt
                    .query_map(params![user_id, fts, pos, id, fetch], mapper)
                    .map_err(|e| CoreError::Storage(e.to_string()))?;
                collect_rows(rows)?
            }
            None => {
                let sql = format!(
                    "SELECT {qcols} FROM {table} t                      JOIN {fts_table} ON {fts_table}.rowid = t.rowid                      WHERE t.user_id = ?1 AND {fts_table} MATCH ?2                      ORDER BY t.position ASC, t.id ASC LIMIT ?3",
                    table = spec.table,
                    fts_table = spec.fts_table,
                );
                let mut stmt = conn
                    .prepare(&sql)
                    .map_err(|e| CoreError::Storage(e.to_string()))?;
                let rows = stmt
                    .query_map(params![user_id, fts, fetch], mapper)
                    .map_err(|e| CoreError::Storage(e.to_string()))?;
                collect_rows(rows)?
            }
        };
        Ok(finish_page(items, limit, meta_of))
    })
    .await
}

/// `id` is always read from column 0.
/// `tags_start` is the column where the `tags` JSON field begins.
/// The following nine columns are expected to be:
///   tags, color_name, color_hex, is_favorite, trash_status,
///   created_at, updated_at, position
pub fn parse_item_metadata(row: &Row, tags_start: usize) -> Result<ItemMetadata, rusqlite::Error> {
    let id: String = row.get(0)?;
    let tags_json: String = row.get(tags_start)?;
    let color_name: Option<String> = row.get(tags_start + 1)?;
    let color_hex: Option<String> = row.get(tags_start + 2)?;
    let is_favorite: bool = row.get::<_, i32>(tags_start + 3)? != 0;
    let trash_status_str: String = row.get(tags_start + 4)?;
    let created_at: i64 = row.get(tags_start + 5)?;
    let updated_at: i64 = row.get(tags_start + 6)?;
    let position: f64 = row.get(tags_start + 7)?;

    let tags: Vec<Tag> = serde_json::from_str(&tags_json).unwrap_or_default();
    let color = match (color_name, color_hex) {
        (Some(name), Some(hex)) => Some(ColorLabel { name, hex }),
        _ => None,
    };
    let trash_status = match trash_status_str.as_str() {
        "Trashed" => TrashStatus::Trashed,
        "Deleted" => TrashStatus::Deleted,
        _ => TrashStatus::Active,
    };

    Ok(ItemMetadata {
        id: uuid::Uuid::parse_str(&id).map_err(|_| rusqlite::Error::InvalidQuery)?,
        created_at,
        updated_at,
        tags,
        color,
        is_favorite,
        trash_status,
        position,
    })
}

/// Converts a raw user query into FTS5 MATCH syntax.
///
/// Strategy: split on whitespace, keep only Unicode alphanumerics plus
/// `_`, `-` and `.` in each token, wrap every token in double quotes
/// (escaping embedded `"` by doubling) and append `*` for prefix
/// matching. Tokens are joined with a space, which FTS5 treats as an
/// implicit AND.
///
/// Examples:
///   `hello world`   → `"hello"* "world"*`
///   `"unbalanced`   → `"unbalanced"*`
///   `a:b (c) -d`    → `"a"* "b"* "c"* "d"*`
///   `!!!`           → `` (caller must short-circuit on empty result)
pub fn fts5_query(raw: &str) -> String {
    let mut out = String::new();
    for token in raw.split_whitespace() {
        let cleaned: String = token
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-' || *c == '.')
            .collect();
        if cleaned.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push('"');
        for ch in cleaned.chars() {
            if ch == '"' {
                out.push('"');
                out.push('"');
            } else {
                out.push(ch);
            }
        }
        out.push('"');
        out.push('*');
    }
    out
}

/// Encodes a pagination cursor for keyset pagination on
/// `(position, id) ASC`. UUIDs never contain a `:`, so `split_once(':')`
/// decodes the cursor unambiguously.
pub fn encode_cursor(position: f64, id: &str) -> String {
    format!("{}:{}", position, id)
}

/// Inverse of `encode_cursor`. Returns `None` if the cursor is
/// malformed; callers translate that into `CoreError::Validation`.
pub fn decode_cursor(cursor: &str) -> Option<(f64, String)> {
    let (pos_s, id) = cursor.split_once(':')?;
    let pos: f64 = pos_s.parse().ok()?;
    if id.is_empty() {
        return None;
    }
    Some((pos, id.to_string()))
}

/// Encodes a cursor for the recent-activity feed, ordered by
/// `(created_at, version, id) DESC`.
pub fn encode_activity_cursor(created_at: i64, version: i64, id: &str) -> String {
    format!("{}:{}:{}", created_at, version, id)
}

/// Inverse of `encode_activity_cursor`.
pub fn decode_activity_cursor(cursor: &str) -> Option<(i64, i64, String)> {
    let mut parts = cursor.splitn(3, ':');
    let created_at: i64 = parts.next()?.parse().ok()?;
    let version: i64 = parts.next()?.parse().ok()?;
    let id = parts.next()?.to_string();
    if id.is_empty() {
        return None;
    }
    Some((created_at, version, id))
}

/// Macro to generate `get_next_position` and `update_positions` methods
/// on a repository struct. Call inside an `impl` block with the table name.
///
/// The `$table` argument doubles as the counter entity name used by
/// `position_counters`; both must be stable per vault.
macro_rules! impl_position_helpers {
    ($table:expr) => {
        /// Atomically reserve the next ordering slot for `user_id`.
        ///
        /// A single INSERT … ON CONFLICT DO UPDATE … RETURNING against
        /// `position_counters` is the whole operation: on first use for a
        /// (user, entity) pair the row is created with the base table's
        /// current MAX(position) + 1000, on every later call the counter
        /// is bumped by 1000 in the same statement. No read-then-write
        /// race, no extra round trips.
        pub async fn get_next_position(&self, user_id: &str) -> Result<f64, CoreError> {
            let pool = Arc::clone(&self.pool);
            let entity = $table.to_string();
            let sql = format!(
                "INSERT INTO position_counters (user_id, entity, next_position) \
                 VALUES (?1, ?2, COALESCE((SELECT MAX(position) FROM {table} WHERE user_id = ?1), 0.0) + 1000.0) \
                 ON CONFLICT(user_id, entity) DO UPDATE SET next_position = position_counters.next_position + 1000.0 \
                 RETURNING next_position",
                table = $table,
            );
            let user_id = user_id.to_string();
            tokio::task::spawn_blocking(move || {
                let conn = pool.get().map_err(|e| CoreError::Storage(e.to_string()))?;
                let pos: f64 = conn
                    .query_row(&sql, rusqlite::params![user_id, entity], |row| row.get(0))
                    .map_err(|e| CoreError::Storage(e.to_string()))?;
                Ok(pos)
            })
            .await
            .map_err(|e| CoreError::Internal(e.to_string()))?
        }

        /// Apply a batch of (id, position) updates in one transaction.
        ///
        /// Uses a single `UPDATE … FROM (VALUES …)` per chunk of 400 rows
        /// instead of one UPDATE per row. Chunking keeps the parameter
        /// count under SQLite's 999 limit: 1 (updated_at) + 2 per entry
        /// (id, position) + 1 (user_id) = 802 max per statement.
        pub async fn update_positions(
            &self,
            user_id: &str,
            positions: &[(uuid::Uuid, f64)],
        ) -> Result<(), CoreError> {
            if positions.is_empty() {
                return Ok(());
            }
            let pool = Arc::clone(&self.pool);
            let user_id = user_id.to_string();
            let updates: Vec<(String, f64)> = positions
                .iter()
                .map(|(id, pos)| (id.to_string(), *pos))
                .collect();
            tokio::task::spawn_blocking(move || {
                let mut conn = pool.get().map_err(|e| CoreError::Storage(e.to_string()))?;
                let tx = conn.transaction().map_err(|e| CoreError::Storage(e.to_string()))?;
                let now = chrono::Utc::now().timestamp();
                for chunk in updates.chunks(400) {
                    let placeholders: Vec<String> = (0..chunk.len())
                        .map(|i| format!("(?{}, ?{})", i * 2 + 2, i * 2 + 3))
                        .collect();
                    let user_id_param = chunk.len() * 2 + 2;
                    // SQLite names VALUES columns column1/column2 and rejects AS v(id, position).
                    let sql = format!(
                        "UPDATE {table} SET position = v.column2, updated_at = ?1 \
                         FROM (VALUES {placeholders}) AS v \
                         WHERE {table}.id = v.column1 AND {table}.user_id = ?{uidx}",
                        table = $table,
                        placeholders = placeholders.join(", "),
                        uidx = user_id_param,
                    );
                    let mut params: Vec<rusqlite::types::Value> =
                        Vec::with_capacity(chunk.len() * 2 + 2);
                    params.push(rusqlite::types::Value::Integer(now));
                    for (id, pos) in chunk {
                        params.push(rusqlite::types::Value::Text(id.clone()));
                        params.push(rusqlite::types::Value::Real(*pos));
                    }
                    params.push(rusqlite::types::Value::Text(user_id.clone()));
                    tx.execute(&sql, rusqlite::params_from_iter(params.iter()))
                        .map_err(|e| CoreError::Storage(e.to_string()))?;
                }
                tx.commit().map_err(|e| CoreError::Storage(e.to_string()))?;
                Ok(())
            })
            .await
            .map_err(|e| CoreError::Internal(e.to_string()))?
        }
    };
}
pub(crate) use impl_position_helpers;

#[cfg(test)]
mod tests {
    use super::*;
    use r2d2::Pool;
    use r2d2_sqlite::SqliteConnectionManager;

    struct StubRow {
        meta: ItemMetadata,
    }

    fn memory_pool() -> Arc<DbPool> {
        let pool = Pool::builder()
            .max_size(1)
            .build(SqliteConnectionManager::memory())
            .expect("in-memory sqlite pool");
        Arc::new(pool)
    }

    fn parse_stub(row: &Row<'_>) -> Result<StubRow, rusqlite::Error> {
        Ok(StubRow {
            meta: parse_item_metadata(row, 2)?,
        })
    }

    fn empty_stub(_row: &Row<'_>) -> Result<StubRow, rusqlite::Error> {
        Ok(StubRow {
            meta: ItemMetadata {
                id: uuid::Uuid::nil(),
                created_at: 0,
                updated_at: 0,
                tags: Vec::new(),
                color: None,
                is_favorite: false,
                trash_status: TrashStatus::Active,
                position: 0.0,
            },
        })
    }

    const TEST_TABLE: VaultTable = VaultTable {
        table: "test_vault",
        fts_table: "test_vault_fts",
        columns: "id, title, tags, color_name, color_hex, is_favorite, trash_status, created_at, updated_at, position",
    };

    #[test]
    fn fts_and_cursor_helpers_roundtrip() {
        assert_eq!(fts5_query("hello world"), "\"hello\"* \"world\"*");
        assert_eq!(fts5_query("!!!"), "");
        assert_eq!(
            decode_cursor(&encode_cursor(12.5, "abc")),
            Some((12.5, "abc".to_string()))
        );
        assert_eq!(decode_cursor("bad"), None);
        assert_eq!(decode_cursor("12.5:"), None);
        assert_eq!(
            decode_activity_cursor(&encode_activity_cursor(10, 2, "id:1")),
            Some((10, 2, "id:1".to_string()))
        );
    }

    #[tokio::test]
    async fn all_vault_table_specs_match_migrated_schema() {
        let pool = memory_pool();
        crate::migrations::run_migrations(&pool).expect("migrations succeed");
        let specs = [
            super::super::bookmarks::TABLE,
            super::super::clipboard::TABLE,
            super::super::contacts::TABLE,
            super::super::credentials::TABLE,
            super::super::notes::TABLE,
            super::super::todos::TABLE,
        ];
        for spec in specs {
            assert!(
                find_by_id_in(&pool, spec, "u1", "missing", empty_stub)
                    .await
                    .unwrap_or_else(|e| panic!("find_by_id_in failed for {}: {e}", spec.table))
                    .is_none()
            );
            let page = list_paginated_in(
                &pool,
                spec,
                "u1",
                Pagination::new(Some(10), None),
                empty_stub,
                |it| &it.meta,
            )
            .await
            .unwrap_or_else(|e| panic!("list_paginated_in failed for {}: {e}", spec.table));
            assert!(page.items.is_empty() && page.next_cursor.is_none());
            let page_c = list_paginated_in(
                &pool,
                spec,
                "u1",
                Pagination::new(Some(10), Some("0:x".to_string())),
                empty_stub,
                |it| &it.meta,
            )
            .await
            .unwrap_or_else(|e| panic!("list_paginated_in cursor failed for {}: {e}", spec.table));
            assert!(page_c.items.is_empty());
            let search = search_paginated_in(
                &pool,
                spec,
                "u1",
                "hello",
                Pagination::new(Some(10), None),
                empty_stub,
                |it| &it.meta,
            )
            .await
            .unwrap_or_else(|e| panic!("search_paginated_in failed for {}: {e}", spec.table));
            assert!(search.items.is_empty());
            let search_c = search_paginated_in(
                &pool,
                spec,
                "u1",
                "hello",
                Pagination::new(Some(10), Some("0:x".to_string())),
                empty_stub,
                |it| &it.meta,
            )
            .await
            .unwrap_or_else(|e| panic!("search_paginated_in cursor failed for {}: {e}", spec.table));
            assert!(search_c.items.is_empty());
            delete_from(&pool, spec, "u1", "missing")
                .await
                .unwrap_or_else(|e| panic!("delete_from failed for {}: {e}", spec.table));
        }
    }

    #[tokio::test]
    async fn helpers_enforce_pagination_fts_and_tenant_isolation() {
        let pool = memory_pool();
        pool.get()
            .expect("conn")
            .execute_batch(
                "CREATE TABLE test_vault (
                    id TEXT PRIMARY KEY,
                    user_id TEXT NOT NULL,
                    title TEXT NOT NULL,
                    tags TEXT NOT NULL,
                    color_name TEXT,
                    color_hex TEXT,
                    is_favorite INTEGER NOT NULL DEFAULT 0,
                    trash_status TEXT NOT NULL DEFAULT 'Active',
                    created_at INTEGER NOT NULL DEFAULT 0,
                    updated_at INTEGER NOT NULL DEFAULT 0,
                    position REAL NOT NULL
                 );
                 CREATE VIRTUAL TABLE test_vault_fts USING fts5(title, content='test_vault', content_rowid='rowid');
                 INSERT INTO test_vault (id, user_id, title, tags, is_favorite, trash_status, created_at, updated_at, position) VALUES
                    ('00000000-0000-0000-0000-000000000001', 'u1', 'alpha note', '[]', 0, 'Active', 1, 1, 100.0),
                    ('00000000-0000-0000-0000-000000000002', 'u1', 'alpha second', '[]', 0, 'Active', 2, 2, 200.0),
                    ('00000000-0000-0000-0000-000000000003', 'u1', 'beta item', '[]', 0, 'Active', 3, 3, 300.0),
                    ('00000000-0000-0000-0000-000000000004', 'u2', 'alpha foreign', '[]', 0, 'Active', 4, 4, 50.0);
                 INSERT INTO test_vault_fts(test_vault_fts) VALUES('rebuild');",
            )
            .expect("seed schema");

        let id1 = "00000000-0000-0000-0000-000000000001";
        let id2 = "00000000-0000-0000-0000-000000000002";
        let id3 = "00000000-0000-0000-0000-000000000003";

        assert!(find_by_id_in(&pool, TEST_TABLE, "u1", id1, parse_stub).await.unwrap().is_some());
        assert!(find_by_id_in(&pool, TEST_TABLE, "u2", id1, parse_stub).await.unwrap().is_none());

        let p1 = list_paginated_in(&pool, TEST_TABLE, "u1", Pagination::new(Some(2), None), parse_stub, |it| &it.meta)
            .await
            .unwrap();
        assert_eq!(p1.items.iter().map(|i| i.meta.id.to_string()).collect::<Vec<_>>(), vec![id1, id2]);
        assert!(p1.next_cursor.is_some());

        let p2 = list_paginated_in(&pool, TEST_TABLE, "u1", Pagination::new(Some(2), p1.next_cursor), parse_stub, |it| &it.meta)
            .await
            .unwrap();
        assert_eq!(p2.items.iter().map(|i| i.meta.id.to_string()).collect::<Vec<_>>(), vec![id3]);
        assert!(p2.next_cursor.is_none());

        assert!(matches!(
            list_paginated_in(&pool, TEST_TABLE, "u1", Pagination::new(Some(2), Some("invalid".to_string())), parse_stub, |it| &it.meta).await,
            Err(CoreError::Validation(_))
        ));

        let s1 = search_paginated_in(&pool, TEST_TABLE, "u1", "alp", Pagination::new(Some(1), None), parse_stub, |it| &it.meta)
            .await
            .unwrap();
        assert_eq!(s1.items.iter().map(|i| i.meta.id.to_string()).collect::<Vec<_>>(), vec![id1]);
        let s2 = search_paginated_in(&pool, TEST_TABLE, "u1", "alp", Pagination::new(Some(1), s1.next_cursor), parse_stub, |it| &it.meta)
            .await
            .unwrap();
        assert_eq!(s2.items.iter().map(|i| i.meta.id.to_string()).collect::<Vec<_>>(), vec![id2]);
        assert!(s2.next_cursor.is_none());

        let empty = search_paginated_in(&pool, TEST_TABLE, "u1", "!!!", Pagination::new(Some(5), None), parse_stub, |it| &it.meta)
            .await
            .unwrap();
        assert!(empty.items.is_empty() && empty.next_cursor.is_none());

        assert!(matches!(
            search_paginated_in(&pool, TEST_TABLE, "u1", "alp", Pagination::new(Some(1), Some("bad".to_string())), parse_stub, |it| &it.meta).await,
            Err(CoreError::Validation(_))
        ));

        delete_from(&pool, TEST_TABLE, "u2", id1).await.unwrap();
        assert!(find_by_id_in(&pool, TEST_TABLE, "u1", id1, parse_stub).await.unwrap().is_some());
        delete_from(&pool, TEST_TABLE, "u1", id1).await.unwrap();
        assert!(find_by_id_in(&pool, TEST_TABLE, "u1", id1, parse_stub).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn position_helpers_reorder_and_enforce_tenant_isolation() {
        let pool = memory_pool();
        crate::migrations::run_migrations(&pool).expect("migrations succeed");
        let n1 = uuid::Uuid::new_v4();
        let n2 = uuid::Uuid::new_v4();
        let foreign = uuid::Uuid::new_v4();
        {
            let conn = pool.get().expect("conn");
            conn.execute(
                "INSERT INTO users (id, username, password_hash, created_at, updated_at) VALUES ('u1', 'alice', 'h1', 1, 1), ('u2', 'bob', 'h2', 1, 1)",
                [],
            )
            .expect("users");
            conn.execute(
                "INSERT INTO notes (id, user_id, title, content, is_pinned, tags, is_favorite, trash_status, created_at, updated_at, position)
                 VALUES (?1, 'u1', 'first', '', 0, '[]', 0, 'Active', 1, 1, 1000.0),
                        (?2, 'u1', 'second', '', 0, '[]', 0, 'Active', 2, 2, 2000.0),
                        (?3, 'u2', 'foreign', '', 0, '[]', 0, 'Active', 3, 3, 1000.0)",
                params![n1.to_string(), n2.to_string(), foreign.to_string()],
            )
            .expect("seed notes");
        }
        let repo = super::super::notes::NoteRepository::new(pool.clone());
        let p1 = repo.get_next_position("u1").await.expect("next pos 1");
        let p2 = repo.get_next_position("u1").await.expect("next pos 2");
        assert!(p2 > p1);

        // Empty update is a no-op
        repo.update_positions("u1", &[]).await.expect("empty update");
        // Move n2 ahead of n1; attempting to move bob's note must have no effect
        repo.update_positions("u1", &[(n2, 10.0), (foreign, 9999.0)])
            .await
            .expect("update positions");

        let conn = pool.get().expect("conn");
        let n2_pos: f64 = conn
            .query_row("SELECT position FROM notes WHERE id = ?1", params![n2.to_string()], |r| r.get(0))
            .expect("n2 pos");
        let foreign_pos: f64 = conn
            .query_row("SELECT position FROM notes WHERE id = ?1", params![foreign.to_string()], |r| r.get(0))
            .expect("foreign pos");
        assert_eq!(n2_pos, 10.0);
        assert_eq!(foreign_pos, 1000.0);
    }
}
