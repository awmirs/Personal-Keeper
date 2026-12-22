// crates/api/src/routes/import_common.rs
// Shared helpers used by every vault's bulk /import endpoint: the
// ImportStrategy / ImportSummary DTOs and the per-item normalizer that
// repairs partially-sourced data (hand-written CSV rows, JSON-text arrays,
// string booleans, blank timestamps, and so on) so that any exported item
// can be round-tripped back through the create path.

use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "swagger", derive(utoipa::ToSchema))]
#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ImportStrategy {
    Skip,
    Replace,
    Copy,
}

#[cfg_attr(feature = "swagger", derive(utoipa::ToSchema))]
#[derive(Serialize)]
pub struct ImportSummary {
    pub created: usize,
    pub replaced: usize,
    pub skipped: usize,
    pub failed: usize,
    pub errors: Vec<String>,
}

impl ImportSummary {
    pub fn new() -> Self {
        Self {
            created: 0,
            replaced: 0,
            skipped: 0,
            failed: 0,
            errors: Vec::new(),
        }
    }
}

impl Default for ImportSummary {
    fn default() -> Self {
        Self::new()
    }
}

/// Per-vault configuration for `fill_import_defaults`. Everything not
/// listed here (`id`, `created_at`, `updated_at`, `trash_status`,
/// `position`, `tags`, `color`, `is_favorite`) is handled identically for
/// all vaults by the shared normalizer.
pub struct ImportSpec {
    /// String fields that default to "" when missing.
    pub string_defaults: &'static [&'static str],
    /// Boolean fields that default to `false` when missing and are coerced
    /// from the usual "true"/"1"/"yes" spellings. The `bool` is the default
    /// used when the field is absent.
    pub bool_fields: &'static [(&'static str, bool)],
    /// Fields holding a list of plain strings (contacts' phones/emails/
    /// addresses); arrays, JSON text and comma-separated strings are all
    /// normalized.
    pub string_list_fields: &'static [&'static str],
    /// When true, `due_date` is normalized to `Option<i64>`.
    pub has_due_date: bool,
    /// When true, `favicon` and `thumbnail` binary blobs are normalized.
    pub has_binary_fields: bool,
}

/// Normalizes a raw imported item so it always deserializes into the vault
/// model: fills server-side defaults for missing metadata and repairs
/// partially-sourced values — blank, non-string or invalid ids; string
/// booleans; comma-separated or JSON-text tags; blank or unparsable
/// timestamps, positions and colours; and other hand-written-file quirks.
fn ensure_valid_id(map: &mut serde_json::Map<String, serde_json::Value>) {
    let id_valid = match map.get("id") {
        Some(serde_json::Value::String(s)) => uuid::Uuid::parse_str(s.trim()).is_ok(),
        _ => false,
    };
    if !id_valid {
        map.insert(
            "id".to_string(),
            serde_json::json!(uuid::Uuid::now_v7().to_string()),
        );
    }
}

fn parse_position(raw: Option<serde_json::Value>, next_pos: &mut f64) -> f64 {
    let parsed = match raw {
        Some(serde_json::Value::Number(n)) => n.as_f64(),
        Some(serde_json::Value::String(s)) => s.trim().parse::<f64>().ok(),
        _ => None,
    };
    match parsed {
        Some(position) => position,
        None => {
            let position = *next_pos;
            *next_pos += 1.0;
            position
        }
    }
}

fn normalize_binary_field(raw: serde_json::Value) -> serde_json::Value {
    match raw {
        serde_json::Value::Array(_) => raw,
        serde_json::Value::String(text) => {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                serde_json::Value::Null
            } else {
                serde_json::from_str::<serde_json::Value>(trimmed)
                    .ok()
                    .filter(|parsed| parsed.is_array())
                    .unwrap_or(serde_json::Value::Null)
            }
        }
        _ => serde_json::Value::Null,
    }
}

fn normalize_metadata_fields(
    map: &mut serde_json::Map<String, serde_json::Value>,
    now: i64,
    next_pos: &mut f64,
) {
    ensure_valid_id(map);

    let created_raw = map.remove("created_at").unwrap_or(serde_json::json!(now));
    map.insert(
        "created_at".to_string(),
        serde_json::json!(coerce_epoch(created_raw, now)),
    );
    let updated_raw = map.remove("updated_at").unwrap_or(serde_json::json!(now));
    map.insert(
        "updated_at".to_string(),
        serde_json::json!(coerce_epoch(updated_raw, now)),
    );

    let trash_raw = map
        .remove("trash_status")
        .unwrap_or(serde_json::json!("Active"));
    let trash_status = match trash_raw {
        serde_json::Value::String(s) if !s.trim().is_empty() => serde_json::json!(s.trim()),
        _ => serde_json::json!("Active"),
    };
    map.insert("trash_status".to_string(), trash_status);

    let fav_raw = map
        .remove("is_favorite")
        .unwrap_or(serde_json::json!(false));
    map.insert(
        "is_favorite".to_string(),
        serde_json::json!(coerce_bool(fav_raw).unwrap_or(false)),
    );

    let position = parse_position(map.remove("position"), next_pos);
    map.insert("position".to_string(), serde_json::json!(position));

    let tags = map.remove("tags").unwrap_or(serde_json::json!([]));
    map.insert("tags".to_string(), normalize_tag_list(tags));

    let color = map.remove("color").unwrap_or(serde_json::Value::Null);
    map.insert("color".to_string(), normalize_color(color));
}

fn normalize_spec_fields(
    map: &mut serde_json::Map<String, serde_json::Value>,
    spec: &ImportSpec,
) {
    for key in spec.string_defaults {
        map.entry((*key).to_string())
            .or_insert_with(|| serde_json::json!(""));
    }
    for &(key, default) in spec.bool_fields {
        let raw = map
            .remove(key)
            .unwrap_or_else(|| serde_json::json!(default));
        map.insert(
            key.to_string(),
            serde_json::json!(coerce_bool(raw).unwrap_or(default)),
        );
    }
    for key in spec.string_list_fields {
        let raw = map.remove(*key).unwrap_or(serde_json::json!([]));
        map.insert((*key).to_string(), normalize_string_list(raw));
    }
    if spec.has_due_date {
        let due_raw = map.remove("due_date").unwrap_or(serde_json::Value::Null);
        map.insert(
            "due_date".to_string(),
            coerce_opt_epoch(due_raw)
                .map(|v| serde_json::json!(v))
                .unwrap_or(serde_json::Value::Null),
        );
    }
    if spec.has_binary_fields {
        for key in ["favicon", "thumbnail"] {
            let raw = map.remove(key).unwrap_or(serde_json::Value::Null);
            map.insert(key.to_string(), normalize_binary_field(raw));
        }
    }
}

pub fn fill_import_defaults(
    mut value: serde_json::Value,
    next_pos: &mut f64,
    spec: &ImportSpec,
) -> serde_json::Value {
    let now = crate::routes::common::now_unix_secs();
    if let serde_json::Value::Object(ref mut map) = value {
        normalize_metadata_fields(map, now, next_pos);
        normalize_spec_fields(map, spec);
    }
    value
}

/// Splits a bare comma-separated string into JSON string values.
pub fn split_csv_like(text: &str) -> Vec<serde_json::Value> {
    text.split(',')
        .map(|part| serde_json::json!(part.trim()))
        .collect()
}

/// Converts a raw tags value (array, JSON text, comma-separated or bare
/// string) into a list of well-formed tag objects, generating ids where
/// they are missing or invalid.
pub fn normalize_tag_list(value: serde_json::Value) -> serde_json::Value {
    let entries: Vec<serde_json::Value> = match value {
        serde_json::Value::Array(entries) => entries,
        serde_json::Value::String(text) => {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                Vec::new()
            } else {
                if trimmed.starts_with('[') {
                    if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(trimmed) {
                        if parsed.is_array() {
                            return normalize_tag_list(parsed);
                        }
                    }
                }
                split_csv_like(trimmed)
            }
        }
        _ => Vec::new(),
    };
    let tags = entries
        .into_iter()
        .filter_map(|entry| match entry {
            serde_json::Value::String(name) => {
                let name = name.trim();
                if name.is_empty() {
                    None
                } else {
                    Some(serde_json::json!({
                        "id": uuid::Uuid::now_v7().to_string(),
                        "name": name,
                    }))
                }
            }
            serde_json::Value::Object(mut obj) => {
                let name = obj
                    .get("name")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .unwrap_or("")
                    .to_string();
                if name.is_empty() {
                    None
                } else {
                    let id_valid = obj
                        .get("id")
                        .and_then(|v| v.as_str())
                        .map(|s| uuid::Uuid::parse_str(s).is_ok())
                        .unwrap_or(false);
                    if !id_valid {
                        obj.insert(
                            "id".to_string(),
                            serde_json::json!(uuid::Uuid::now_v7().to_string()),
                        );
                    }
                    obj.insert("name".to_string(), serde_json::json!(name));
                    Some(serde_json::Value::Object(obj))
                }
            }
            _ => None,
        })
        .collect::<Vec<serde_json::Value>>();
    serde_json::Value::Array(tags)
}

/// Converts a raw list value (array, JSON text, comma-separated or bare
/// string) into an array of trimmed, non-empty strings.
pub fn normalize_string_list(value: serde_json::Value) -> serde_json::Value {
    let entries: Vec<serde_json::Value> = match value {
        serde_json::Value::Array(entries) => entries,
        serde_json::Value::String(text) => {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                Vec::new()
            } else {
                if trimmed.starts_with('[') {
                    if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(trimmed) {
                        if parsed.is_array() {
                            return normalize_string_list(parsed);
                        }
                    }
                }
                split_csv_like(trimmed)
            }
        }
        other => vec![other],
    };
    let list = entries
        .into_iter()
        .filter_map(|entry| match entry {
            serde_json::Value::String(text) => {
                let text = text.trim();
                if text.is_empty() {
                    None
                } else {
                    Some(serde_json::Value::String(text.to_string()))
                }
            }
            serde_json::Value::Null => None,
            other => Some(serde_json::Value::String(other.to_string())),
        })
        .collect::<Vec<serde_json::Value>>();
    serde_json::Value::Array(list)
}

/// Coerces "true"/"false"/"1"/"0"/"" and JSON booleans/numbers to a bool.
pub fn coerce_bool(value: serde_json::Value) -> Option<bool> {
    match value {
        serde_json::Value::Bool(parsed) => Some(parsed),
        serde_json::Value::Number(n) => Some(n.as_f64().unwrap_or(0.0) != 0.0),
        serde_json::Value::String(text) => match text.trim().to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" => Some(true),
            "false" | "0" | "no" | "" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

/// Coerces a raw timestamp value (number, numeric or blank string) to
/// epoch seconds, falling back to `fallback` when unparsable.
pub fn coerce_epoch(value: serde_json::Value, fallback: i64) -> i64 {
    match value {
        serde_json::Value::Number(n) => n.as_f64().map(|f| f as i64).unwrap_or(fallback),
        serde_json::Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                fallback
            } else {
                trimmed.parse::<i64>().unwrap_or(fallback)
            }
        }
        _ => fallback,
    }
}

/// Coerces a raw optional timestamp to epoch seconds; unparsable values
/// become None instead of failing the item.
pub fn coerce_opt_epoch(value: serde_json::Value) -> Option<i64> {
    match value {
        serde_json::Value::Number(n) => n.as_f64().map(|f| f as i64),
        serde_json::Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                None
            } else {
                trimmed.parse::<i64>().ok()
            }
        }
        _ => None,
    }
}

/// Blank colours become null; bare colour names become full labels; JSON
/// text and objects are repaired into well-formed { name, hex } labels.
pub fn normalize_color(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Null => serde_json::Value::Null,
        serde_json::Value::String(text) => {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                serde_json::Value::Null
            } else if trimmed.starts_with('{') {
                normalize_color(
                    serde_json::from_str::<serde_json::Value>(trimmed)
                        .unwrap_or(serde_json::Value::Null),
                )
            } else {
                serde_json::json!({ "name": trimmed, "hex": "" })
            }
        }
        serde_json::Value::Object(obj) => {
            let name = obj
                .get("name")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .unwrap_or("");
            let hex = obj
                .get("hex")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .unwrap_or("");
            serde_json::json!({ "name": name, "hex": hex })
        }
        _ => serde_json::Value::Null,
    }
}

pub async fn run_bulk_import<T>(
    repo: &dyn domain::traits::repository::Repository<T>,
    user_id: &str,
    items: Vec<serde_json::Value>,
    strategy: ImportStrategy,
    spec: &ImportSpec,
    meta_of: fn(&T) -> &domain::models::common::ItemMetadata,
    meta_mut: fn(&mut T) -> &mut domain::models::common::ItemMetadata,
) -> Result<actix_web::HttpResponse, crate::error::ApiError>
where
    T: serde::de::DeserializeOwned + Send + Sync + 'static,
{
    let existing = repo.find_all(user_id).await?;
    let mut known_ids: std::collections::HashSet<uuid::Uuid> =
        existing.iter().map(|item| meta_of(item).id).collect();
    let mut next_pos = repo.get_next_position(user_id).await?;
    let mut summary = ImportSummary::new();

    for (index, value) in items.into_iter().enumerate() {
        let value = fill_import_defaults(value, &mut next_pos, spec);
        let mut item: T = match serde_json::from_value(value) {
            Ok(item) => item,
            Err(err) => {
                summary.failed += 1;
                summary
                    .errors
                    .push(format!("Item #{}: invalid data ({})", index + 1, err));
                continue;
            }
        };

        let exists = known_ids.contains(&meta_of(&item).id);
        if exists {
            match strategy {
                ImportStrategy::Skip => {
                    summary.skipped += 1;
                    continue;
                }
                ImportStrategy::Copy => {
                    let meta = meta_mut(&mut item);
                    meta.id = uuid::Uuid::now_v7();
                    meta.position = next_pos;
                    next_pos += 1.0;
                }
                ImportStrategy::Replace => {}
            }
        }

        if let Err(err) = repo.save(user_id, &item).await {
            summary.failed += 1;
            summary
                .errors
                .push(format!("Item #{}: storage error ({})", index + 1, err));
            continue;
        }

        if exists && strategy == ImportStrategy::Replace {
            summary.replaced += 1;
        } else {
            summary.created += 1;
        }
        known_ids.insert(meta_of(&item).id);
    }

    Ok(actix_web::HttpResponse::Ok().json(&summary))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL_SPEC: ImportSpec = ImportSpec {
        string_defaults: &["title"],
        bool_fields: &[("persist_to_disk", true)],
        string_list_fields: &["phones"],
        has_due_date: true,
        has_binary_fields: true,
    };

    #[test]
    fn fill_import_defaults_normalizes_all_field_types() {
        let mut next_pos = 100.0;
        let out = fill_import_defaults(
            serde_json::json!({
                "id": "not-a-uuid",
                "trash_status": "  ",
                "is_favorite": "yes",
                "position": "bad",
                "tags": "alpha, beta",
                "phones": "111, 222",
                "due_date": "",
                "favicon": "[1, 2, 3]",
                "thumbnail": "not-json",
                "color": ""
            }),
            &mut next_pos,
            &FULL_SPEC,
        );
        assert!(uuid::Uuid::parse_str(out["id"].as_str().unwrap()).is_ok());
        assert_eq!(out["trash_status"], "Active");
        assert_eq!(out["title"], "");
        assert_eq!(out["is_favorite"], true);
        assert_eq!(out["persist_to_disk"], true);
        assert_eq!(out["position"], 100.0);
        assert_eq!(next_pos, 101.0);
        assert_eq!(out["tags"].as_array().unwrap().len(), 2);
        assert_eq!(out["phones"], serde_json::json!(["111", "222"]));
        assert!(out["due_date"].is_null());
        assert_eq!(out["favicon"], serde_json::json!([1, 2, 3]));
        assert!(out["thumbnail"].is_null());
        assert!(out["color"].is_null());

        let valid_id = uuid::Uuid::new_v4().to_string();
        let kept = fill_import_defaults(
            serde_json::json!({
                "id": valid_id,
                "position": "42.5",
                "persist_to_disk": "false"
            }),
            &mut next_pos,
            &FULL_SPEC,
        );
        assert_eq!(kept["id"], valid_id);
        assert_eq!(kept["position"], 42.5);
        assert_eq!(next_pos, 101.0);
        assert_eq!(kept["persist_to_disk"], false);

        assert_eq!(
            fill_import_defaults(serde_json::json!("raw"), &mut next_pos, &FULL_SPEC),
            serde_json::json!("raw")
        );
    }
}
