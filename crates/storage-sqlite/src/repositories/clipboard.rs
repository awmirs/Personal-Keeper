use async_trait::async_trait;
use domain::error::CoreError;
use domain::models::clipboard::ClipboardItem;
use domain::traits::repository::{Pagination, Page, Repository};
use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use rusqlite::params;
use std::sync::Arc;

pub struct ClipboardRepository {
    pool: Arc<Pool<SqliteConnectionManager>>,
}

impl ClipboardRepository {
    pub fn new(pool: Arc<Pool<SqliteConnectionManager>>) -> Self {
        Self { pool }
    }
    crate::repositories::helpers::impl_position_helpers!("clipboard_items");
}

use super::helpers::{
    delete_from, find_by_id_in, list_paginated_in, parse_item_metadata, search_paginated_in,
    VaultTable,
};

pub(crate) const TABLE: VaultTable = VaultTable {
    table: "clipboard_items",
    fts_table: "clipboard_fts",
    columns: "id, content, persist_to_disk, tags, color_name, color_hex, is_favorite, trash_status, created_at, updated_at, position",
};

fn row_to_clipboard(row: &rusqlite::Row) -> Result<ClipboardItem, rusqlite::Error> {
    let content: String = row.get(1)?;
    let persist_to_disk: bool = row.get::<_, i32>(2)? != 0;

    let meta = parse_item_metadata(row, 3)?;   // tags column is 3

    Ok(ClipboardItem {
        meta,
        content,
        persist_to_disk,
    })
}

#[async_trait]
impl Repository<ClipboardItem> for ClipboardRepository {
    async fn save(&self, user_id: &str, item: &ClipboardItem) -> Result<(), CoreError> {
        let pool = Arc::clone(&self.pool);
        let item = item.clone();
        let user_id = user_id.to_string();
        tokio::task::spawn_blocking(move || -> Result<(), CoreError> {
            let conn = pool.get().map_err(|e| CoreError::Storage(e.to_string()))?;
            // V10 history triggers need UPDATE to fire on edits. INSERT OR
            // REPLACE deletes + reinserts, mislabelling every edit as
            // deleted + created in item_versions. ON CONFLICT DO UPDATE fires
            // the AFTER UPDATE OF trigger with the correct `updated` operation.
            conn.execute(
                "INSERT INTO clipboard_items
                 (id, user_id, content, persist_to_disk, tags, color_name, color_hex, is_favorite, trash_status, created_at, updated_at, position)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                 ON CONFLICT(id) DO UPDATE SET
                     user_id = excluded.user_id,
                     content = excluded.content,
                     persist_to_disk = excluded.persist_to_disk,
                     tags = excluded.tags,
                     color_name = excluded.color_name,
                     color_hex = excluded.color_hex,
                     is_favorite = excluded.is_favorite,
                     trash_status = excluded.trash_status,
                     created_at = excluded.created_at,
                     updated_at = excluded.updated_at,
                     position = excluded.position",
                params![
                    item.meta.id.to_string(),
                    user_id,
                    item.content,
                    item.persist_to_disk as i32,
                    serde_json::to_string(&item.meta.tags).unwrap_or_default(),
                    item.meta.color.as_ref().map(|c| &c.name),
                    item.meta.color.as_ref().map(|c| &c.hex),
                    item.meta.is_favorite as i32,
                    format!("{:?}", item.meta.trash_status),
                    item.meta.created_at,
                    item.meta.updated_at,
                    item.meta.position,
                ],
            )
                .map_err(|e| CoreError::Storage(e.to_string()))?;
            Ok(())
        })
            .await
            .map_err(|e| CoreError::Internal(e.to_string()))?
    }

    async fn find_by_id(&self, user_id: &str, id: &str) -> Result<Option<ClipboardItem>, CoreError> {
        find_by_id_in(&self.pool, TABLE, user_id, id, row_to_clipboard).await
    }

    async fn find_all_paginated(
        &self,
        user_id: &str,
        pagination: Pagination,
    ) -> Result<Page<ClipboardItem>, CoreError> {
        list_paginated_in(&self.pool, TABLE, user_id, pagination, row_to_clipboard, |it| &it.meta).await
    }

    async fn delete(&self, user_id: &str, id: &str) -> Result<(), CoreError> {
        delete_from(&self.pool, TABLE, user_id, id).await
    }

    async fn search_paginated(
        &self,
        user_id: &str,
        query: &str,
        pagination: Pagination,
    ) -> Result<Page<ClipboardItem>, CoreError> {
        search_paginated_in(
            &self.pool,
            TABLE,
            user_id,
            query,
            pagination,
            row_to_clipboard,
            |it| &it.meta,
        )
        .await
    }

    async fn get_next_position(&self, user_id: &str) -> Result<f64, CoreError> {
        ClipboardRepository::get_next_position(self, user_id).await
    }

    async fn update_positions(
        &self,
        user_id: &str,
        positions: &[(uuid::Uuid, f64)],
    ) -> Result<(), CoreError> {
        ClipboardRepository::update_positions(self, user_id, positions).await
    }
}
