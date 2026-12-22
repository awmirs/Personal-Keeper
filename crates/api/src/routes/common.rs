use actix_web::HttpResponse;
use domain::traits::repository::{Pagination, Repository};
use serde::Serialize;

use crate::error::ApiError;
use crate::routes::dto::{ListQuery, ReorderRequest};

pub fn now_unix_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub async fn list_or_search<T>(
    repo: &dyn Repository<T>,
    user_id: &str,
    search: Option<&str>,
    limit: Option<u32>,
    cursor: Option<String>,
) -> Result<HttpResponse, ApiError>
where
    T: Serialize + Send + Sync + 'static,
{
    let pagination = Pagination::new(limit, cursor);
    let page = if let Some(q) = search {
        repo.search_paginated(user_id, q, pagination).await?
    } else {
        repo.find_all_paginated(user_id, pagination).await?
    };
    Ok(HttpResponse::Ok().json(page))
}

pub async fn list_page<T>(
    repo: &dyn Repository<T>,
    user_id: &str,
    query: &ListQuery,
) -> Result<HttpResponse, ApiError>
where
    T: Serialize + Send + Sync + 'static,
{
    list_or_search(repo, user_id, None, query.limit, query.cursor.clone()).await
}

pub async fn delete_item<T>(
    repo: &dyn Repository<T>,
    user_id: &str,
    id: &str,
) -> Result<HttpResponse, ApiError>
where
    T: Send + Sync + 'static,
{
    repo.delete(user_id, id).await?;
    Ok(HttpResponse::NoContent().finish())
}

pub async fn reorder_items<T>(
    repo: &dyn Repository<T>,
    user_id: &str,
    body: &ReorderRequest,
) -> Result<HttpResponse, ApiError>
where
    T: Send + Sync + 'static,
{
    let positions: Vec<(uuid::Uuid, f64)> = body
        .positions
        .iter()
        .filter_map(|entry| uuid::Uuid::parse_str(&entry.id).ok().map(|id| (id, entry.position)))
        .collect();
    repo.update_positions(user_id, &positions).await?;
    Ok(HttpResponse::Ok().json(serde_json::json!({ "status": "ok" })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routes::dto::PositionEntry;
    use crate::routes::import_common::{run_bulk_import, ImportSpec, ImportStrategy};
    use actix_web::http::StatusCode;
    use async_trait::async_trait;
    use domain::error::CoreError;
    use domain::models::common::ItemMetadata;
    use domain::traits::repository::Page;
    use serde::Deserialize;
    use std::sync::Mutex;

    #[derive(Clone, Debug, Serialize, Deserialize)]
    struct MockItem {
        #[serde(flatten)]
        meta: ItemMetadata,
        title: String,
    }

    #[derive(Default)]
    struct MockState {
        items: Vec<MockItem>,
        next_pos: f64,
        last_search: Option<String>,
        last_positions: Vec<(uuid::Uuid, f64)>,
        fail_save_title: Option<String>,
    }

    struct MockRepo(Mutex<MockState>);

    impl MockRepo {
        fn new() -> Self {
            Self(Mutex::new(MockState {
                next_pos: 1000.0,
                ..Default::default()
            }))
        }
    }

    #[async_trait]
    impl Repository<MockItem> for MockRepo {
        async fn save(&self, _user_id: &str, item: &MockItem) -> Result<(), CoreError> {
            let mut st = self.0.lock().unwrap();
            if st.fail_save_title.as_deref() == Some(item.title.as_str()) {
                return Err(CoreError::Storage("boom".to_string()));
            }
            if let Some(pos) = st.items.iter().position(|x| x.meta.id == item.meta.id) {
                st.items[pos] = item.clone();
            } else {
                st.items.push(item.clone());
            }
            Ok(())
        }

        async fn find_by_id(&self, _user_id: &str, id: &str) -> Result<Option<MockItem>, CoreError> {
            let st = self.0.lock().unwrap();
            Ok(st.items.iter().find(|x| x.meta.id.to_string() == id).cloned())
        }

        async fn delete(&self, _user_id: &str, id: &str) -> Result<(), CoreError> {
            let mut st = self.0.lock().unwrap();
            st.items.retain(|x| x.meta.id.to_string() != id);
            Ok(())
        }

        async fn find_all_paginated(
            &self,
            _user_id: &str,
            pagination: Pagination,
        ) -> Result<Page<MockItem>, CoreError> {
            let st = self.0.lock().unwrap();
            let items = st.items.iter().take(pagination.limit as usize).cloned().collect();
            Ok(Page {
                items,
                next_cursor: None,
            })
        }

        async fn search_paginated(
            &self,
            _user_id: &str,
            query: &str,
            _pagination: Pagination,
        ) -> Result<Page<MockItem>, CoreError> {
            let mut st = self.0.lock().unwrap();
            st.last_search = Some(query.to_string());
            let items = st
                .items
                .iter()
                .filter(|x| x.title.contains(query))
                .cloned()
                .collect();
            Ok(Page {
                items,
                next_cursor: None,
            })
        }

        async fn get_next_position(&self, _user_id: &str) -> Result<f64, CoreError> {
            let mut st = self.0.lock().unwrap();
            let p = st.next_pos;
            st.next_pos += 1000.0;
            Ok(p)
        }

        async fn update_positions(
            &self,
            _user_id: &str,
            positions: &[(uuid::Uuid, f64)],
        ) -> Result<(), CoreError> {
            let mut st = self.0.lock().unwrap();
            st.last_positions = positions.to_vec();
            Ok(())
        }
    }

    const MOCK_SPEC: ImportSpec = ImportSpec {
        string_defaults: &["title"],
        bool_fields: &[],
        string_list_fields: &[],
        has_due_date: false,
        has_binary_fields: false,
    };

    #[actix_web::test]
    async fn shared_list_delete_reorder_and_timestamp_work() {
        assert!(now_unix_secs() > 0);
        let repo = MockRepo::new();
        let id = uuid::Uuid::new_v4();
        repo.save(
            "u1",
            &MockItem {
                meta: ItemMetadata {
                    id,
                    ..Default::default()
                },
                title: "hello world".to_string(),
            },
        )
        .await
        .unwrap();

        let resp_list = list_page(
            &repo,
            "u1",
            &ListQuery {
                limit: Some(10),
                cursor: None,
            },
        )
        .await
        .unwrap();
        assert_eq!(resp_list.status(), StatusCode::OK);
        assert!(repo.0.lock().unwrap().last_search.is_none());

        let resp_search = list_or_search(&repo, "u1", Some("hello"), Some(10), None)
            .await
            .unwrap();
        assert_eq!(resp_search.status(), StatusCode::OK);
        assert_eq!(repo.0.lock().unwrap().last_search.as_deref(), Some("hello"));

        let resp_reorder = reorder_items(
            &repo,
            "u1",
            &ReorderRequest {
                positions: vec![
                    PositionEntry {
                        id: id.to_string(),
                        position: 42.0,
                    },
                    PositionEntry {
                        id: "not-a-uuid".to_string(),
                        position: 99.0,
                    },
                ],
            },
        )
        .await
        .unwrap();
        assert_eq!(resp_reorder.status(), StatusCode::OK);
        assert_eq!(repo.0.lock().unwrap().last_positions, vec![(id, 42.0)]);

        let resp_del = delete_item(&repo, "u1", &id.to_string()).await.unwrap();
        assert_eq!(resp_del.status(), StatusCode::NO_CONTENT);
        assert!(repo.0.lock().unwrap().items.is_empty());
    }

    #[actix_web::test]
    async fn bulk_import_preserves_strategies_and_error_counts() {
        let repo = MockRepo::new();
        let dup_id = uuid::Uuid::new_v4();
        repo.save(
            "u1",
            &MockItem {
                meta: ItemMetadata {
                    id: dup_id,
                    ..Default::default()
                },
                title: "old".to_string(),
            },
        )
        .await
        .unwrap();
        repo.0.lock().unwrap().fail_save_title = Some("fail-save".to_string());

        let items = vec![
            serde_json::json!({ "id": dup_id.to_string(), "title": "dup-skip" }),
            serde_json::json!({ "title": "fresh" }),
            serde_json::json!({ "title": "fail-save" }),
            serde_json::json!({ "title": 12345 }),
        ];
        let resp = run_bulk_import(
            &repo,
            "u1",
            items,
            ImportStrategy::Skip,
            &MOCK_SPEC,
            |i| &i.meta,
            |i| &mut i.meta,
        )
        .await
        .unwrap();
        let body = actix_web::body::to_bytes(resp.into_body()).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["skipped"], 1);
        assert_eq!(json["created"], 1);
        assert_eq!(json["failed"], 2);
        assert_eq!(json["replaced"], 0);

        let resp_rep = run_bulk_import(
            &repo,
            "u1",
            vec![serde_json::json!({ "id": dup_id.to_string(), "title": "new" })],
            ImportStrategy::Replace,
            &MOCK_SPEC,
            |i| &i.meta,
            |i| &mut i.meta,
        )
        .await
        .unwrap();
        let body_rep = actix_web::body::to_bytes(resp_rep.into_body()).await.unwrap();
        let json_rep: serde_json::Value = serde_json::from_slice(&body_rep).unwrap();
        assert_eq!(json_rep["replaced"], 1);
        assert_eq!(
            repo.find_by_id("u1", &dup_id.to_string())
                .await
                .unwrap()
                .unwrap()
                .title,
            "new"
        );

        let resp_copy = run_bulk_import(
            &repo,
            "u1",
            vec![serde_json::json!({ "id": dup_id.to_string(), "title": "copied" })],
            ImportStrategy::Copy,
            &MOCK_SPEC,
            |i| &i.meta,
            |i| &mut i.meta,
        )
        .await
        .unwrap();
        let body_copy = actix_web::body::to_bytes(resp_copy.into_body()).await.unwrap();
        let json_copy: serde_json::Value = serde_json::from_slice(&body_copy).unwrap();
        assert_eq!(json_copy["created"], 1);
        assert_eq!(repo.0.lock().unwrap().items.len(), 3);
    }
}
