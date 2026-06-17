//! XUI XML parser — extracts translatable items from SecondLife viewer XML files.

use quick_xml::escape::unescape;
use quick_xml::events::Event;
use quick_xml::reader::Reader;
use std::collections::HashMap;
use std::path::Path;

use crate::yaml_dict::YamlDict;
use slate_lib::AppError;
use slate_lib::types::{TranslationItem, TranslationStatus};

/// Attributes that carry user-visible text in XUI XML.
const TRANSLATABLE_ATTRS: &[&str] = &[
    "label",
    "title",
    "tool_tip",
    "description",
    "value",
    "short_title",
    "text",
    "alt_text",
    "longdesc",
];

/// Parse a single XUI XML file and return a list of translatable items.
///
/// * `file_path`  — workspace-relative path stored in the DB
/// * `source`     — raw XML bytes
/// * `dict`       — optional YAML dictionary for replacement / skip hints
/// * `existing`   — optional map of `xpath → already-translated text` from a
///                  sibling language directory; used to pre-fill `target_text`
pub fn parse_xui_file(
    file_path: &str,
    source: &[u8],
    dict: Option<&YamlDict>,
    existing: Option<&HashMap<String, String>>,
) -> Result<Vec<TranslationItem>, AppError> {
    // Check per-file exception: skip entire file
    if let Some(d) = dict {
        if let Some(exc) = d.file_exceptions.get(file_path) {
            if exc.skip {
                return Ok(Vec::new());
            }
        }
    }

    let is_layout_locked_file = dict
        .and_then(|d| d.file_exceptions.get(file_path))
        .map(|e| e.layout_locked)
        .unwrap_or(false);

    let mut reader = Reader::from_reader(source);
    reader.config_mut().trim_text(true);

    // We track nesting as a simple path stack (element name + optional name attr).
    let mut xpath_stack: Vec<String> = Vec::new();
    let mut items: Vec<TranslationItem> = Vec::new();
    // Buffer to accumulate text content of the current element
    let mut current_text: Option<String> = None;
    // Context: last open tag raw bytes (for raw_xml_segment)
    let mut buf = Vec::new();
    let line_number: u64 = 1;

    loop {
        match reader.read_event_into(&mut buf) {
            Err(e) => return Err(AppError::XmlParse(e.to_string())),
            Ok(Event::Eof) => break,

            Ok(Event::Start(ref e)) | Ok(Event::Empty(ref e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                // Check translate="false" attribute

                let mut attrs: HashMap<String, String> = HashMap::new();
                for attr in e.attributes().flatten() {
                    let key = String::from_utf8_lossy(attr.key.as_ref()).to_string();
                    let raw_val = String::from_utf8_lossy(attr.value.as_ref());
                    let val = unescape(&raw_val)
                        .map(|v| v.to_string())
                        .unwrap_or_else(|_| raw_val.to_string());
                    attrs.insert(key, val);
                }

                // Skip elements with translate="false"
                if attrs
                    .get("translate")
                    .map(|v| v == "false")
                    .unwrap_or(false)
                {
                    xpath_stack.push(tag);
                    buf.clear();
                    continue;
                }

                // Build xpath segment
                let name_attr = attrs.get("name").cloned().unwrap_or_default();
                let xpath_seg = if name_attr.is_empty() {
                    tag.clone()
                } else {
                    format!("{tag}[@name='{name_attr}']")
                };
                xpath_stack.push(xpath_seg.clone());

                // Collect translatable text from attributes
                for attr_name in TRANSLATABLE_ATTRS {
                    if let Some(en_text) = attrs.get(*attr_name) {
                        if en_text.is_empty() {
                            continue;
                        }
                        let xpath = xpath_stack.join("/");
                        let element_name = format!("{tag}@{attr_name}");

                        // Raw XML segment: the opening tag bytes
                        let raw = String::from_utf8_lossy(&buf).to_string();

                        // Apply global replacements from YAML dict (as default target_text)
                        // then fall back to existing translation from lang directory
                        let target_text = dict
                            .and_then(|d| d.global_replacements.get(en_text.as_str()).cloned())
                            .or_else(|| {
                                let key = format!("{xpath}@{attr_name}");
                                existing.and_then(|m| m.get(&key).cloned())
                            });

                        let status = if target_text.is_some() {
                            TranslationStatus::Translated as i32
                        } else {
                            TranslationStatus::Unprocessed as i32
                        };

                        items.push(TranslationItem {
                            id: 0,
                            file_path: file_path.to_string(),
                            element_name,
                            en_text: Some(en_text.clone()),
                            target_text,
                            status,
                            is_layout_locked: is_layout_locked_file,
                            raw_xml_segment: Some(raw.clone()),
                            xpath: Some(xpath),
                            line_number: Some(line_number as i64),
                        });
                    }
                }

                // Prepare to collect text content for Start events
                current_text = Some(String::new());
                buf.clear();
                // Track approximate line by counting newlines
            }

            Ok(Event::Text(ref e)) => {
                if let Some(ref mut t) = current_text {
                    let bytes_str = std::str::from_utf8(e.as_ref()).unwrap_or("");
                    if let Ok(text) = unescape(bytes_str) {
                        t.push_str(&text);
                    }
                }
            }

            Ok(Event::End(_)) => {
                if let Some(text) = current_text.take() {
                    let trimmed = text.trim().to_string();
                    if !trimmed.is_empty() {
                        if let Some(xpath_seg) = xpath_stack.last() {
                            let xpath = xpath_stack.join("/");
                            let tag = xpath_seg.split('[').next().unwrap_or(xpath_seg).to_string();
                            let element_name = format!("{tag}#text");

                            let target_text = dict
                                .and_then(|d| d.global_replacements.get(trimmed.as_str()).cloned())
                                .or_else(|| {
                                    let key = format!("{xpath}#text");
                                    existing.and_then(|m| m.get(&key).cloned())
                                });
                            let status = if target_text.is_some() {
                                TranslationStatus::Translated as i32
                            } else {
                                TranslationStatus::Unprocessed as i32
                            };

                            items.push(TranslationItem {
                                id: 0,
                                file_path: file_path.to_string(),
                                element_name,
                                en_text: Some(trimmed),
                                target_text,
                                status,
                                is_layout_locked: is_layout_locked_file,
                                raw_xml_segment: None,
                                xpath: Some(xpath),
                                line_number: Some(line_number as i64),
                            });
                        }
                    }
                }
                xpath_stack.pop();
                buf.clear();
            }

            _ => {
                buf.clear();
            }
        }
    }

    Ok(items)
}

/// Walk a directory tree and parse all `.xml` files.
///
/// * `lang_translations` — optional per-file map from a sibling language
///   directory, used to pre-fill `target_text` for matching items.
///
/// Returns (items, files_scanned).
pub fn scan_directory(
    en_dir: &Path,
    dict: Option<&YamlDict>,
    lang_translations: Option<&HashMap<String, HashMap<String, String>>>,
) -> Result<(Vec<TranslationItem>, usize), AppError> {
    use walkdir::WalkDir;

    let mut all_items: Vec<TranslationItem> = Vec::new();
    let mut files_scanned = 0usize;

    for entry in WalkDir::new(en_dir)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.file_type().is_file() && e.path().extension().map(|x| x == "xml").unwrap_or(false)
        })
    {
        let path = entry.path();
        // Store path relative to en_dir for portability
        let rel_path = path
            .strip_prefix(en_dir)
            .unwrap_or(path)
            .to_string_lossy()
            .to_string();

        let source = std::fs::read(path)?;
        let existing = lang_translations.and_then(|lt| lt.get(rel_path.as_str()));
        let parsed = parse_xui_file(&rel_path, &source, dict, existing)
            .map_err(|e| AppError::XmlParse(format!("{rel_path}: {e}")))?;
        all_items.extend(parsed);
        files_scanned += 1;
    }

    Ok((all_items, files_scanned))
}

// ─── Language directory helpers ───────────────────────────────────────────────

/// Extract a `xpath → translated_text` map from a single XML file.
///
/// Uses the same xpath-building logic as [`parse_xui_file`] so that the keys
/// match those stored in the database.
fn extract_xpath_texts(source: &[u8]) -> Result<HashMap<String, String>, AppError> {
    let mut reader = Reader::from_reader(source);
    reader.config_mut().trim_text(true);

    let mut xpath_stack: Vec<String> = Vec::new();
    let mut result: HashMap<String, String> = HashMap::new();
    let mut current_text: Option<String> = None;
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Err(e) => return Err(AppError::XmlParse(e.to_string())),
            Ok(Event::Eof) => break,

            // NOTE: mirrors parse_xui_file: both Start and Empty push to the
            // stack; only End pops (intentional for xpath consistency).
            Ok(Event::Start(ref e)) | Ok(Event::Empty(ref e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                let mut attrs: HashMap<String, String> = HashMap::new();
                for attr in e.attributes().flatten() {
                    let key = String::from_utf8_lossy(attr.key.as_ref()).to_string();
                    let raw_val = String::from_utf8_lossy(attr.value.as_ref());
                    let val = unescape(&raw_val)
                        .map(|v| v.to_string())
                        .unwrap_or_else(|_| raw_val.to_string());
                    attrs.insert(key, val);
                }

                let name_attr = attrs.get("name").cloned().unwrap_or_default();
                let xpath_seg = if name_attr.is_empty() {
                    tag.clone()
                } else {
                    format!("{tag}[@name='{name_attr}']")
                };
                xpath_stack.push(xpath_seg);
                let xpath = xpath_stack.join("/");

                for attr_name in TRANSLATABLE_ATTRS {
                    if let Some(text) = attrs.get(*attr_name) {
                        if !text.is_empty() {
                            result.insert(format!("{xpath}@{attr_name}"), text.clone());
                        }
                    }
                }

                current_text = Some(String::new());
                buf.clear();
            }

            Ok(Event::Text(ref e)) => {
                if let Some(ref mut t) = current_text {
                    let bytes_str = std::str::from_utf8(e.as_ref()).unwrap_or("");
                    if let Ok(text) = unescape(bytes_str) {
                        t.push_str(&text);
                    }
                }
            }

            Ok(Event::End(_)) => {
                if let Some(text) = current_text.take() {
                    let trimmed = text.trim().to_string();
                    if !trimmed.is_empty() {
                        if xpath_stack.last().is_some() {
                            let xpath = xpath_stack.join("/");
                            result.insert(format!("{xpath}#text"), trimmed);
                        }
                    }
                }
                xpath_stack.pop();
                buf.clear();
            }

            _ => {
                buf.clear();
            }
        }
    }

    Ok(result)
}

/// Walk a sibling language directory and build a map of
/// `relative_file_path → (xpath → translated_text)`.
///
/// Only files that also exist in `en_dir` are included.
pub fn load_lang_translations(
    lang_dir: &Path,
    en_dir: &Path,
) -> Result<HashMap<String, HashMap<String, String>>, AppError> {
    use walkdir::WalkDir;

    let mut result: HashMap<String, HashMap<String, String>> = HashMap::new();

    for entry in WalkDir::new(lang_dir)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.file_type().is_file() && e.path().extension().map(|x| x == "xml").unwrap_or(false)
        })
    {
        let path = entry.path();
        let rel_path = path
            .strip_prefix(lang_dir)
            .unwrap_or(path)
            .to_string_lossy()
            .to_string();

        // Only process files that exist in the en directory too
        if !en_dir.join(&rel_path).exists() {
            continue;
        }

        let source = std::fs::read(path)?;
        let texts = extract_xpath_texts(&source)?;
        if !texts.is_empty() {
            result.insert(rel_path, texts);
        }
    }

    Ok(result)
}
