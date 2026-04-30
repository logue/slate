//! Shared data types for Tauri commands.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Translation status of an item.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TranslationStatus {
    Unprocessed = 0,
    Translated = 1,
    Skip = 2,
    Review = 3,
}

impl From<i32> for TranslationStatus {
    fn from(v: i32) -> Self {
        match v {
            1 => TranslationStatus::Translated,
            2 => TranslationStatus::Skip,
            3 => TranslationStatus::Review,
            _ => TranslationStatus::Unprocessed,
        }
    }
}

impl From<TranslationStatus> for i32 {
    fn from(s: TranslationStatus) -> Self {
        s as i32
    }
}

/// A single translatable item stored in the SQLite DB.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslationItem {
    pub id: i64,
    pub file_path: String,
    pub element_name: String,
    pub en_text: Option<String>,
    pub target_text: Option<String>,
    pub status: i32,
    pub is_layout_locked: bool,
    pub raw_xml_segment: Option<String>,
    pub xpath: Option<String>,
    pub line_number: Option<i64>,
}

/// Filter criteria for `get_items`.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ItemFilter {
    pub file_path: Option<String>,
    pub status: Option<i32>,
    pub search: Option<String>,
    pub page: Option<i64>,
    pub per_page: Option<i64>,
}

/// Returned by `open_workspace`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceInfo {
    pub path: String,
    pub item_count: i64,
}

/// Returned by `import_directory`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportSummary {
    pub files_scanned: usize,
    pub items_imported: usize,
    pub items_skipped: usize,
}

/// Returned by `export_translations`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportSummary {
    pub files_written: usize,
    pub items_exported: usize,
}

/// Returned by `get_raw_xml`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RawXmlContext {
    pub xml: String,
    pub line_number: i64,
}

/// YAML master dictionary.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct YamlDict {
    #[serde(default)]
    pub global_replacements: HashMap<String, String>,
    #[serde(default)]
    pub file_exceptions: HashMap<String, FileException>,
}

/// Summary of a single file in the workspace, returned by `get_file_list`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileListItem {
    pub file_path: String,
    pub total: i64,
    pub translated: i64,
    pub unprocessed: i64,
}

/// Per-file exception settings in the YAML dictionary.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FileException {
    #[serde(default)]
    pub layout_locked: bool,
    #[serde(default)]
    pub skip: bool,
}
