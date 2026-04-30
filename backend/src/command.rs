//! Tauri Command Handlers — SLate XUI Localization Workbench

use std::collections::HashMap;
use std::path::Path;

use tauri::AppHandle;

use slate_lib::{AppError, DbState, LogLevel, send_log_with_handle};

use crate::exporter;
use crate::xml_parser;
use crate::yaml_dict;
use slate_lib::db;
use slate_lib::types::{
    ExportSummary, FileListItem, ImportSummary, ItemFilter, RawXmlContext, TranslationItem,
    WorkspaceInfo, YamlDict,
};

// ─── Workspace ───────────────────────────────────────────────────────────────

/// Open (or create) a workspace SQLite file.
#[tauri::command]
pub async fn open_workspace(
    path: String,
    state: tauri::State<'_, DbState>,
    app: AppHandle,
) -> Result<WorkspaceInfo, String> {
    send_log_with_handle(&app, LogLevel::Info, &format!("open_workspace: {path}"));

    // Ensure parent directory exists
    if let Some(parent) = Path::new(&path).parent() {
        std::fs::create_dir_all(parent).map_err(|e| AppError::Io(e).to_string())?;
    }

    db::open(&state, &path).map_err(|e| e.to_string())
}

/// Close the current workspace.
#[tauri::command]
pub async fn close_workspace(
    state: tauri::State<'_, DbState>,
    app: AppHandle,
) -> Result<(), String> {
    send_log_with_handle(&app, LogLevel::Info, "close_workspace");
    db::close(&state);
    Ok(())
}

// ─── Import ──────────────────────────────────────────────────────────────────

/// Scan an en directory and import all XML files into the workspace.
///
/// If `target_lang` is given (e.g. `"ja"`), existing translations are loaded
/// from the sibling `<xui_parent>/<target_lang>` directory and used to
/// pre-fill `target_text` for newly-inserted items.
#[tauri::command]
pub async fn import_directory(
    en_dir: String,
    yaml_path: Option<String>,
    target_lang: Option<String>,
    state: tauri::State<'_, DbState>,
    app: AppHandle,
) -> Result<ImportSummary, String> {
    send_log_with_handle(&app, LogLevel::Info, &format!("import_directory: {en_dir}"));

    let dir_path = Path::new(&en_dir);
    if !dir_path.is_dir() {
        return Err(format!("Not a directory: {en_dir}"));
    }

    // Load optional YAML dictionary
    let dict_opt: Option<YamlDict> = if let Some(ref p) = yaml_path {
        let p = Path::new(p);
        if p.exists() {
            Some(yaml_dict::load(p).map_err(|e| e.to_string())?)
        } else {
            None
        }
    } else {
        None
    };

    // Load existing translations from the sibling language directory if requested
    let lang_translations = if let Some(ref lang) = target_lang {
        let lang_dir = dir_path
            .parent()
            .ok_or_else(|| "Cannot determine XUI parent directory".to_string())?
            .join(lang);
        if lang_dir.is_dir() {
            send_log_with_handle(
                &app,
                LogLevel::Info,
                &format!(
                    "import_directory: loading lang={lang} from {}",
                    lang_dir.display()
                ),
            );
            Some(
                xml_parser::load_lang_translations(&lang_dir, dir_path)
                    .map_err(|e| e.to_string())?,
            )
        } else {
            send_log_with_handle(
                &app,
                LogLevel::Warn,
                &format!(
                    "import_directory: lang dir not found: {}",
                    lang_dir.display()
                ),
            );
            None
        }
    } else {
        None
    };

    let (items, files_scanned) =
        xml_parser::scan_directory(dir_path, dict_opt.as_ref(), lang_translations.as_ref())
            .map_err(|e| e.to_string())?;

    let mut summary = db::insert_items(&state, &items).map_err(|e| e.to_string())?;
    summary.files_scanned = files_scanned;

    send_log_with_handle(
        &app,
        LogLevel::Info,
        &format!(
            "import_directory done: {} files, {} imported, {} skipped",
            summary.files_scanned, summary.items_imported, summary.items_skipped
        ),
    );

    Ok(summary)
}

// ─── Query / Edit ────────────────────────────────────────────────────────────

/// Return a per-file summary (total / translated / unprocessed counts).
#[tauri::command]
pub async fn get_file_list(
    state: tauri::State<'_, DbState>,
    app: AppHandle,
) -> Result<Vec<FileListItem>, String> {
    send_log_with_handle(&app, LogLevel::Debug, "get_file_list");
    db::get_file_list(&state).map_err(|e| e.to_string())
}

/// Retrieve items matching the given filter.
#[tauri::command]
pub async fn get_items(
    filter: ItemFilter,
    state: tauri::State<'_, DbState>,
    app: AppHandle,
) -> Result<Vec<TranslationItem>, String> {
    send_log_with_handle(&app, LogLevel::Debug, "get_items");
    db::get_items(&state, &filter).map_err(|e| e.to_string())
}

/// Update the translation text and status for one item.
#[tauri::command]
pub async fn update_item(
    id: i64,
    target_text: String,
    status: i32,
    state: tauri::State<'_, DbState>,
    app: AppHandle,
) -> Result<(), String> {
    send_log_with_handle(
        &app,
        LogLevel::Debug,
        &format!("update_item: id={id} status={status}"),
    );
    db::update_item(&state, id, &target_text, status).map_err(|e| e.to_string())
}

/// Return the raw XML context for CodeMirror display.
#[tauri::command]
pub async fn get_raw_xml(
    id: i64,
    state: tauri::State<'_, DbState>,
    app: AppHandle,
) -> Result<RawXmlContext, String> {
    send_log_with_handle(&app, LogLevel::Debug, &format!("get_raw_xml: id={id}"));
    let (xml_opt, line_opt) = db::get_raw_xml(&state, id).map_err(|e| e.to_string())?;
    Ok(RawXmlContext {
        xml: xml_opt.unwrap_or_default(),
        line_number: line_opt.unwrap_or(0),
    })
}

// ─── Export ──────────────────────────────────────────────────────────────────

/// Export translation patches to `output_dir`.
#[tauri::command]
pub async fn export_translations(
    en_dir: String,
    output_dir: String,
    state: tauri::State<'_, DbState>,
    app: AppHandle,
) -> Result<ExportSummary, String> {
    send_log_with_handle(
        &app,
        LogLevel::Info,
        &format!("export_translations -> {output_dir}"),
    );

    let items = db::get_export_items(&state).map_err(|e| e.to_string())?;

    // Group items by file_path
    let mut by_file: HashMap<String, Vec<TranslationItem>> = HashMap::new();
    for item in items {
        by_file
            .entry(item.file_path.clone())
            .or_default()
            .push(item);
    }

    let en_base = Path::new(&en_dir);
    let out_base = Path::new(&output_dir);
    std::fs::create_dir_all(out_base).map_err(|e| e.to_string())?;

    let mut files_written = 0usize;
    let mut items_exported = 0usize;

    for (rel_path, file_items) in &by_file {
        let src_path = en_base.join(rel_path);
        if !src_path.exists() {
            send_log_with_handle(
                &app,
                LogLevel::Warn,
                &format!("Source file not found, skipping: {}", src_path.display()),
            );
            continue;
        }

        let original = std::fs::read(&src_path).map_err(|e| e.to_string())?;
        let output_xml = exporter::export_file(&original, file_items).map_err(|e| e.to_string())?;

        // Only write if there is actual content beyond the XML declaration
        let content = String::from_utf8_lossy(&output_xml);
        let has_content = content.lines().skip(1).any(|l| !l.trim().is_empty());
        if !has_content {
            continue;
        }

        let out_path = out_base.join(rel_path);
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(&out_path, &output_xml).map_err(|e| e.to_string())?;

        items_exported += file_items.len();
        files_written += 1;
    }

    send_log_with_handle(
        &app,
        LogLevel::Info,
        &format!("export_translations done: {files_written} files, {items_exported} items"),
    );

    Ok(ExportSummary {
        files_written,
        items_exported,
    })
}

// ─── YAML Dictionary ─────────────────────────────────────────────────────────

/// Load the YAML master dictionary.
#[tauri::command]
pub async fn load_yaml_dict(path: String, app: AppHandle) -> Result<YamlDict, String> {
    send_log_with_handle(&app, LogLevel::Info, &format!("load_yaml_dict: {path}"));
    yaml_dict::load(Path::new(&path)).map_err(|e| e.to_string())
}

/// Save the YAML master dictionary.
#[tauri::command]
pub async fn save_yaml_dict(path: String, dict: YamlDict, app: AppHandle) -> Result<(), String> {
    send_log_with_handle(&app, LogLevel::Info, &format!("save_yaml_dict: {path}"));
    yaml_dict::save(Path::new(&path), &dict).map_err(|e| e.to_string())
}

// ─── Utility ─────────────────────────────────────────────────────────────────

/// Return the application version string.
#[tauri::command]
pub async fn get_app_version() -> Result<String, String> {
    Ok(env!("CARGO_PKG_VERSION").to_string())
}

/// Derive a workspace SQLite path from the chosen XUI `en` directory.
///
/// The file is placed under `~/Documents/slate/<last3components>.slate`.
/// Example: `.../newview/skins/default/xui/en` → `~/Documents/slate/default_xui_en.slate`
#[tauri::command]
pub async fn resolve_workspace_path(xui_dir: String, app: AppHandle) -> Result<String, String> {
    use std::path::Component;
    use tauri::Manager;

    let doc_dir = app.path().document_dir().map_err(|e| e.to_string())?;

    let xui_path = Path::new(&xui_dir);

    // Collect only Normal components (skips drive letters, root "/" etc.)
    let normal_parts: Vec<&str> = xui_path
        .components()
        .filter_map(|c| {
            if let Component::Normal(s) = c {
                s.to_str()
            } else {
                None
            }
        })
        .collect();

    // Take the last 3 parts and join with underscores
    let name = normal_parts
        .iter()
        .rev()
        .take(3)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .copied()
        .collect::<Vec<_>>()
        .join("_");

    let name = if name.is_empty() {
        "workspace".to_string()
    } else {
        name
    };

    let workspace_path = doc_dir.join("slate").join(format!("{name}.slate"));
    Ok(workspace_path.to_string_lossy().to_string())
}

/// Resolve the XUI `en` directory from a viewer project root.
///
/// Tries the standard path `<root>/indra/newview/skins/default/xui/en`.
/// Returns an error if the directory does not exist so the frontend can show
/// a meaningful message instead of silently proceeding.
#[tauri::command]
pub async fn resolve_xui_en_dir(project_root: String, app: AppHandle) -> Result<String, String> {
    send_log_with_handle(
        &app,
        LogLevel::Info,
        &format!("resolve_xui_en_dir: {project_root}"),
    );

    let en_dir = Path::new(&project_root)
        .join("indra")
        .join("newview")
        .join("skins")
        .join("default")
        .join("xui")
        .join("en");

    if en_dir.is_dir() {
        Ok(en_dir.to_string_lossy().to_string())
    } else {
        Err(format!("XUI en directory not found: {}", en_dir.display()))
    }
}

/// Return the language subdirectories available under the XUI parent directory.
///
/// The caller passes the **parent** of the `en` directory (i.e. the `xui`
/// folder).  Every subdirectory whose name is not `"en"` is returned sorted.
#[tauri::command]
pub async fn get_available_langs(
    xui_parent_dir: String,
    app: AppHandle,
) -> Result<Vec<String>, String> {
    send_log_with_handle(
        &app,
        LogLevel::Info,
        &format!("get_available_langs: {xui_parent_dir}"),
    );

    let parent = Path::new(&xui_parent_dir);
    if !parent.is_dir() {
        return Err(format!("Not a directory: {xui_parent_dir}"));
    }

    let mut langs: Vec<String> = std::fs::read_dir(parent)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            if path.is_dir() {
                path.file_name()?.to_str().map(|s| s.to_string())
            } else {
                None
            }
        })
        .filter(|name| name != "en")
        .collect();

    langs.sort();
    Ok(langs)
}

/// Load existing translations from a sibling language directory and update
/// all currently **unprocessed** items (status = 0 or target_text IS NULL)
/// in the workspace.
///
/// This is non-destructive: items that already have a user-written translation
/// (status ≠ 0 AND target_text is non-empty) are left unchanged.
///
/// Returns the number of items updated.
#[tauri::command]
pub async fn load_lang_to_workspace(
    en_dir: String,
    target_lang: String,
    state: tauri::State<'_, DbState>,
    app: AppHandle,
) -> Result<usize, String> {
    send_log_with_handle(
        &app,
        LogLevel::Info,
        &format!("load_lang_to_workspace: lang={target_lang}"),
    );

    let en_path = Path::new(&en_dir);
    let lang_dir = en_path
        .parent()
        .ok_or_else(|| "Cannot determine XUI parent directory".to_string())?
        .join(&target_lang);

    if !lang_dir.is_dir() {
        return Err(format!(
            "Language directory not found: {}",
            lang_dir.display()
        ));
    }

    let lang_translations =
        xml_parser::load_lang_translations(&lang_dir, en_path).map_err(|e| e.to_string())?;

    // Flatten into (file_path, xpath, target_text) tuples
    let mut translations: Vec<(String, String, String)> = Vec::new();
    for (file_path, xpaths) in &lang_translations {
        for (xpath, text) in xpaths {
            translations.push((file_path.clone(), xpath.clone(), text.clone()));
        }
    }

    let updated = db::upsert_lang_translations(&state, &translations).map_err(|e| e.to_string())?;

    send_log_with_handle(
        &app,
        LogLevel::Info,
        &format!("load_lang_to_workspace done: {updated} items updated"),
    );
    Ok(updated)
}
