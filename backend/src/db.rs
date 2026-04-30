//! SQLite database operations for the workspace.

use rusqlite::{Connection, params};
use std::sync::Mutex;

use crate::error::AppError;
use crate::types::{ImportSummary, ItemFilter, TranslationItem, WorkspaceInfo};

/// Tauri-managed state holding an optional open SQLite connection.
pub struct DbState(pub Mutex<Option<Connection>>);

/// Create the `items` table if it does not already exist.
fn create_schema(conn: &Connection) -> Result<(), AppError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS items (
            id                INTEGER PRIMARY KEY AUTOINCREMENT,
            file_path         TEXT    NOT NULL,
            element_name      TEXT    NOT NULL,
            en_text           TEXT,
            target_text       TEXT,
            status            INTEGER NOT NULL DEFAULT 0,
            is_layout_locked  INTEGER NOT NULL DEFAULT 0,
            raw_xml_segment   TEXT,
            xpath             TEXT,
            line_number       INTEGER
        );
        CREATE INDEX IF NOT EXISTS idx_items_file_path ON items(file_path);
        CREATE INDEX IF NOT EXISTS idx_items_status ON items(status);",
    )?;
    Ok(())
}

/// Open (or create) a workspace SQLite file.
pub fn open(state: &DbState, path: &str) -> Result<WorkspaceInfo, AppError> {
    let conn = Connection::open(path)?;
    create_schema(&conn)?;
    let item_count: i64 = conn.query_row("SELECT COUNT(*) FROM items", [], |row| row.get(0))?;
    *state.0.lock().unwrap() = Some(conn);
    Ok(WorkspaceInfo {
        path: path.to_string(),
        item_count,
    })
}

/// Close the current workspace.
pub fn close(state: &DbState) {
    *state.0.lock().unwrap() = None;
}

/// Bulk-insert parsed items into the database.
/// Existing rows with the same `file_path` + `element_name` + `xpath` are NOT
/// overwritten (existing translations are preserved on re-import).
pub fn insert_items(state: &DbState, items: &[TranslationItem]) -> Result<ImportSummary, AppError> {
    let mut guard = state.0.lock().unwrap();
    let conn = guard.as_mut().ok_or(AppError::NoWorkspace)?;

    let mut imported = 0usize;
    let mut skipped = 0usize;

    let tx = conn.unchecked_transaction()?;
    {
        let mut stmt = tx.prepare(
            "INSERT OR IGNORE INTO items
               (file_path, element_name, en_text, target_text, status, is_layout_locked,
                raw_xml_segment, xpath, line_number)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )?;

        for item in items {
            let rows = stmt.execute(params![
                item.file_path,
                item.element_name,
                item.en_text,
                item.target_text,
                item.status,
                item.is_layout_locked as i32,
                item.raw_xml_segment,
                item.xpath,
                item.line_number,
            ])?;
            if rows > 0 {
                imported += 1;
            } else {
                skipped += 1;
            }
        }
    }
    tx.commit()?;

    Ok(ImportSummary {
        files_scanned: 0, // filled by caller
        items_imported: imported,
        items_skipped: skipped,
    })
}

/// Return items matching the given filter.
pub fn get_items(state: &DbState, filter: &ItemFilter) -> Result<Vec<TranslationItem>, AppError> {
    let guard = state.0.lock().unwrap();
    let conn = guard.as_ref().ok_or(AppError::NoWorkspace)?;

    let per_page = filter.per_page.unwrap_or(100).max(1).min(1000);
    let page = filter.page.unwrap_or(0).max(0);
    let offset = page * per_page;

    // Build WHERE clauses dynamically
    let mut conditions: Vec<String> = Vec::new();
    if filter.file_path.is_some() {
        conditions.push("file_path = ?1".into());
    }
    if filter.status.is_some() {
        conditions.push("status = ?2".into());
    }
    if filter.search.is_some() {
        conditions.push("(en_text LIKE ?3 OR target_text LIKE ?3 OR element_name LIKE ?3)".into());
    }

    let where_clause = if conditions.is_empty() {
        String::new()
    } else {
        format!("WHERE {}", conditions.join(" AND "))
    };

    let sql = format!(
        "SELECT id, file_path, element_name, en_text, target_text, status, \
         is_layout_locked, raw_xml_segment, xpath, line_number \
         FROM items {where_clause} \
         ORDER BY file_path, line_number \
         LIMIT {per_page} OFFSET {offset}",
    );

    let search_like = filter.search.as_deref().map(|s| format!("%{s}%"));

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(
        rusqlite::params_from_iter(
            [
                filter.file_path.as_deref().map(|s| s.to_string()),
                filter.status.map(|v| v.to_string()),
                search_like,
            ]
            .iter()
            .filter_map(|v| v.clone()),
        ),
        |row| {
            Ok(TranslationItem {
                id: row.get(0)?,
                file_path: row.get(1)?,
                element_name: row.get(2)?,
                en_text: row.get(3)?,
                target_text: row.get(4)?,
                status: row.get(5)?,
                is_layout_locked: row.get::<_, i32>(6)? != 0,
                raw_xml_segment: row.get(7)?,
                xpath: row.get(8)?,
                line_number: row.get(9)?,
            })
        },
    )?;

    let mut items = Vec::new();
    for row in rows {
        items.push(row?);
    }
    Ok(items)
}

/// Update `target_text` and `status` for a single item.
pub fn update_item(
    state: &DbState,
    id: i64,
    target_text: &str,
    status: i32,
) -> Result<(), AppError> {
    let guard = state.0.lock().unwrap();
    let conn = guard.as_ref().ok_or(AppError::NoWorkspace)?;

    let rows = conn.execute(
        "UPDATE items SET target_text = ?1, status = ?2 WHERE id = ?3",
        params![target_text, status, id],
    )?;
    if rows == 0 {
        return Err(AppError::NotFound(id));
    }
    Ok(())
}

/// Return the raw XML segment + line number for a single item.
pub fn get_raw_xml(state: &DbState, id: i64) -> Result<(Option<String>, Option<i64>), AppError> {
    let guard = state.0.lock().unwrap();
    let conn = guard.as_ref().ok_or(AppError::NoWorkspace)?;

    let result = conn.query_row(
        "SELECT raw_xml_segment, line_number FROM items WHERE id = ?1",
        params![id],
        |row| {
            Ok((
                row.get::<_, Option<String>>(0)?,
                row.get::<_, Option<i64>>(1)?,
            ))
        },
    );

    match result {
        Ok(v) => Ok(v),
        Err(rusqlite::Error::QueryReturnedNoRows) => Err(AppError::NotFound(id)),
        Err(e) => Err(AppError::Db(e)),
    }
}

/// Fetch all items that should appear in the export
/// (status = Translated OR is_layout_locked = 1).
pub fn get_export_items(state: &DbState) -> Result<Vec<TranslationItem>, AppError> {
    let guard = state.0.lock().unwrap();
    let conn = guard.as_ref().ok_or(AppError::NoWorkspace)?;

    let mut stmt = conn.prepare(
        "SELECT id, file_path, element_name, en_text, target_text, status, \
         is_layout_locked, raw_xml_segment, xpath, line_number \
         FROM items \
         WHERE status = 1 OR is_layout_locked = 1 \
         ORDER BY file_path, line_number",
    )?;

    let rows = stmt.query_map([], |row| {
        Ok(TranslationItem {
            id: row.get(0)?,
            file_path: row.get(1)?,
            element_name: row.get(2)?,
            en_text: row.get(3)?,
            target_text: row.get(4)?,
            status: row.get(5)?,
            is_layout_locked: row.get::<_, i32>(6)? != 0,
            raw_xml_segment: row.get(7)?,
            xpath: row.get(8)?,
            line_number: row.get(9)?,
        })
    })?;

    let mut items = Vec::new();
    for row in rows {
        items.push(row?);
    }
    Ok(items)
}

/// Return a per-file summary (total / translated / unprocessed counts).
pub fn get_file_list(state: &DbState) -> Result<Vec<crate::types::FileListItem>, AppError> {
    let guard = state.0.lock().unwrap();
    let conn = guard.as_ref().ok_or(AppError::NoWorkspace)?;

    let mut stmt = conn.prepare(
        "SELECT file_path,
                COUNT(*) AS total,
                SUM(CASE WHEN status = 1 THEN 1 ELSE 0 END) AS translated,
                SUM(CASE WHEN status = 0 THEN 1 ELSE 0 END) AS unprocessed
         FROM items
         GROUP BY file_path
         ORDER BY file_path",
    )?;

    let rows = stmt.query_map([], |row| {
        Ok(crate::types::FileListItem {
            file_path: row.get(0)?,
            total: row.get(1)?,
            translated: row.get(2)?,
            unprocessed: row.get(3)?,
        })
    })?;

    let mut files = Vec::new();
    for row in rows {
        files.push(row?);
    }
    Ok(files)
}

/// Count total items in the workspace.
pub fn count_items(state: &DbState) -> Result<i64, AppError> {
    let guard = state.0.lock().unwrap();
    let conn = guard.as_ref().ok_or(AppError::NoWorkspace)?;
    let count = conn.query_row("SELECT COUNT(*) FROM items", [], |row| row.get(0))?;
    Ok(count)
}

/// Bulk-update `target_text` and set `status = Translated` for items that are
/// still unprocessed (status = 0 or target_text IS NULL).
///
/// `translations` is a slice of `(file_path, xpath, target_text)` tuples
/// loaded from a sibling language directory.
///
/// Returns the number of rows updated.
pub fn upsert_lang_translations(
    state: &DbState,
    translations: &[(String, String, String)],
) -> Result<usize, AppError> {
    let mut guard = state.0.lock().unwrap();
    let conn = guard.as_mut().ok_or(AppError::NoWorkspace)?;

    let tx = conn.unchecked_transaction()?;
    let mut updated = 0usize;
    {
        let mut stmt = tx.prepare(
            "UPDATE items
               SET target_text = ?1, status = 1
               WHERE file_path = ?2 AND xpath = ?3
               AND (target_text IS NULL OR target_text = '' OR status = 0)",
        )?;

        for (file_path, xpath, text) in translations {
            let rows = stmt.execute(params![text, file_path, xpath])?;
            updated += rows;
        }
    }
    tx.commit()?;
    Ok(updated)
}
