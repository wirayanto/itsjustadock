//! Comment-preserving `toml_edit` document editor and structural patcher
//! (`TECHNICAL_DESIGN.md` Section 7.3).

use std::path::Path;

use serde::Serialize;
use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, Table, Value};

use crate::error::{ConfigError, ConfigResult};

/// Ergonomic wrapper over [`toml_edit::DocumentMut`] for surgical dotted-path
/// mutations that preserve `# comments`, blank lines, and key ordering.
#[derive(Debug, Clone)]
pub struct TomlDocumentEditor {
    doc: DocumentMut,
}

impl TomlDocumentEditor {
    /// Parses an existing TOML string into a comment-preserving editor.
    pub fn parse(path: &Path, source: &str) -> ConfigResult<Self> {
        let doc = source
            .parse::<DocumentMut>()
            .map_err(|err| ConfigError::from_toml_edit(path, source, &err))?;
        Ok(Self { doc })
    }

    /// Creates an empty TOML document editor.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            doc: DocumentMut::new(),
        }
    }

    /// Sets a string value at `key_path` (creating intermediate tables as needed)
    /// while preserving any existing inline `# comment` decor on that key.
    pub fn set_string(&mut self, key_path: &[&str], value: &str) -> ConfigResult<()> {
        self.set_value(key_path, Value::from(value))
    }

    /// Sets a boolean value at `key_path` while preserving inline `# comments`.
    pub fn set_bool(&mut self, key_path: &[&str], value: bool) -> ConfigResult<()> {
        self.set_value(key_path, Value::from(value))
    }

    /// Sets an integer value at `key_path` while preserving inline `# comments`.
    pub fn set_int(&mut self, key_path: &[&str], value: i64) -> ConfigResult<()> {
        self.set_value(key_path, Value::from(value))
    }

    /// Sets a floating-point value at `key_path` while preserving inline `# comments`.
    pub fn set_float(&mut self, key_path: &[&str], value: f64) -> ConfigResult<()> {
        if !value.is_finite() {
            return Err(ConfigError::Validation {
                field: "toml_float",
                reason: format!("cannot persist non-finite float `{value}`"),
            });
        }
        self.set_value(key_path, Value::from(value))
    }

    /// Sets a string array at `key_path` while preserving inline `# comments`.
    pub fn set_string_array(&mut self, key_path: &[&str], values: &[String]) -> ConfigResult<()> {
        let mut array = Array::new();
        for item in values {
            array.push(item.as_str());
        }
        self.set_value(key_path, Value::Array(array))
    }

    /// Sets an arbitrary [`toml_edit::Value`] at `key_path`, preserving existing
    /// value decor (such as inline `# comments`).
    pub fn set_value(&mut self, key_path: &[&str], mut value: Value) -> ConfigResult<()> {
        let Some((last_key, table_path)) = key_path.split_last() else {
            return Err(ConfigError::Validation {
                field: "key_path",
                reason: "TOML key_path must contain at least one segment".to_owned(),
            });
        };

        let table = navigate_or_create_table(self.doc.as_table_mut(), table_path)?;
        if let Some(existing) = table.get(last_key).and_then(Item::as_value) {
            if values_semantically_equal(existing, &value) {
                return Ok(());
            }
            *value.decor_mut() = existing.decor().clone();
        }
        table.insert(last_key, Item::Value(value));
        Ok(())
    }

    /// Removes the key at `key_path`, returning `true` if an entry existed.
    pub fn remove_key(&mut self, key_path: &[&str]) -> bool {
        let Some((last_key, table_path)) = key_path.split_last() else {
            return false;
        };
        let mut current = self.doc.as_table_mut();
        for segment in table_path {
            let Some(next) = current.get_mut(segment).and_then(Item::as_table_mut) else {
                return false;
            };
            current = next;
        }
        current.remove(last_key).is_some()
    }

    /// Merges a strongly-typed serializable config struct into this document,
    /// updating changed leaf values in-place while preserving user `# comments`,
    /// key ordering, and whitespace on untouched entries.
    pub fn merge_struct<T: Serialize>(&mut self, path: &Path, value: &T) -> ConfigResult<()> {
        let serialized =
            toml::to_string_pretty(value).map_err(|err| ConfigError::TomlSerialize {
                path: path.to_path_buf(),
                message: err.to_string(),
            })?;
        let fresh_doc = serialized
            .parse::<DocumentMut>()
            .map_err(|err| ConfigError::from_toml_edit(path, &serialized, &err))?;
        merge_table_preserving_comments(self.doc.as_table_mut(), fresh_doc.as_table());
        Ok(())
    }

    /// Renders the edited TOML document back to a UTF-8 string.
    #[must_use]
    pub fn render(&self) -> String {
        self.doc.to_string()
    }

    /// Exposes the underlying [`toml_edit::DocumentMut`] for advanced callers.
    #[must_use]
    pub fn as_document(&self) -> &DocumentMut {
        &self.doc
    }
}

/// Renders `value` to TOML while preserving `# comments` and formatting from
/// `existing_source` whenever `existing_source` is present and valid TOML.
pub fn render_struct_preserving_comments<T: Serialize>(
    path: &Path,
    existing_source: Option<&str>,
    value: &T,
) -> ConfigResult<String> {
    if let Some(source) = existing_source
        && let Ok(mut editor) = TomlDocumentEditor::parse(path, source)
    {
        editor.merge_struct(path, value)?;
        return Ok(editor.render());
    }

    toml::to_string_pretty(value).map_err(|err| ConfigError::TomlSerialize {
        path: path.to_path_buf(),
        message: err.to_string(),
    })
}

fn navigate_or_create_table<'a>(
    root: &'a mut Table,
    table_path: &[&str],
) -> ConfigResult<&'a mut Table> {
    let mut current = root;
    for segment in table_path {
        if !current.contains_key(segment) {
            let mut tbl = Table::new();
            tbl.set_implicit(false);
            current.insert(segment, Item::Table(tbl));
        }
        let item = current.get_mut(segment);
        match item {
            Some(Item::Table(tbl)) => {
                current = tbl;
            }
            _ => {
                return Err(ConfigError::Validation {
                    field: "key_path",
                    reason: format!("TOML segment `{segment}` exists and is not a table"),
                });
            }
        }
    }
    Ok(current)
}

fn merge_table_preserving_comments(target: &mut Table, source: &Table) {
    // 1. Remove keys no longer present in the target schema snapshot.
    let stale_keys: Vec<String> = target
        .iter()
        .filter(|(k, _)| !source.contains_key(k))
        .map(|(k, _)| k.to_owned())
        .collect();
    for key in stale_keys {
        target.remove(&key);
    }

    // 2. Update existing keys in-place (preserving decor/comments) or insert new keys.
    for (key, source_item) in source.iter() {
        match (target.get_mut(key), source_item) {
            (Some(Item::Value(target_val)), Item::Value(source_val)) => {
                if !values_semantically_equal(target_val, source_val) {
                    let preserved_decor = target_val.decor().clone();
                    let mut replacement = source_val.clone();
                    *replacement.decor_mut() = preserved_decor;
                    *target_val = replacement;
                }
            }
            (Some(Item::Table(target_tbl)), Item::Table(source_tbl)) => {
                merge_table_preserving_comments(target_tbl, source_tbl);
            }
            (Some(Item::ArrayOfTables(target_arr)), Item::ArrayOfTables(source_arr)) => {
                merge_array_of_tables_preserving_comments(target_arr, source_arr);
            }
            (Some(existing_slot), new_item) => {
                *existing_slot = new_item.clone();
            }
            (None, new_item) => {
                target.insert(key, new_item.clone());
            }
        }
    }
}

fn merge_array_of_tables_preserving_comments(target: &mut ArrayOfTables, source: &ArrayOfTables) {
    let common_len = target.len().min(source.len());
    for idx in 0..common_len {
        if let (Some(target_tbl), Some(source_tbl)) = (target.get_mut(idx), source.get(idx)) {
            merge_table_preserving_comments(target_tbl, source_tbl);
        }
    }
    while target.len() > source.len() {
        let last = target.len() - 1;
        target.remove(last);
    }
    for idx in common_len..source.len() {
        if let Some(source_tbl) = source.get(idx) {
            target.push(source_tbl.clone());
        }
    }
}

fn values_semantically_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::String(x), Value::String(y)) => x.value() == y.value(),
        (Value::Integer(x), Value::Integer(y)) => x.value() == y.value(),
        (Value::Float(x), Value::Float(y)) => x.value().to_bits() == y.value().to_bits(),
        (Value::Boolean(x), Value::Boolean(y)) => x.value() == y.value(),
        (Value::Datetime(x), Value::Datetime(y)) => x.value() == y.value(),
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len()
                && x.iter()
                    .zip(y.iter())
                    .all(|(lhs, rhs)| values_semantically_equal(lhs, rhs))
        }
        (Value::InlineTable(x), Value::InlineTable(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(k, v)| y.get(k).is_some_and(|yv| values_semantically_equal(v, yv)))
        }
        _ => false,
    }
}
