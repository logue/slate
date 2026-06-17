//! XML exporter — re-writes en XUI files as minimal ja translation patches.
//!
//! "引き算の美学": only elements that are translated or layout-locked are
//! included in the output.  Layout attributes (width, height, etc.) are
//! stripped from non-locked elements; the `name` attribute is always kept.

use std::collections::HashMap;

use quick_xml::escape::unescape;
use quick_xml::events::Event;
use quick_xml::reader::Reader;

use slate_lib::AppError;
use slate_lib::types::TranslationItem;

/// Layout-only attribute names that should be stripped unless layout_locked.
const LAYOUT_ATTRS: &[&str] = &[
    "left",
    "right",
    "top",
    "bottom",
    "width",
    "height",
    "left_pad",
    "right_pad",
    "top_pad",
    "bottom_pad",
    "follows",
    "layout",
    "user_resize",
];

/// A lightweight XML node used while building the output tree.
#[derive(Debug)]
struct XmlNode {
    tag: String,
    attrs: Vec<(String, String)>,
    children: Vec<NodeContent>,
}

#[derive(Debug)]
enum NodeContent {
    Element(XmlNode),
    Text(String),
}

impl XmlNode {
    fn new(tag: String, attrs: Vec<(String, String)>) -> Self {
        XmlNode {
            tag,
            attrs,
            children: Vec::new(),
        }
    }

    /// Returns `true` if this node or any descendant is marked translated/locked.
    fn has_translated_descendant(&self) -> bool {
        // If this node itself is translatable (we marked it via attrs)
        // we use a sentinel attr "__translated__" during building.
        let self_translated = self
            .attrs
            .iter()
            .any(|(k, _)| k == "__translated__" || k == "__locked__");
        if self_translated {
            return true;
        }
        self.children.iter().any(|c| match c {
            NodeContent::Element(n) => n.has_translated_descendant(),
            NodeContent::Text(_) => false,
        })
    }
}

/// Build an `XmlNode` tree from raw XML bytes, applying translations.
///
/// `items_by_xpath` maps xpath → (target_text, is_layout_locked, status).
fn build_tree(
    source: &[u8],
    items_by_xpath: &HashMap<String, (Option<String>, bool, i32)>,
    translatable_attrs: &[&str],
) -> Result<Option<XmlNode>, AppError> {
    let mut reader = Reader::from_reader(source);
    reader.config_mut().trim_text(false);

    let mut stack: Vec<XmlNode> = Vec::new();
    let mut xpath_stack: Vec<String> = Vec::new();
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Err(e) => return Err(AppError::XmlParse(e.to_string())),
            Ok(Event::Eof) => break,
            Ok(Event::Decl(_)) => {} // skip, we add manually when writing
            Ok(Event::Comment(_)) => {}

            Ok(Event::Start(ref e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();

                let mut attrs: Vec<(String, String)> = Vec::new();
                let mut name_attr = String::new();
                for a in e.attributes().flatten() {
                    let key = String::from_utf8_lossy(a.key.as_ref()).to_string();
                    let raw_val = String::from_utf8_lossy(a.value.as_ref());
                    let val = unescape(&raw_val)
                        .map(|v| v.to_string())
                        .unwrap_or_else(|_| raw_val.to_string());
                    if key == "name" {
                        name_attr = val.clone();
                    }
                    attrs.push((key, val));
                }

                let seg = if name_attr.is_empty() {
                    tag.clone()
                } else {
                    format!("{tag}[@name='{name_attr}']")
                };
                xpath_stack.push(seg);
                let xpath = xpath_stack.join("/");

                // Apply translations for translatable attributes
                let mut node_translated = false;
                let mut node_locked = false;
                let mut translated_attrs = attrs.clone();

                for attr_name in translatable_attrs {
                    let item_xpath = format!("{xpath}@{attr_name}");
                    if let Some((target_text, locked, status)) = items_by_xpath.get(&item_xpath) {
                        if *status == 1 /* Translated */ || *locked {
                            node_translated = true;
                            if *locked {
                                node_locked = true;
                            }
                            if let Some(ja) = target_text {
                                // Replace the attr value
                                for (k, v) in &mut translated_attrs {
                                    if k == *attr_name {
                                        *v = ja.clone();
                                    }
                                }
                            }
                        }
                    }
                }

                // Check for text content translation
                let text_xpath = format!("{xpath}#text");
                let text_item = items_by_xpath.get(&text_xpath);

                // Mark node
                if node_translated {
                    translated_attrs.push(("__translated__".into(), "1".into()));
                }
                if node_locked {
                    translated_attrs.push(("__locked__".into(), "1".into()));
                }
                if text_item
                    .map(|(_, locked, status)| *status == 1 || *locked)
                    .unwrap_or(false)
                {
                    translated_attrs.push(("__text_translated__".into(), "1".into()));
                }

                let node = XmlNode::new(tag, translated_attrs);
                stack.push(node);
                buf.clear();
            }

            Ok(Event::Empty(ref e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();

                let mut attrs: Vec<(String, String)> = Vec::new();
                let mut name_attr = String::new();
                for a in e.attributes().flatten() {
                    let key = String::from_utf8_lossy(a.key.as_ref()).to_string();
                    let raw_val = String::from_utf8_lossy(a.value.as_ref());
                    let val = unescape(&raw_val)
                        .map(|v| v.to_string())
                        .unwrap_or_else(|_| raw_val.to_string());
                    if key == "name" {
                        name_attr = val.clone();
                    }
                    attrs.push((key, val));
                }

                let seg = if name_attr.is_empty() {
                    tag.clone()
                } else {
                    format!("{tag}[@name='{name_attr}']")
                };
                let current_xpath = {
                    let mut p = xpath_stack.clone();
                    p.push(seg);
                    p.join("/")
                };

                let mut translated_attrs = attrs.clone();
                let mut node_translated = false;
                let mut node_locked = false;

                for attr_name in translatable_attrs {
                    let item_xpath = format!("{current_xpath}@{attr_name}");
                    if let Some((target_text, locked, status)) = items_by_xpath.get(&item_xpath) {
                        if *status == 1 || *locked {
                            node_translated = true;
                            if *locked {
                                node_locked = true;
                            }
                            if let Some(ja) = target_text {
                                for (k, v) in &mut translated_attrs {
                                    if k == *attr_name {
                                        *v = ja.clone();
                                    }
                                }
                            }
                        }
                    }
                }

                if node_translated {
                    translated_attrs.push(("__translated__".into(), "1".into()));
                }
                if node_locked {
                    translated_attrs.push(("__locked__".into(), "1".into()));
                }

                let node = XmlNode::new(tag, translated_attrs);

                if let Some(parent) = stack.last_mut() {
                    parent.children.push(NodeContent::Element(node));
                } else {
                    // Top-level self-closing (rare)
                    stack.push(node);
                }
                buf.clear();
            }

            Ok(Event::Text(ref e)) => {
                let text = unescape(std::str::from_utf8(e.as_ref()).unwrap_or(""))
                    .map(|v| v.to_string())
                    .unwrap_or_default();
                if !text.trim().is_empty() {
                    if let Some(parent) = stack.last_mut() {
                        // Check if this text content has a translation
                        let xpath = xpath_stack.join("/");
                        let text_xpath = format!("{xpath}#text");
                        let display_text = if let Some((target_text, _, status)) =
                            items_by_xpath.get(&text_xpath)
                        {
                            if *status == 1 {
                                target_text.clone().unwrap_or(text)
                            } else {
                                text
                            }
                        } else {
                            text
                        };
                        parent.children.push(NodeContent::Text(display_text));
                    }
                }
                buf.clear();
            }

            Ok(Event::End(_)) => {
                xpath_stack.pop();
                if let Some(node) = stack.pop() {
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(NodeContent::Element(node));
                    } else {
                        // Root element closed
                        stack.push(node);
                        break;
                    }
                }
                buf.clear();
            }

            _ => {
                buf.clear();
            }
        }
    }

    Ok(stack.into_iter().next())
}

/// Serialize a filtered node tree back to XML bytes.
fn serialize_filtered(node: &XmlNode, indent: usize, out: &mut Vec<u8>) {
    if !node.has_translated_descendant() {
        return;
    }

    let is_locked = node.attrs.iter().any(|(k, _)| k == "__locked__");

    let spaces = "  ".repeat(indent);
    out.extend_from_slice(spaces.as_bytes());
    out.push(b'<');
    out.extend_from_slice(node.tag.as_bytes());

    // Write attributes (skip sentinel attrs; strip layout attrs unless locked)
    for (k, v) in &node.attrs {
        if k.starts_with("__") {
            continue;
        }
        if LAYOUT_ATTRS.contains(&k.as_str()) && !is_locked {
            continue;
        }
        out.push(b' ');
        out.extend_from_slice(k.as_bytes());
        out.extend_from_slice(b"=\"");
        // Escape special XML chars
        for b in v.as_bytes() {
            match b {
                b'&' => out.extend_from_slice(b"&amp;"),
                b'"' => out.extend_from_slice(b"&quot;"),
                b'<' => out.extend_from_slice(b"&lt;"),
                b'>' => out.extend_from_slice(b"&gt;"),
                _ => out.push(*b),
            }
        }
        out.push(b'"');
    }

    // Determine if this node has content to write
    let translated_children: Vec<&NodeContent> = node
        .children
        .iter()
        .filter(|c| match c {
            NodeContent::Element(n) => n.has_translated_descendant(),
            NodeContent::Text(_) => node.attrs.iter().any(|(k, _)| k == "__text_translated__"),
        })
        .collect();

    let has_text = node
        .children
        .iter()
        .any(|c| matches!(c, NodeContent::Text(_)));

    if translated_children.is_empty() && !has_text {
        out.extend_from_slice(b" />\n");
        return;
    }

    out.extend_from_slice(b">\n");

    for child in &node.children {
        match child {
            NodeContent::Element(n) => {
                serialize_filtered(n, indent + 1, out);
            }
            NodeContent::Text(t) => {
                let inner_spaces = "  ".repeat(indent + 1);
                out.extend_from_slice(inner_spaces.as_bytes());
                for b in t.as_bytes() {
                    match b {
                        b'&' => out.extend_from_slice(b"&amp;"),
                        b'<' => out.extend_from_slice(b"&lt;"),
                        b'>' => out.extend_from_slice(b"&gt;"),
                        _ => out.push(*b),
                    }
                }
                out.push(b'\n');
            }
        }
    }

    out.extend_from_slice(spaces.as_bytes());
    out.push(b'<');
    out.push(b'/');
    out.extend_from_slice(node.tag.as_bytes());
    out.push(b'>');
    out.push(b'\n');
}

/// Entry point: produce the output XML bytes for one file.
pub fn export_file(original_source: &[u8], items: &[TranslationItem]) -> Result<Vec<u8>, AppError> {
    // Build lookup: xpath → (target_text, is_layout_locked, status)
    let mut by_xpath: HashMap<String, (Option<String>, bool, i32)> = HashMap::new();
    for item in items {
        if let Some(ref xpath) = item.xpath {
            by_xpath.insert(
                xpath.clone(),
                (item.target_text.clone(), item.is_layout_locked, item.status),
            );
        }
    }

    const TRANSLATABLE_ATTRS: &[&str] = &[
        "label",
        "title",
        "tool_tip",
        "description",
        "value",
        "short_title",
        "text",
        "alt_text",
    ];

    let tree = build_tree(original_source, &by_xpath, TRANSLATABLE_ATTRS)?;

    let mut out: Vec<u8> =
        b"<?xml version=\"1.0\" encoding=\"utf-8\" standalone=\"yes\" ?>\n".to_vec();

    if let Some(root) = tree {
        serialize_filtered(&root, 0, &mut out);
    }

    Ok(out)
}
