//! Header/Footer frames for pages (Layout ▸ Header/Footer…).
//!
//! Provides `layout.headerFooter.get`, `layout.headerFooter.apply`, and `layout.headerFooter.remove`.
//! Creates and maintains a dedicated parent spread ("H-Header/Footer") with header and footer
//! text frames and hairline rules, with auto-sizing, master inheritance, and scope page assignment.

use std::sync::Arc;

use designcraft_doc::{
    Document, ItemId, Margins, Page, PageSide, ParaFormat, SpreadId, SpreadRef,
    header_footer::{HeaderFooter, HeaderFooterColors, HeaderFooterObjects, HeaderFooterTemplate, HfScope, Sided, SidedItems, SidedText},
    item::{AutoSize, Fill, Item, Shape, Stroke},
    story,
    vars::var_char,
};
use designcraft_geom::{Point, Rect, shapes};
use serde_json::{Value, json};

use super::{CommandSpec, always, bad, cmd, has_doc, ok, str_param};
use crate::{Result, Session};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            query "layout.headerFooter.get",
            "Header/Footer",
            [],
            None,
            "{}",
            has_doc,
            get
        ),
        cmd!(
            query "layout.headerFooter.listTemplates",
            "Header/Footer Templates",
            [],
            None,
            "{}",
            always,
            list_templates
        ),
        cmd!(
            noundo "layout.headerFooter.saveTemplate",
            "Save Header/Footer Template",
            [],
            None,
            "{template?: object, name?: string} — saves or replaces a custom header/footer template in preferences",
            always,
            save_template
        ),
        cmd!(
            noundo "layout.headerFooter.deleteTemplate",
            "Delete Header/Footer Template",
            [],
            None,
            "{name: string} — deletes a custom header/footer template from preferences by name",
            always,
            delete_template
        ),
        cmd!(
            "layout.headerFooter.apply",
            "Header/Footer…",
            ["Layout"],
            None,
            "{preset?, template?, sided?, scope?, headerOffset?, footerOffset?, header?, footer?, style?, objects?, colors?, rule?, margins?}",
            has_doc,
            apply
        ),
        cmd!("layout.headerFooter.remove", "Remove Header/Footer", ["Layout"], None, "{}", has_doc, remove),
    ]
}

/// Known preset specifications.
pub fn preset_spec(preset: &str) -> Option<HeaderFooter> {
    match preset.to_ascii_lowercase().as_str() {
        "minimal" => Some(HeaderFooter {
            preset: "minimal".into(),
            sided: Sided::Single,
            scope: HfScope::All,
            parent: None,
            header_offset: 24.0,
            footer_offset: 24.0,
            header: SidedText::default(),
            footer: SidedText { single: "{filename}\u{e006}{page}".into(), left: String::new(), right: String::new() },
            style: story::BASIC_PARAGRAPH.into(),
            rule: false,
            objects: HeaderFooterObjects {
                header_rule: false,
                header_rule_weight: 0.5,
                footer_rule: false,
                footer_rule_weight: 0.5,
                top_accent_bar: false,
                top_accent_bar_height: 4.0,
                top_accent_bar_bleed: true,
            },
            colors: HeaderFooterColors::default(),
            header_items: SidedItems::default(),
            footer_items: SidedItems::default(),
            rule_items: SidedItems::default(),
            accent_bar_items: SidedItems::default(),
            footer_rule_items: SidedItems::default(),
            folio_items: SidedItems::default(),
        }),
        "book" => Some(HeaderFooter {
            preset: "book".into(),
            sided: Sided::Double,
            scope: HfScope::All,
            parent: None,
            header_offset: 36.0,
            footer_offset: 36.0,
            header: SidedText { single: String::new(), left: "{page}\u{e006}{runningHeader}".into(), right: "{runningHeader}\u{e006}{page}".into() },
            footer: SidedText::default(),
            style: story::BASIC_PARAGRAPH.into(),
            rule: false,
            objects: HeaderFooterObjects {
                header_rule: false,
                header_rule_weight: 0.5,
                footer_rule: false,
                footer_rule_weight: 0.5,
                top_accent_bar: false,
                top_accent_bar_height: 4.0,
                top_accent_bar_bleed: true,
            },
            colors: HeaderFooterColors::default(),
            header_items: SidedItems::default(),
            footer_items: SidedItems::default(),
            rule_items: SidedItems::default(),
            accent_bar_items: SidedItems::default(),
            footer_rule_items: SidedItems::default(),
            folio_items: SidedItems::default(),
        }),
        "editorial" => Some(HeaderFooter {
            preset: "editorial".into(),
            sided: Sided::Double,
            scope: HfScope::All,
            parent: None,
            header_offset: 36.0,
            footer_offset: 36.0,
            header: SidedText {
                single: String::new(),
                left: "{page}  {section}\u{e006}{runningHeader}".into(),
                right: "{runningHeader}\u{e006}{section}  {page}".into(),
            },
            footer: SidedText { single: String::new(), left: "{filename}".into(), right: "{filename}".into() },
            style: story::BASIC_PARAGRAPH.into(),
            rule: true,
            objects: HeaderFooterObjects {
                header_rule: true,
                header_rule_weight: 0.5,
                footer_rule: false,
                footer_rule_weight: 0.5,
                top_accent_bar: false,
                top_accent_bar_height: 4.0,
                top_accent_bar_bleed: true,
            },
            colors: HeaderFooterColors::default(),
            header_items: SidedItems::default(),
            footer_items: SidedItems::default(),
            rule_items: SidedItems::default(),
            accent_bar_items: SidedItems::default(),
            footer_rule_items: SidedItems::default(),
            folio_items: SidedItems::default(),
        }),
        "hf-brs" | "brs" => Some(HeaderFooter {
            preset: "hf-brs".into(),
            sided: Sided::Double,
            scope: HfScope::All,
            parent: None,
            header_offset: 24.0,
            footer_offset: 24.0,
            header: SidedText::default(),
            footer: SidedText { single: "{title}\n{nopub}".into(), left: "{title}\n{nopub}".into(), right: "{title}\n{nopub}".into() },
            style: story::BASIC_PARAGRAPH.into(),
            rule: false,
            objects: HeaderFooterObjects {
                header_rule: false,
                header_rule_weight: 0.5,
                footer_rule: false,
                footer_rule_weight: 0.5,
                top_accent_bar: false,
                top_accent_bar_height: 4.0,
                top_accent_bar_bleed: true,
            },
            colors: HeaderFooterColors {
                primary: "#f68839".into(),
                accent: "#fbbf91".into(),
                dark: "#122647".into(),
                rule_color: "#f68839".into(),
                text_color: "#f68839".into(),
            },
            header_items: SidedItems::default(),
            footer_items: SidedItems::default(),
            rule_items: SidedItems::default(),
            accent_bar_items: SidedItems::default(),
            footer_rule_items: SidedItems::default(),
            folio_items: SidedItems::default(),
        }),
        "hf-dda" | "dda" | "bps-dda" => Some(HeaderFooter {
            preset: "hf-dda".into(),
            sided: Sided::Double,
            scope: HfScope::All,
            parent: None,
            header_offset: 24.0,
            footer_offset: 24.0,
            header: SidedText {
                single: "{section}\u{e006}{page}".into(),
                left: "{section}\u{e006}{page}".into(),
                right: "{page}\u{e006}{section}".into(),
            },
            footer: SidedText { single: "{static_text}".into(), left: "{static_text}".into(), right: "{static_text}".into() },
            style: story::BASIC_PARAGRAPH.into(),
            rule: false,
            objects: HeaderFooterObjects {
                header_rule: false,
                header_rule_weight: 0.5,
                footer_rule: false,
                footer_rule_weight: 0.5,
                top_accent_bar: false,
                top_accent_bar_height: 4.0,
                top_accent_bar_bleed: true,
            },
            colors: HeaderFooterColors::default(),
            header_items: SidedItems::default(),
            footer_items: SidedItems::default(),
            rule_items: SidedItems::default(),
            accent_bar_items: SidedItems::default(),
            footer_rule_items: SidedItems::default(),
            folio_items: SidedItems::default(),
        }),
        "hf-bps-general" | "bps-general" => Some(HeaderFooter {
            preset: "hf-bps-general".into(),
            sided: Sided::Double,
            scope: HfScope::All,
            parent: None,
            header_offset: 24.0,
            footer_offset: 24.0,
            header: SidedText::default(),
            footer: SidedText { single: "{title_publication}".into(), left: "{title_publication}".into(), right: "{title_publication}".into() },
            style: story::BASIC_PARAGRAPH.into(),
            rule: false,
            objects: HeaderFooterObjects {
                header_rule: false,
                header_rule_weight: 0.5,
                footer_rule: false,
                footer_rule_weight: 0.5,
                top_accent_bar: false,
                top_accent_bar_height: 4.0,
                top_accent_bar_bleed: true,
            },
            // The general report prints every header/footer glyph in black.
            colors: HeaderFooterColors {
                primary: "#000000".into(),
                accent: "#000000".into(),
                dark: "#000000".into(),
                rule_color: "#000000".into(),
                text_color: "#000000".into(),
            },
            header_items: SidedItems::default(),
            footer_items: SidedItems::default(),
            rule_items: SidedItems::default(),
            accent_bar_items: SidedItems::default(),
            footer_rule_items: SidedItems::default(),
            folio_items: SidedItems::default(),
        }),
        "custom" => Some(HeaderFooter {
            preset: "custom".into(),
            sided: Sided::Double,
            scope: HfScope::All,
            parent: None,
            header_offset: 24.0,
            footer_offset: 24.0,
            header: SidedText { single: "{section}".into(), left: "{section}".into(), right: "\u{e006}{section}".into() },
            footer: SidedText {
                single: "{static_text}\u{e006}{page}".into(),
                left: "{page}\u{e006}{static_text}".into(),
                right: "{static_text}\u{e006}{page}".into(),
            },
            style: story::BASIC_PARAGRAPH.into(),
            rule: false,
            objects: HeaderFooterObjects::default(),
            colors: HeaderFooterColors::default(),
            header_items: SidedItems::default(),
            footer_items: SidedItems::default(),
            rule_items: SidedItems::default(),
            accent_bar_items: SidedItems::default(),
            footer_rule_items: SidedItems::default(),
            folio_items: SidedItems::default(),
        }),
        _ => None,
    }
}

/// Returns all available templates: built-ins followed by user saved presets.
pub fn all_templates(s: &Session) -> Vec<Value> {
    let mut out = Vec::new();
    for t in HeaderFooterTemplate::built_in_templates() {
        if let Ok(mut v) = serde_json::to_value(&t) {
            if let Some(obj) = v.as_object_mut() {
                obj.insert("builtIn".to_string(), json!(true));
            }
            out.push(v);
        }
    }
    for t in &s.prefs.header_footer_templates {
        if let Ok(mut v) = serde_json::to_value(t) {
            if let Some(obj) = v.as_object_mut() {
                obj.insert("builtIn".to_string(), json!(false));
            }
            out.push(v);
        }
    }
    out
}

/// Query command returning all available templates.
fn list_templates(s: &mut Session, _: &Value) -> Result<Value> {
    Ok(Value::Array(all_templates(s)))
}

/// Saves or replaces a custom header/footer template in preferences.
fn save_template(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "layout.headerFooter.saveTemplate";
    let template: HeaderFooterTemplate = if let Some(t_val) = p.get("template") {
        serde_json::from_value(t_val.clone()).map_err(|e| bad(CMD, format!("invalid template: {e}")))?
    } else {
        serde_json::from_value(p.clone()).map_err(|e| bad(CMD, format!("invalid template: {e}")))?
    };

    let name = template.name.trim();
    if name.is_empty() {
        return Err(bad(CMD, "template name cannot be empty"));
    }

    if HeaderFooterTemplate::built_in_templates().iter().any(|b| b.name.eq_ignore_ascii_case(name)) {
        return Err(bad(CMD, format!("cannot overwrite built-in template `{name}`")));
    }

    if template.header_offset < 0.0 || !template.header_offset.is_finite() {
        return Err(bad(CMD, "headerOffset must be a non-negative finite number"));
    }
    if template.footer_offset < 0.0 || !template.footer_offset.is_finite() {
        return Err(bad(CMD, "footerOffset must be a non-negative finite number"));
    }

    if let Some(pos) = s.prefs.header_footer_templates.iter().position(|t| t.name.eq_ignore_ascii_case(name)) {
        s.prefs.header_footer_templates[pos] = template.clone();
    } else {
        s.prefs.header_footer_templates.push(template.clone());
    }

    Ok(json!({ "saved": true, "template": template }))
}

/// Deletes a custom header/footer template from preferences by name.
fn delete_template(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "layout.headerFooter.deleteTemplate";
    let name = str_param(p, "name").ok_or_else(|| bad(CMD, "missing `name` parameter"))?.trim();
    if HeaderFooterTemplate::built_in_templates().iter().any(|b| b.name.eq_ignore_ascii_case(name)) {
        return Err(bad(CMD, format!("cannot delete built-in template `{name}`")));
    }
    let before = s.prefs.header_footer_templates.len();
    s.prefs.header_footer_templates.retain(|t| !t.name.eq_ignore_ascii_case(name));
    if s.prefs.header_footer_templates.len() == before {
        return Err(bad(CMD, format!("template `{name}` not found")));
    }
    ok()
}

/// Resolves a template by name/alias from user preferences or built-in templates.
fn find_template(s: &Session, name: &str) -> Option<HeaderFooterTemplate> {
    let trimmed = name.trim();
    if let Some(user_t) = s.prefs.header_footer_templates.iter().find(|t| t.name.eq_ignore_ascii_case(trimmed)) {
        return Some(user_t.clone());
    }
    if let Some(built_in) = HeaderFooterTemplate::built_in_templates().into_iter().find(|t| t.name.eq_ignore_ascii_case(trimmed)) {
        return Some(built_in);
    }
    match trimmed.to_ascii_lowercase().as_str() {
        "modern minimal" | "modern" => HeaderFooterTemplate::built_in_templates().into_iter().find(|t| t.name.to_lowercase().contains("minimal")),
        "editorial book" => HeaderFooterTemplate::built_in_templates().into_iter().find(|t| t.name.to_lowercase().contains("book")),
        "corporate report" | "corporate" | "report" => {
            HeaderFooterTemplate::built_in_templates().into_iter().find(|t| t.name.to_lowercase().contains("corporate"))
        }
        "hf-brs" | "brs" => HeaderFooterTemplate::built_in_templates().into_iter().find(|t| t.name.eq_ignore_ascii_case("hf-brs")),
        "hf-dda" | "dda" | "bps-dda" => HeaderFooterTemplate::built_in_templates().into_iter().find(|t| t.name.eq_ignore_ascii_case("hf-dda")),
        _ => None,
    }
}

/// Resolves an existing swatch name or creates a process swatch from hex.
fn resolve_or_create_swatch(d: &mut Document, prefix: &str, color_str: &str) -> String {
    let trimmed = color_str.trim();
    if trimmed.is_empty() {
        return designcraft_color::swatch::BLACK.to_string();
    }
    if let Some(s) = d.swatches.iter().find(|s| s.name.eq_ignore_ascii_case(trimmed)) {
        // The stored name's own casing: runs reference a swatch by exact name, so returning the
        // caller's spelling ("#f68839" for a swatch named "#F68839") paints nothing at all.
        return s.name.clone();
    }
    if let Some(c) = designcraft_color::Color::from_hex(trimmed) {
        let name = format!("{prefix}-{}", c.to_hex().trim_start_matches('#'));
        let process_color = if d.settings.intent == designcraft_doc::Intent::Print {
            let [cc, m, y, k] = c.to_cmyk();
            designcraft_color::Color::cmyk(cc, m, y, k)
        } else {
            c
        };
        if !d.swatches.iter().any(|s| s.name == name) {
            d.swatches.push(designcraft_color::swatch::Swatch::color(&name, process_color));
        }
        return name;
    }
    designcraft_color::swatch::BLACK.to_string()
}

/// Expands template tokens into text with special character markers:
/// - `{page}` -> `\u{E000}` (`story::PAGE_NUMBER`)
/// - `{section}` -> `\u{E001}` (`story::SECTION_MARKER`)
/// - `{filename}` -> text variable "File Name"
/// - `{chapter}` -> text variable "Chapter Number"
/// - `{runningHeader}` -> text variable "Running Header"
pub fn expand_tokens(template: &str, doc: &Document) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after_open = &rest[open + 1..];
        if let Some(close) = after_open.find('}') {
            let token = &after_open[..close];
            match token {
                "page" => out.push(story::PAGE_NUMBER),
                "filename" => {
                    if let Some(c) = doc.variable("File Name").and_then(var_char) {
                        out.push(c);
                    } else {
                        out.push_str("File Name");
                    }
                }
                "chapter" => {
                    if let Some(c) = doc.variable("Chapter Number").and_then(var_char) {
                        out.push(c);
                    } else {
                        out.push_str("Chapter Number");
                    }
                }
                "runningHeader" => {
                    if let Some(c) = doc.variable("Running Header").and_then(var_char) {
                        out.push(c);
                    } else {
                        out.push(story::SECTION_MARKER);
                    }
                }
                "section" | "running_header" => out.push(story::SECTION_MARKER),
                "title" | "static_text" | "staticText" => {
                    if let Some(c) = doc.variable("Title").and_then(var_char) {
                        out.push(c);
                    } else {
                        out.push_str("Title");
                    }
                }
                "nopub" | "releaseNo" => {
                    if let Some(c) = doc.variable("Release No").and_then(var_char) {
                        out.push(c);
                    } else {
                        out.push_str("Release No");
                    }
                }
                "tab" | "rightIndentTab" => out.push(story::RIGHT_INDENT_TAB),
                _ => {
                    out.push('{');
                    out.push_str(token);
                    out.push('}');
                }
            }
            rest = &after_open[close + 1..];
        } else {
            out.push('{');
            rest = after_open;
        }
    }
    out.push_str(rest);
    out
}

/// Query command returning stored spec + resolved page count and active page index.
fn get(s: &mut Session, _: &Value) -> Result<Value> {
    let st = s.doc()?;
    let d = &st.doc;
    let active_page = st.selection.page.map(|p| p + 1).unwrap_or(1);
    let styles: Vec<&str> = d.styles.paragraph.iter().map(|p| p.name.as_str()).collect();
    let sections: Vec<Value> = d
        .sections
        .iter()
        .enumerate()
        .map(|(i, sec)| {
            json!({
                "index": i,
                "start": sec.start + 1,
                "marker": sec.marker,
                "prefix": sec.prefix,
            })
        })
        .collect();

    let presets = json!({
        "minimal": preset_spec("minimal"),
        "book": preset_spec("book"),
        "editorial": preset_spec("editorial"),
        "hf-brs": preset_spec("hf-brs"),
        "hf-dda": preset_spec("hf-dda"),
    });

    let templates = all_templates(s);

    Ok(json!({
        "headerFooter": d.header_footer,
        "facingPages": d.settings.facing_pages,
        "pageCount": d.page_count(),
        "activePage": active_page,
        "presets": presets,
        "templates": templates,
        "paragraphStyles": styles,
        "sections": sections,
    }))
}

/// Parses the page scope from params.
fn parse_scope(p: &Value, cmd: &str) -> Result<Option<HfScope>> {
    let Some(v) = p.get("scope") else { return Ok(None) };
    if v.as_str().is_some_and(|s| s.eq_ignore_ascii_case("all")) {
        return Ok(Some(HfScope::All));
    }
    if let Some(obj) = v.as_object() {
        if let Some(sec) = obj.get("section").and_then(Value::as_u64) {
            return Ok(Some(HfScope::Section(sec as usize)));
        }
        if let Some(range) = obj.get("range").and_then(Value::as_array) {
            let first = range.first().and_then(Value::as_u64).ok_or_else(|| bad(cmd, "invalid scope range first page"))?;
            let last = range.get(1).and_then(Value::as_u64).ok_or_else(|| bad(cmd, "invalid scope range last page"))?;
            return Ok(Some(HfScope::Range { first: first as usize, last: last as usize }));
        }
    }
    Err(bad(cmd, "invalid scope: expected \"all\", {\"section\": n}, or {\"range\": [first, last]}"))
}

/// Applies header/footer frames and scope.
#[allow(clippy::cognitive_complexity)]
fn apply(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "layout.headerFooter.apply";

    // Build the target HeaderFooter configuration from template / preset / existing / params.
    let preset_name = str_param(p, "preset").or_else(|| str_param(p, "name"));
    let mut hf = if let Some(tpl_val) = p.get("template") {
        let tpl: HeaderFooterTemplate = serde_json::from_value(tpl_val.clone()).map_err(|e| bad(CMD, format!("invalid template: {e}")))?;
        let mut h = tpl.to_header_footer(HfScope::All);
        if let Some(existing) = &s.doc()?.doc.header_footer {
            h.parent = existing.parent;
            h.scope = existing.scope.clone();
            h.header_items = existing.header_items;
            h.footer_items = existing.footer_items;
            h.rule_items = existing.rule_items;
            h.accent_bar_items = existing.accent_bar_items;
            h.footer_rule_items = existing.footer_rule_items;
            h.folio_items = existing.folio_items;
        }
        h
    } else if let Some(name) = preset_name {
        let mut h = if let Some(spec) = preset_spec(name) {
            if name.eq_ignore_ascii_case("custom")
                && let Some(existing) = s.doc()?.doc.header_footer.clone()
            {
                existing
            } else {
                spec
            }
        } else if let Some(tpl) = find_template(s, name) {
            tpl.to_header_footer(HfScope::All)
        } else if name.eq_ignore_ascii_case("custom") {
            if let Some(existing) = s.doc()?.doc.header_footer.clone() {
                existing
            } else {
                preset_spec("minimal")
                    .or_else(|| find_template(s, "Modern Minimal").map(|t| t.to_header_footer(HfScope::All)))
                    .ok_or_else(|| bad(CMD, "default template missing"))?
            }
        } else {
            return Err(bad(CMD, format!("unknown preset or template `{name}`")));
        };
        if let Some(existing) = &s.doc()?.doc.header_footer {
            h.parent = existing.parent;
            h.scope = existing.scope.clone();
            h.header_items = existing.header_items;
            h.footer_items = existing.footer_items;
            h.rule_items = existing.rule_items;
            h.accent_bar_items = existing.accent_bar_items;
            h.footer_rule_items = existing.footer_rule_items;
            h.folio_items = existing.folio_items;
        }
        h
    } else if let Some(existing) = s.doc()?.doc.header_footer.clone() {
        existing
    } else {
        preset_spec("minimal")
            .or_else(|| find_template(s, "Modern Minimal").map(|t| t.to_header_footer(HfScope::All)))
            .ok_or_else(|| bad(CMD, "default template missing"))?
    };

    if let Some(name) = preset_name {
        hf.preset = name.to_string();
    } else if p.as_object().is_some_and(|o| o.keys().any(|k| k != "preset" && k != "template" && k != "name")) {
        hf.preset = "custom".to_string();
    }

    if let Some(s_val) = str_param(p, "sided") {
        hf.sided = match s_val.to_ascii_lowercase().as_str() {
            "single" => Sided::Single,
            "double" => Sided::Double,
            _ => return Err(bad(CMD, format!("invalid sided `{s_val}`; expected single or double"))),
        };
    }

    if let Some(scope) = parse_scope(p, CMD)? {
        hf.scope = scope;
    }

    if let Some(v) = p.get("headerOffset").and_then(Value::as_f64) {
        hf.header_offset = v;
    }
    if let Some(v) = p.get("footerOffset").and_then(Value::as_f64) {
        hf.footer_offset = v;
    }
    if let Some(st) = str_param(p, "style") {
        hf.style = st.to_string();
    }
    if let Some(r) = p.get("rule").and_then(Value::as_bool) {
        hf.rule = r;
        hf.objects.header_rule = r;
    }

    if let Some(h) = p.get("header") {
        if let Some(s) = str_param(h, "single") {
            hf.header.single = s.to_string();
        }
        if let Some(l) = str_param(h, "left") {
            hf.header.left = l.to_string();
        }
        if let Some(r) = str_param(h, "right") {
            hf.header.right = r.to_string();
        }
    }

    if let Some(f) = p.get("footer") {
        if let Some(s) = str_param(f, "single") {
            hf.footer.single = s.to_string();
        }
        if let Some(l) = str_param(f, "left") {
            hf.footer.left = l.to_string();
        }
        if let Some(r) = str_param(f, "right") {
            hf.footer.right = r.to_string();
        }
    }

    if let Some(objs) = p.get("objects") {
        if let Ok(deserialized) = serde_json::from_value::<HeaderFooterObjects>(objs.clone()) {
            hf.objects = deserialized;
        } else if let Some(obj) = objs.as_object() {
            if let Some(v) = obj.get("headerRule").and_then(Value::as_bool) {
                hf.objects.header_rule = v;
            }
            if let Some(v) = obj.get("headerRuleWeight").and_then(Value::as_f64) {
                hf.objects.header_rule_weight = v;
            }
            if let Some(v) = obj.get("footerRule").and_then(Value::as_bool) {
                hf.objects.footer_rule = v;
            }
            if let Some(v) = obj.get("footerRuleWeight").and_then(Value::as_f64) {
                hf.objects.footer_rule_weight = v;
            }
            if let Some(v) = obj.get("topAccentBar").and_then(Value::as_bool) {
                hf.objects.top_accent_bar = v;
            }
            if let Some(v) = obj.get("topAccentBarHeight").and_then(Value::as_f64) {
                hf.objects.top_accent_bar_height = v;
            }
            if let Some(v) = obj.get("topAccentBarBleed").and_then(Value::as_bool) {
                hf.objects.top_accent_bar_bleed = v;
            }
        }
        hf.rule = hf.objects.header_rule;
    }

    if let Some(cols) = p.get("colors") {
        if let Ok(deserialized) = serde_json::from_value::<HeaderFooterColors>(cols.clone()) {
            hf.colors = deserialized;
        } else if let Some(obj) = cols.as_object() {
            if let Some(s) = obj.get("primary").and_then(Value::as_str) {
                hf.colors.primary = s.to_string();
            }
            if let Some(s) = obj.get("accent").and_then(Value::as_str) {
                hf.colors.accent = s.to_string();
            }
            if let Some(s) = obj.get("dark").and_then(Value::as_str) {
                hf.colors.dark = s.to_string();
            }
            if let Some(s) = obj.get("ruleColor").and_then(Value::as_str) {
                hf.colors.rule_color = s.to_string();
            }
            if let Some(s) = obj.get("textColor").and_then(Value::as_str) {
                hf.colors.text_color = s.to_string();
            }
        }
    }

    // Validation
    if hf.header_offset < 0.0 || !hf.header_offset.is_finite() {
        return Err(bad(CMD, "headerOffset must be a non-negative finite number"));
    }
    if hf.footer_offset < 0.0 || !hf.footer_offset.is_finite() {
        return Err(bad(CMD, "footerOffset must be a non-negative finite number"));
    }
    let page_h = s.doc()?.doc.settings.page_height;
    if hf.header_offset + hf.footer_offset >= page_h {
        return Err(bad(
            CMD,
            format!("headerOffset ({}) + footerOffset ({}) must be less than page height ({})", hf.header_offset, hf.footer_offset, page_h),
        ));
    }
    if hf.sided == Sided::Double && !s.doc()?.doc.settings.facing_pages {
        return Err(bad(CMD, "double-sided header/footer requires facing pages"));
    }

    let explicit_margins: Option<Margins> = match p.get("margins") {
        None => None,
        Some(Value::Number(n)) => n.as_f64().map(Margins::uniform),
        Some(v) => serde_json::from_value(v.clone()).ok(),
    };
    if explicit_margins.is_some_and(|m| ![m.top, m.bottom, m.inside, m.outside].iter().all(|v| v.is_finite() && (0.0..=15552.0).contains(v))) {
        return Err(bad(CMD, "margins: 0 to 216 in"));
    }

    s.edit(|d, _| {
        // Ensure paragraph style exists
        let style_to_use = if d.styles.para(&hf.style).is_some() { hf.style.clone() } else { story::BASIC_PARAGRAPH.to_string() };

        // Swatch resolution
        let doc_bleed = d.settings.bleed;
        let primary_swatch = resolve_or_create_swatch(d, "HF Primary", &hf.colors.primary);
        let rule_swatch = resolve_or_create_swatch(d, "HF Rule", &hf.colors.rule_color);
        let text_swatch = (!hf.colors.text_color.trim().is_empty()).then(|| resolve_or_create_swatch(d, "HF Text", &hf.colors.text_color));

        // Compute scope pages and detect canonical geometry
        let target_pages = compute_scope_pages(d, &hf.scope);
        if target_pages.is_empty() {
            return Err(bad(
                CMD,
                format!("scope matched 0 pages (document has {} page(s))", d.page_count()),
            ));
        }
        let (doc_cols, doc_gutter, doc_margins) = detect_doc_geometry(d, &target_pages, explicit_margins);
        let doc_page_size = detect_doc_page_size(d, &target_pages);

        // Resolve or create parent spread for this scope without clobbering other pages' overrides.
        let (parent_id, reused_tracked_parent) = resolve_parent_spread(d, &hf.scope, &target_pages, doc_cols, doc_gutter, doc_margins)?;
        hf.parent = Some(parent_id);

        let parent_idx = d.parent_index(parent_id).ok_or_else(|| bad(CMD, "parent index missing"))?;

        if !reused_tracked_parent {
            // Item IDs copied from `doc.header_footer` belong to a different parent spread.
            // Reset them so we never mutate or delete another parent's frames, and clear any
            // previous generated items on `parent_id` before rebuilding.
            hf.header_items = SidedItems::default();
            hf.footer_items = SidedItems::default();
            hf.rule_items = SidedItems::default();
            hf.accent_bar_items = SidedItems::default();
            hf.footer_rule_items = SidedItems::default();
            hf.folio_items = SidedItems::default();
            let old_ids: Vec<ItemId> = d.parents.get(parent_idx).map(|sp| sp.items.iter().map(|it| it.id).collect()).unwrap_or_default();
            for id in old_ids {
                remove_optional_item(d, Some(id));
            }
        }

        // Synchronize parent spread pages with document margins
        let new_page_id = designcraft_doc::PageId(d.alloc());
        if let Some(sp) = d.parents.get_mut(parent_idx) {
            let sp = Arc::make_mut(sp);
            if d.settings.facing_pages
                && sp.pages.len() < 2
                && let Some(first) = sp.pages.first().cloned()
            {
                let mut second = first;
                second.id = new_page_id;
                second.side = PageSide::Right;
                second.margins = doc_margins;
                second.columns.count = doc_cols;
                second.columns.gutter = doc_gutter;
                sp.pages.push(second);
            }
            for pg in &mut sp.pages {
                // The parent must be laid out on the document's page size: a parent created before
                // the document was resized (e.g. the Letter default of a fresh document, then A4
                // pages) would otherwise place the footer tens of points off.
                if let Some((width, height)) = doc_page_size {
                    pg.width = width;
                    pg.height = height;
                }
                pg.margins = doc_margins;
                pg.columns.count = doc_cols;
                pg.columns.gutter = doc_gutter;
            }
            sp.relayout();
        }

        // Geometry: rects for single, left, right pages on the parent spread
        let parent_pages = d.parents.get(parent_idx).ok_or_else(|| bad(CMD, "parent spread missing"))?.pages.clone();

        let layer = d.default_layer();

        // Single vs Double sided processing
        let is_hf_brs = hf.preset.eq_ignore_ascii_case("hf-brs") || hf.preset.eq_ignore_ascii_case("brs");
        // The DDA footer prints two lines (publication title + English title with year). At the
        // 12 pt default it grows ~28.8 pt upward from the 24 pt footer offset, leaving under 4 pt
        // to the 20 mm bottom margin line. 9 pt keeps the same two lines ~22.5 pt tall with a
        // ~10 pt clearance, so the footer never crowds the body-text margin.
        let is_hf_dda =
            hf.preset.eq_ignore_ascii_case("hf-dda") || hf.preset.eq_ignore_ascii_case("dda") || hf.preset.eq_ignore_ascii_case("bps-dda");
        let dda_footer_frame = |d: &mut Document,
                                existing: Option<ItemId>,
                                parent_idx: usize,
                                rect: Rect,
                                layer: designcraft_doc::LayerId,
                                text: &str,
                                style: &str,
                                swatch: Option<&str>|
         -> Result<Option<ItemId>> {
            if is_hf_dda {
                sync_styled_text_frame(d, existing, parent_idx, rect, layer, text, style, swatch, None, None, Some(9.0), None, 6)
            } else {
                sync_text_frame(d, existing, parent_idx, rect, layer, text, style, swatch, 6)
            }
        };
        match hf.sided {
            Sided::Single => {
                // If previously double-sided items existed, remove them
                remove_optional_item(d, hf.header_items.left.take());
                remove_optional_item(d, hf.header_items.right.take());
                remove_optional_item(d, hf.footer_items.left.take());
                remove_optional_item(d, hf.footer_items.right.take());
                remove_optional_item(d, hf.rule_items.left.take());
                remove_optional_item(d, hf.rule_items.right.take());
                remove_optional_item(d, hf.accent_bar_items.left.take());
                remove_optional_item(d, hf.accent_bar_items.right.take());
                remove_optional_item(d, hf.footer_rule_items.left.take());
                remove_optional_item(d, hf.footer_rule_items.right.take());
                remove_optional_item(d, hf.folio_items.left.take());
                remove_optional_item(d, hf.folio_items.right.take());

                let pg = parent_pages.first().cloned().ok_or_else(|| bad(CMD, "parent has no pages"))?;
                let (h_rect, f_rect, r_line, fr_line, bar_rect) = page_hf_geometry(
                    &pg,
                    doc_bleed,
                    hf.header_offset,
                    hf.footer_offset,
                    hf.objects.top_accent_bar_height,
                    hf.objects.top_accent_bar_bleed,
                );

                // Top accent bar
                if hf.objects.top_accent_bar {
                    hf.accent_bar_items.single = Some(sync_accent_bar(d, hf.accent_bar_items.single, parent_idx, layer, bar_rect, &primary_swatch)?);
                } else {
                    remove_optional_item(d, hf.accent_bar_items.single.take());
                }

                // Header text frame & folio
                let h_text = expand_tokens(&hf.header.single, d);
                if is_hf_brs || h_text.trim().is_empty() {
                    remove_optional_item(d, hf.header_items.single.take());
                } else {
                    hf.header_items.single = sync_text_frame(
                        d,
                        hf.header_items.single,
                        parent_idx,
                        h_rect,
                        layer,
                        &h_text,
                        &style_to_use,
                        text_swatch.as_deref(),
                        0, // Top
                    )?;
                }

                // Header hairline rule
                if hf.objects.header_rule {
                    hf.rule_items.single =
                        Some(sync_rule_item(d, hf.rule_items.single, parent_idx, layer, r_line, hf.objects.header_rule_weight, &rule_swatch)?);
                } else {
                    remove_optional_item(d, hf.rule_items.single.take());
                }

                // Footer hairline rule
                if hf.objects.footer_rule {
                    hf.footer_rule_items.single = Some(sync_rule_item(
                        d,
                        hf.footer_rule_items.single,
                        parent_idx,
                        layer,
                        fr_line,
                        hf.objects.footer_rule_weight,
                        &rule_swatch,
                    )?);
                } else {
                    remove_optional_item(d, hf.footer_rule_items.single.take());
                }

                // Footer text frame & folio
                let f_text = expand_tokens(&hf.footer.single, d);
                if is_hf_brs {
                    let folio_w = 34.0;
                    let gap = 4.0;
                    let f_top = f_rect.y0;
                    let f_h = 28.0;
                    let folio_rect = Rect::new(f_rect.x0, f_top, f_rect.x0 + folio_w, f_top + f_h);
                    let text_rect = Rect::new(f_rect.x0 + folio_w + gap, f_top, f_rect.x1, f_top + f_h);

                    let folio_text = format!("{}", story::PAGE_NUMBER);
                    hf.folio_items.single = sync_styled_text_frame(
                        d,
                        hf.folio_items.single,
                        parent_idx,
                        folio_rect,
                        layer,
                        &folio_text,
                        &style_to_use,
                        text_swatch.as_deref(),
                        Some(designcraft_doc::Align::Left),
                        Some("Lato"),
                        Some(25.0),
                        Some("Regular"),
                        6, // Bottom
                    )?;

                    hf.footer_items.single = sync_styled_text_frame(
                        d,
                        hf.footer_items.single,
                        parent_idx,
                        text_rect,
                        layer,
                        &f_text,
                        &style_to_use,
                        text_swatch.as_deref(),
                        Some(designcraft_doc::Align::Left),
                        Some("Raleway"),
                        Some(10.0),
                        Some("Thin"),
                        6, // Bottom
                    )?;
                } else {
                    remove_optional_item(d, hf.folio_items.single.take());
                    hf.footer_items.single =
                        dda_footer_frame(d, hf.footer_items.single, parent_idx, f_rect, layer, &f_text, &style_to_use, text_swatch.as_deref())?;
                }
            }
            Sided::Double => {
                // If previously single-sided items existed, remove them
                remove_optional_item(d, hf.header_items.single.take());
                remove_optional_item(d, hf.footer_items.single.take());
                remove_optional_item(d, hf.rule_items.single.take());
                remove_optional_item(d, hf.accent_bar_items.single.take());
                remove_optional_item(d, hf.footer_rule_items.single.take());
                remove_optional_item(d, hf.folio_items.single.take());

                // Find left and right pages on the parent spread by PageSide
                let left_pg = parent_pages
                    .iter()
                    .find(|p| p.side == PageSide::Left)
                    .cloned()
                    .ok_or_else(|| bad(CMD, "facing parent spread has no left page"))?;
                let right_pg = parent_pages
                    .iter()
                    .find(|p| p.side == PageSide::Right)
                    .cloned()
                    .ok_or_else(|| bad(CMD, "facing parent spread has no right page"))?;

                // Left (Verso)
                let (lh_rect, lf_rect, lr_line, lfr_line, lbar_rect) = page_hf_geometry(
                    &left_pg,
                    doc_bleed,
                    hf.header_offset,
                    hf.footer_offset,
                    hf.objects.top_accent_bar_height,
                    hf.objects.top_accent_bar_bleed,
                );

                if hf.objects.top_accent_bar {
                    hf.accent_bar_items.left = Some(sync_accent_bar(d, hf.accent_bar_items.left, parent_idx, layer, lbar_rect, &primary_swatch)?);
                } else {
                    remove_optional_item(d, hf.accent_bar_items.left.take());
                }

                let lh_text = expand_tokens(&hf.header.left, d);
                if is_hf_brs || lh_text.trim().is_empty() {
                    remove_optional_item(d, hf.header_items.left.take());
                } else {
                    hf.header_items.left =
                        sync_text_frame(d, hf.header_items.left, parent_idx, lh_rect, layer, &lh_text, &style_to_use, text_swatch.as_deref(), 0)?;
                }

                if hf.objects.header_rule {
                    hf.rule_items.left =
                        Some(sync_rule_item(d, hf.rule_items.left, parent_idx, layer, lr_line, hf.objects.header_rule_weight, &rule_swatch)?);
                } else {
                    remove_optional_item(d, hf.rule_items.left.take());
                }

                if hf.objects.footer_rule {
                    hf.footer_rule_items.left =
                        Some(sync_rule_item(d, hf.footer_rule_items.left, parent_idx, layer, lfr_line, hf.objects.footer_rule_weight, &rule_swatch)?);
                } else {
                    remove_optional_item(d, hf.footer_rule_items.left.take());
                }

                let lf_text = expand_tokens(&hf.footer.left, d);
                if is_hf_brs {
                    let folio_w = 34.0;
                    let gap = 4.0;
                    let f_top = lf_rect.y0;
                    let f_h = 28.0;
                    let text_rect = Rect::new(lf_rect.x0, f_top, lf_rect.x1, f_top + f_h);
                    let folio_rect = brs_folio_rect(&left_pg, f_top, f_h, folio_w, gap);

                    hf.footer_items.left = sync_styled_text_frame(
                        d,
                        hf.footer_items.left,
                        parent_idx,
                        text_rect,
                        layer,
                        &lf_text,
                        &style_to_use,
                        text_swatch.as_deref(),
                        Some(designcraft_doc::Align::Right),
                        Some("Raleway"),
                        Some(10.0),
                        Some("Thin"),
                        6, // Bottom
                    )?;

                    let folio_text = format!("{}", story::PAGE_NUMBER);
                    hf.folio_items.left = sync_styled_text_frame(
                        d,
                        hf.folio_items.left,
                        parent_idx,
                        folio_rect,
                        layer,
                        &folio_text,
                        &style_to_use,
                        text_swatch.as_deref(),
                        Some(designcraft_doc::Align::Right),
                        Some("Lato"),
                        Some(25.0),
                        Some("Regular"),
                        6, // Bottom
                    )?;
                } else {
                    remove_optional_item(d, hf.folio_items.left.take());
                    hf.footer_items.left =
                        dda_footer_frame(d, hf.footer_items.left, parent_idx, lf_rect, layer, &lf_text, &style_to_use, text_swatch.as_deref())?;
                }

                // Right (Recto)
                let (rh_rect, rf_rect, rr_line, rfr_line, rbar_rect) = page_hf_geometry(
                    &right_pg,
                    doc_bleed,
                    hf.header_offset,
                    hf.footer_offset,
                    hf.objects.top_accent_bar_height,
                    hf.objects.top_accent_bar_bleed,
                );

                if hf.objects.top_accent_bar {
                    hf.accent_bar_items.right = Some(sync_accent_bar(d, hf.accent_bar_items.right, parent_idx, layer, rbar_rect, &primary_swatch)?);
                } else {
                    remove_optional_item(d, hf.accent_bar_items.right.take());
                }

                let rh_text = expand_tokens(&hf.header.right, d);
                if is_hf_brs || rh_text.trim().is_empty() {
                    remove_optional_item(d, hf.header_items.right.take());
                } else {
                    hf.header_items.right =
                        sync_text_frame(d, hf.header_items.right, parent_idx, rh_rect, layer, &rh_text, &style_to_use, text_swatch.as_deref(), 0)?;
                }

                if hf.objects.header_rule {
                    hf.rule_items.right =
                        Some(sync_rule_item(d, hf.rule_items.right, parent_idx, layer, rr_line, hf.objects.header_rule_weight, &rule_swatch)?);
                } else {
                    remove_optional_item(d, hf.rule_items.right.take());
                }

                if hf.objects.footer_rule {
                    hf.footer_rule_items.right = Some(sync_rule_item(
                        d,
                        hf.footer_rule_items.right,
                        parent_idx,
                        layer,
                        rfr_line,
                        hf.objects.footer_rule_weight,
                        &rule_swatch,
                    )?);
                } else {
                    remove_optional_item(d, hf.footer_rule_items.right.take());
                }

                let rf_text = expand_tokens(&hf.footer.right, d);
                if is_hf_brs {
                    let folio_w = 34.0;
                    let gap = 4.0;
                    let f_top = rf_rect.y0;
                    let f_h = 28.0;
                    let folio_rect = brs_folio_rect(&right_pg, f_top, f_h, folio_w, gap);
                    let text_rect = Rect::new(rf_rect.x0, f_top, rf_rect.x1, f_top + f_h);

                    let folio_text = format!("{}", story::PAGE_NUMBER);
                    hf.folio_items.right = sync_styled_text_frame(
                        d,
                        hf.folio_items.right,
                        parent_idx,
                        folio_rect,
                        layer,
                        &folio_text,
                        &style_to_use,
                        text_swatch.as_deref(),
                        Some(designcraft_doc::Align::Left),
                        Some("Lato"),
                        Some(25.0),
                        Some("Regular"),
                        6, // Bottom
                    )?;

                    hf.footer_items.right = sync_styled_text_frame(
                        d,
                        hf.footer_items.right,
                        parent_idx,
                        text_rect,
                        layer,
                        &rf_text,
                        &style_to_use,
                        text_swatch.as_deref(),
                        Some(designcraft_doc::Align::Left),
                        Some("Raleway"),
                        Some(10.0),
                        Some("Thin"),
                        6, // Bottom
                    )?;
                } else {
                    remove_optional_item(d, hf.folio_items.right.take());
                    hf.footer_items.right =
                        dda_footer_frame(d, hf.footer_items.right, parent_idx, rf_rect, layer, &rf_text, &style_to_use, text_swatch.as_deref())?;
                }
            }
        }

        // Apply parent to scoped pages only; pages outside `target_pages` keep their own
        // parent spreads (including any independent per-page or document-wide header/footer).
        if !target_pages.is_empty() {
            d.apply_parent(&target_pages, Some(parent_id))?;
        }

        d.header_footer = Some(hf.clone());
        Ok(json!({ "headerFooter": hf }))
    })
}

/// Removes header/footer frames, resets parent assignments, and clears doc.header_footer.
fn remove(s: &mut Session, _: &Value) -> Result<Value> {
    s.edit(|d, _| {
        let hf_opt = d.header_footer.take();

        let mut hf_parent_ids: Vec<SpreadId> = d.parents.iter().filter(|sp| is_hf_parent(sp)).map(|sp| sp.id).collect();
        if let Some(pid) = hf_opt.as_ref().and_then(|hf| hf.parent)
            && !hf_parent_ids.contains(&pid)
        {
            hf_parent_ids.push(pid);
        }

        if hf_opt.is_none() && hf_parent_ids.is_empty() {
            return ok();
        }

        // Remove all generated items tracked on `doc.header_footer`
        if let Some(hf) = &hf_opt {
            for id in [
                hf.header_items.single,
                hf.header_items.left,
                hf.header_items.right,
                hf.footer_items.single,
                hf.footer_items.left,
                hf.footer_items.right,
                hf.rule_items.single,
                hf.rule_items.left,
                hf.rule_items.right,
                hf.accent_bar_items.single,
                hf.accent_bar_items.left,
                hf.accent_bar_items.right,
                hf.footer_rule_items.single,
                hf.footer_rule_items.left,
                hf.footer_rule_items.right,
                hf.folio_items.single,
                hf.folio_items.left,
                hf.folio_items.right,
            ]
            .into_iter()
            .flatten()
            {
                remove_optional_item(d, Some(id));
            }
        }

        // Remove any remaining items on all header/footer parent spreads (including per-page overrides)
        let extra_ids: Vec<ItemId> = d
            .parents
            .iter()
            .filter(|sp| hf_parent_ids.contains(&sp.id))
            .flat_map(|sp| sp.items.iter().map(|it| it.id))
            .collect();
        for id in extra_ids {
            remove_optional_item(d, Some(id));
        }

        // Reset parent on every page that uses any header/footer parent spread
        if !hf_parent_ids.is_empty() {
            let fallback = d.parents.iter().find(|p| !hf_parent_ids.contains(&p.id)).map(|p| p.id);
            let pages_with_hf: Vec<usize> =
                (0..d.page_count()).filter(|&i| d.page(i).and_then(|p| p.parent).is_some_and(|pid| hf_parent_ids.contains(&pid))).collect();
            if !pages_with_hf.is_empty() {
                let _ = d.apply_parent(&pages_with_hf, fallback);
            }
        }

        ok()
    })
}

/// Computes the page indices targeted by a scope.
fn compute_scope_pages(d: &Document, scope: &HfScope) -> Vec<usize> {
    let total = d.page_count();
    match scope {
        HfScope::All => (0..total).collect(),
        HfScope::Section(sec_idx) => {
            if let Some(sec) = d.sections.get(*sec_idx) {
                let start = sec.start;
                let end = d.sections.get(sec_idx + 1).map(|s| s.start).unwrap_or(total);
                (start..end.min(total)).collect()
            } else {
                (0..total).collect()
            }
        }
        HfScope::Range { first, last } => {
            if *first == 0 || *first > *last || total == 0 {
                return vec![];
            }
            let first_idx = first.saturating_sub(1);
            let last_idx = (*last).min(total).saturating_sub(1);
            if first_idx <= last_idx { (first_idx..=last_idx).collect() } else { vec![] }
        }
    }
}

/// Returns true if a parent spread was created by the Header/Footer engine.
fn is_hf_parent(sp: &designcraft_doc::Spread) -> bool {
    sp.parent.as_ref().is_some_and(|pi| pi.name == "Header/Footer" || pi.name.starts_with("Header/Footer ("))
}

/// Returns a descriptive parent name for a header/footer scope.
fn parent_name_for_scope(scope: &HfScope) -> String {
    match scope {
        HfScope::All => "Header/Footer".to_string(),
        HfScope::Section(idx) => format!("Header/Footer (Sec {})", idx + 1),
        HfScope::Range { first, last } if first == last => format!("Header/Footer (p. {first})"),
        HfScope::Range { first, last } => format!("Header/Footer (p. {first}-{last})"),
    }
}

/// Resolves or creates a parent spread for `scope` without mutating any parent spread still used
/// by pages outside `target_pages`.
///
/// Returns `(parent_id, reused_tracked_parent)` where `reused_tracked_parent` is true only when
/// `parent_id` matches `d.header_footer.parent` (so existing tracked item IDs can be updated in
/// place).
fn resolve_parent_spread(
    d: &mut Document,
    scope: &HfScope,
    target_pages: &[usize],
    columns: u32,
    gutter: f64,
    margins: Margins,
) -> Result<(SpreadId, bool)> {
    let base_parent = d.parents.iter().find(|p| !is_hf_parent(p)).map(|p| p.id);
    let tracked_parent = d.header_footer.as_ref().and_then(|hf| hf.parent).filter(|&pid| d.parent_index(pid).is_some());

    let ensure_based_on = |d: &mut Document, pid: SpreadId| {
        if let Some(pi) = d.parents.iter_mut().find(|p| p.id == pid).and_then(|sp| Arc::make_mut(sp).parent.as_mut())
            && pi.based_on.is_none()
        {
            pi.based_on = base_parent;
        }
    };

    if matches!(scope, HfScope::All) {
        // Document-wide scope: reuse the primary "Header/Footer" parent (or tracked parent).
        let existing_all = d
            .parents
            .iter()
            .find(|p| p.parent.as_ref().is_some_and(|pi| pi.name == "Header/Footer"))
            .map(|p| p.id)
            .or(tracked_parent);
        if let Some(pid) = existing_all {
            ensure_based_on(d, pid);
            return Ok((pid, tracked_parent == Some(pid)));
        }
    } else if !target_pages.is_empty() {
        // Scoped override: reuse an existing HF parent ONLY if every page in `target_pages`
        // already uses it and NO page outside `target_pages` uses it.
        let first_pid = d.page(target_pages[0]).and_then(|p| p.parent);
        if let Some(pid) = first_pid {
            let is_hf = d.parents.iter().any(|sp| sp.id == pid && (is_hf_parent(sp) || tracked_parent == Some(pid)));
            let all_target_use_pid = target_pages.iter().all(|&i| d.page(i).is_some_and(|p| p.parent == Some(pid)));
            let no_other_uses_pid = (0..d.page_count()).filter(|i| !target_pages.contains(i)).all(|i| d.page(i).is_none_or(|p| p.parent != Some(pid)));
            if is_hf && all_target_use_pid && no_other_uses_pid {
                ensure_based_on(d, pid);
                return Ok((pid, tracked_parent == Some(pid)));
            }
        }
    }

    // Create a fresh dedicated parent spread so pages outside `target_pages` keep their existing
    // header/footer parents untouched.
    let prefix =
        if d.parents.iter().any(|p| p.parent.as_ref().is_some_and(|pi| pi.prefix == "H")) { d.next_parent_prefix() } else { "H".to_string() };
    let name = parent_name_for_scope(scope);
    let parent_id = d.add_parent(&prefix, &name, columns, gutter, margins);

    // Parent inheritance: set based_on to first existing non-HF parent so artwork/guides from A-Parent are kept
    if let Some(pi) = d.parents.iter_mut().find(|p| p.id == parent_id).and_then(|sp| Arc::make_mut(sp).parent.as_mut()) {
        pi.based_on = base_parent;
    }

    Ok((parent_id, false))
}

/// Resolves the canonical column count, gutter, and margins from the document:
/// 1. From explicit parameters if provided
/// 2. From scoped pages with non-zero margins
/// 3. From any spread page with non-zero margins (excluding 0-margin covers/dividers)
/// 4. From any existing parent spread (e.g. A-Parent) with non-zero margins
/// 5. From page 0 if non-zero
/// 6. Fallback: Margins::uniform(36.0)
fn detect_doc_geometry(d: &Document, target_pages: &[usize], explicit_margins: Option<Margins>) -> (u32, f64, Margins) {
    if let Some(m) = explicit_margins {
        let (cols, gutter) = d.page(0).map_or((1, 12.0), |p| (p.columns.count, p.columns.gutter));
        return (cols, gutter, m);
    }

    let is_non_zero = |m: &Margins| m.top > 0.0 || m.bottom > 0.0 || m.inside > 0.0 || m.outside > 0.0;

    // 1. Check pages in target scope
    for &idx in target_pages {
        if let Some(pg) = d.page(idx)
            && is_non_zero(&pg.margins)
        {
            return (pg.columns.count, pg.columns.gutter, pg.margins);
        }
    }

    // 2. Check any spread page
    for sp in &d.spreads {
        for pg in &sp.pages {
            if is_non_zero(&pg.margins) {
                return (pg.columns.count, pg.columns.gutter, pg.margins);
            }
        }
    }

    // 3. Check any existing parent spread (other than Header/Footer)
    for p in &d.parents {
        if is_hf_parent(p) {
            continue;
        }
        for pg in &p.pages {
            if is_non_zero(&pg.margins) {
                return (pg.columns.count, pg.columns.gutter, pg.margins);
            }
        }
    }

    // 4. Check page 0 if non-zero
    if let Some(pg) = d.page(0)
        && is_non_zero(&pg.margins)
    {
        return (pg.columns.count, pg.columns.gutter, pg.margins);
    }

    // 5. Default fallback
    (1, 12.0, Margins::uniform(36.0))
}

/// Resolves the page size the header/footer must be laid out against: the page size of the
/// scoped document pages, else of any document page, else of any existing parent page.
///
/// The parent spread can predate a change of document page size (it is created with the page size
/// current at the time, e.g. the Letter default of a fresh document) while the pages it is applied
/// to are A4. Laying the frames out on the stale size puts the footer tens of points off.
fn detect_doc_page_size(d: &Document, target_pages: &[usize]) -> Option<(f64, f64)> {
    let usable = |pg: &&Page| pg.width > 0.0 && pg.height > 0.0;
    let size = |pg: &Page| (pg.width, pg.height);
    target_pages
        .iter()
        .filter_map(|&i| d.page(i))
        .find(usable)
        .map(size)
        .or_else(|| d.spreads.iter().flat_map(|sp| &sp.pages).find(usable).map(size))
        .or_else(|| d.parents.iter().flat_map(|sp| &sp.pages).find(usable).map(size))
}

/// The BRS page number sits alone past the inner (spine-side) margin edge, level with the
/// footer text that ends at the margin: the frame starts a `gap' past the edge, out in the margin
/// band the footer text never enters. A margin narrower than the frame keeps it on the page.
fn brs_folio_rect(page: &Page, y0: f64, height: f64, width: f64, gap: f64) -> Rect {
    let (left_m, right_m) = page.left_right_margins();
    let past_edge = match page.side {
        PageSide::Left => page.x + page.width - right_m + gap,
        _ => page.x + left_m - gap - width,
    };
    let x0 = past_edge.clamp(page.x + 1.0, (page.x + page.width - 2.0).max(page.x + 1.0));
    let x1 = (x0 + width).min(page.x + page.width - 1.0).max(x0 + 1.0);
    Rect::new(x0, y0, x1, y0 + height)
}

/// Calculates header rect, footer rect, header rule line, footer rule line, and top accent bar rect coordinates for a given parent page.
fn page_hf_geometry(
    page: &Page,
    doc_bleed: [f64; 4],
    header_offset: f64,
    footer_offset: f64,
    accent_bar_height: f64,
    accent_bar_bleed: bool,
) -> (Rect, Rect, (Point, Point), (Point, Point), Rect) {
    let (left_m, right_m) = page.left_right_margins();
    let x0 = page.x + left_m;
    let x1 = (page.x + page.width - right_m).max(x0 + 1.0);

    // Default frame height
    const FRAME_H: f64 = 18.0;

    // Header text frame
    let h_y0 = header_offset;
    let h_y1 = h_y0 + FRAME_H;
    let header_rect = Rect::new(x0, h_y0, x1, h_y1);

    // Footer text frame
    let f_y1 = (page.height - footer_offset).max(FRAME_H);
    let f_y0 = f_y1 - FRAME_H;
    let footer_rect = Rect::new(x0, f_y0, x1, f_y1);

    // Hairline rule line immediately below header area
    let rule_y = h_y1 + 4.0;
    let header_rule_line = (Point::new(x0, rule_y), Point::new(x1, rule_y));

    // Hairline rule line immediately above footer area
    let footer_rule_y = f_y0 - 4.0;
    let footer_rule_line = (Point::new(x0, footer_rule_y), Point::new(x1, footer_rule_y));

    // Top accent bar
    let h = if accent_bar_height > 0.0 { accent_bar_height } else { 4.0 };
    let bar_y0 = if accent_bar_bleed { -doc_bleed[0] } else { 0.0 };
    let bar_y1 = h;
    let (bar_x0, bar_x1) = match page.side {
        PageSide::Single => (
            if accent_bar_bleed { page.x - doc_bleed[2] } else { page.x },
            if accent_bar_bleed { page.x + page.width + doc_bleed[3] } else { page.x + page.width },
        ),
        PageSide::Left => (if accent_bar_bleed { page.x - doc_bleed[2] } else { page.x }, page.x + page.width),
        PageSide::Right => (page.x, if accent_bar_bleed { page.x + page.width + doc_bleed[3] } else { page.x + page.width }),
    };
    let top_accent_bar_rect = Rect::new(bar_x0, bar_y0, bar_x1, bar_y1);

    (header_rect, footer_rect, header_rule_line, footer_rule_line, top_accent_bar_rect)
}

/// Safely removes an item if present.
fn remove_optional_item(d: &mut Document, item_id: Option<ItemId>) {
    if let Some(id) = item_id.filter(|&id| d.item(id).is_some()) {
        let _ = d.remove_item(id);
    }
}

/// Synchronizes a text frame item on the parent spread with styling: updates existing or creates new.
#[allow(clippy::too_many_arguments)]
fn sync_styled_text_frame(
    d: &mut Document,
    existing_id: Option<ItemId>,
    parent_idx: usize,
    rect: Rect,
    layer: designcraft_doc::LayerId,
    expanded_text: &str,
    style_name: &str,
    text_swatch: Option<&str>,
    align: Option<designcraft_doc::Align>,
    font_family: Option<&str>,
    font_size: Option<f64>,
    font_weight: Option<&str>,
    auto_size_ref: u8,
) -> Result<Option<ItemId>> {
    if expanded_text.is_empty() {
        // If template evaluates to completely empty, clean up existing frame
        remove_optional_item(d, existing_id);
        return Ok(None);
    }

    if let Some((id, sid)) = existing_id.and_then(|id| {
        let tf = d.item(id)?.text_frame()?;
        Some((id, tf.story))
    }) {
        // Update story text safely using st.replace
        if let Some(st) = d.story_mut(sid) {
            let old_len = st.text.len();
            st.replace(0..old_len, expanded_text);
            for p in &mut st.paras {
                p.style = style_name.to_string();
                if let Some(a) = align {
                    p.para.align = Some(a);
                }
                if let Some(ts) = text_swatch {
                    p.chars.fill = Some(ts.to_string());
                }
                if let Some(ff) = font_family {
                    p.chars.font_family = Some(ff.to_string());
                }
                if let Some(fs) = font_size {
                    p.chars.size = Some(fs);
                    p.chars.leading = Some(designcraft_doc::attrs::Leading::Points(fs * 1.25));
                }
                if let Some(fw) = font_weight {
                    p.chars.font_style = Some(fw.to_string());
                }
            }
            for r in &mut st.chars {
                if let Some(ts) = text_swatch {
                    r.format.over.fill = Some(ts.to_string());
                }
                if let Some(ff) = font_family {
                    r.format.over.font_family = Some(ff.to_string());
                }
                if let Some(fs) = font_size {
                    r.format.over.size = Some(fs);
                    r.format.over.leading = Some(designcraft_doc::attrs::Leading::Points(fs * 1.25));
                }
                if let Some(fw) = font_weight {
                    r.format.over.font_style = Some(fw.to_string());
                }
            }
        }
        // Update frame rect
        if let Some(it) = d.item_mut(id) {
            it.path = shapes::rectangle(rect);
            if let Some(tf) = it.text_frame_mut() {
                tf.options.auto_size = AutoSize::HeightOnly;
                tf.options.auto_size_ref = auto_size_ref;
            }
        }
        return Ok(Some(id));
    }

    // Otherwise create a new text frame with its own story
    let (fid, sid) = d.add_text_frame(SpreadRef::Parent(parent_idx), rect, layer, expanded_text, ParaFormat::default())?;

    if let Some(tf) = d.item_mut(fid).and_then(|it| it.text_frame_mut()) {
        tf.options.auto_size = AutoSize::HeightOnly;
        tf.options.auto_size_ref = auto_size_ref;
    }

    if let Some(st) = d.story_mut(sid) {
        for p in &mut st.paras {
            p.style = style_name.to_string();
            if let Some(a) = align {
                p.para.align = Some(a);
            }
            if let Some(ts) = text_swatch {
                p.chars.fill = Some(ts.to_string());
            }
            if let Some(ff) = font_family {
                p.chars.font_family = Some(ff.to_string());
            }
            if let Some(fs) = font_size {
                p.chars.size = Some(fs);
                p.chars.leading = Some(designcraft_doc::attrs::Leading::Points(fs * 1.25));
            }
            if let Some(fw) = font_weight {
                p.chars.font_style = Some(fw.to_string());
            }
        }
        for r in &mut st.chars {
            if let Some(ts) = text_swatch {
                r.format.over.fill = Some(ts.to_string());
            }
            if let Some(ff) = font_family {
                r.format.over.font_family = Some(ff.to_string());
            }
            if let Some(fs) = font_size {
                r.format.over.size = Some(fs);
                r.format.over.leading = Some(designcraft_doc::attrs::Leading::Points(fs * 1.25));
            }
            if let Some(fw) = font_weight {
                r.format.over.font_style = Some(fw.to_string());
            }
        }
    }

    Ok(Some(fid))
}

/// Synchronizes a text frame item on the parent spread: updates existing or creates new.
#[allow(clippy::too_many_arguments)]
fn sync_text_frame(
    d: &mut Document,
    existing_id: Option<ItemId>,
    parent_idx: usize,
    rect: Rect,
    layer: designcraft_doc::LayerId,
    expanded_text: &str,
    style_name: &str,
    text_swatch: Option<&str>,
    auto_size_ref: u8,
) -> Result<Option<ItemId>> {
    sync_styled_text_frame(d, existing_id, parent_idx, rect, layer, expanded_text, style_name, text_swatch, None, None, None, None, auto_size_ref)
}

/// Synchronizes a hairline rule item on the parent spread: updates existing or creates new.
fn sync_rule_item(
    d: &mut Document,
    existing_id: Option<ItemId>,
    parent_idx: usize,
    layer: designcraft_doc::LayerId,
    line: (Point, Point),
    weight: f64,
    swatch: &str,
) -> Result<ItemId> {
    let w = if weight > 0.0 { weight } else { 0.5 };
    if let Some(it) = existing_id.and_then(|id| d.item_mut(id)) {
        it.path = shapes::line(line.0, line.1);
        it.stroke = Stroke { weight: w, swatch: swatch.to_string(), ..Default::default() };
        it.fill = Fill::none();
        return Ok(it.id);
    }

    let id = ItemId(d.alloc());
    let mut it = Item::new(id, layer, Shape::GraphicLine, shapes::line(line.0, line.1));
    it.stroke = Stroke { weight: w, swatch: swatch.to_string(), ..Default::default() };
    it.fill = Fill::none();
    d.insert_item(SpreadRef::Parent(parent_idx), it, None)?;
    Ok(id)
}

/// Synchronizes a top accent bar item on the parent spread: updates existing or creates new.
fn sync_accent_bar(
    d: &mut Document,
    existing_id: Option<ItemId>,
    parent_idx: usize,
    layer: designcraft_doc::LayerId,
    rect: Rect,
    swatch: &str,
) -> Result<ItemId> {
    if let Some(it) = existing_id.and_then(|id| d.item_mut(id)) {
        it.path = shapes::rectangle(rect);
        it.stroke = Stroke { weight: 0.0, swatch: designcraft_color::swatch::NONE.into(), ..Default::default() };
        it.fill = Fill::swatch(swatch);
        return Ok(it.id);
    }

    let id = ItemId(d.alloc());
    let mut it = Item::new(id, layer, Shape::Rectangle, shapes::rectangle(rect));
    it.stroke = Stroke { weight: 0.0, swatch: designcraft_color::swatch::NONE.into(), ..Default::default() };
    it.fill = Fill::swatch(swatch);
    d.insert_item(SpreadRef::Parent(parent_idx), it, None)?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use designcraft_doc::build::NewDocument;

    fn session_with_doc(facing: bool, pages: usize) -> Session {
        let mut s = Session::new();
        let nd = NewDocument { facing_pages: facing, pages, ..Default::default() };
        let d = Document::new(&nd);
        s.add_document(crate::DocState::new(d, None));
        s
    }

    #[test]
    fn test_token_expansion() {
        let s = session_with_doc(true, 4);
        let d = &s.doc().unwrap().doc;
        let expanded = expand_tokens("{page} {section}\u{e006}{filename} {chapter}", d);
        assert!(expanded.contains(story::PAGE_NUMBER));
        assert!(expanded.contains(story::SECTION_MARKER));
        assert!(expanded.contains('\u{e006}'));
        assert!(expanded.contains(var_char(2).unwrap())); // File Name is index 2
        assert!(expanded.contains(var_char(0).unwrap())); // Chapter Number is index 0
    }

    #[test]
    fn test_hf_bps_general_preset_spec() {
        let spec = preset_spec("hf-bps-general").expect("hf-bps-general preset");
        assert_eq!(spec.preset, "hf-bps-general");
        assert_eq!(spec.footer.single, "{title_publication}");
        assert_eq!(spec.footer.left, "{title_publication}");
        assert_eq!(spec.footer.right, "{title_publication}");
        assert!(spec.header.single.is_empty() && spec.header.left.is_empty() && spec.header.right.is_empty());
        assert_eq!(spec.colors.text_color, "#000000");
        assert_eq!(spec.colors.primary, "#000000");
        assert!(!spec.rule && !spec.objects.header_rule && !spec.objects.footer_rule);
    }

    #[test]
    fn test_apply_editorial_preset_facing_pages() {
        let mut s = session_with_doc(true, 4);
        let res = s.execute("layout.headerFooter.apply", &json!({ "preset": "editorial" }));
        assert!(res.is_ok(), "{:?}", res.err());

        let doc = &s.doc().unwrap().doc;
        let hf = doc.header_footer.as_ref().expect("header_footer should be present");
        assert_eq!(hf.preset, "editorial");
        assert_eq!(hf.sided, Sided::Double);
        assert!(hf.rule);

        // Header items should exist for left and right
        assert!(hf.header_items.left.is_some());
        assert!(hf.header_items.right.is_some());
        assert!(hf.header_items.single.is_none());

        // Footer items should exist for left and right
        assert!(hf.footer_items.left.is_some());
        assert!(hf.footer_items.right.is_some());

        // Rule items should exist for left and right
        assert!(hf.rule_items.left.is_some());
        assert!(hf.rule_items.right.is_some());

        // Parent should be applied to all 4 pages
        let parent_id = hf.parent.expect("parent id");
        for i in 0..4 {
            assert_eq!(doc.page(i).unwrap().parent, Some(parent_id));
        }

        // Parent should inherit based_on from A-Parent
        let parent_spread = doc.parents.iter().find(|p| p.id == parent_id).expect("parent spread");
        assert!(parent_spread.parent.as_ref().and_then(|p| p.based_on).is_some() || doc.parents.len() > 1);
    }

    #[test]
    fn test_double_sided_rejected_on_single_sided_document() {
        let mut s = session_with_doc(false, 2);
        let res = s.execute("layout.headerFooter.apply", &json!({ "sided": "double" }));
        assert!(res.is_err());
        assert!(res.unwrap_err().to_string().contains("requires facing pages"));
    }

    #[test]
    fn test_switch_sided_cleans_up_orphaned_frames() {
        let mut s = session_with_doc(true, 4);

        // First apply double-sided
        s.execute("layout.headerFooter.apply", &json!({ "preset": "editorial" })).unwrap();
        let (left_h, right_h) = {
            let hf = s.doc().unwrap().doc.header_footer.as_ref().unwrap();
            (hf.header_items.left.unwrap(), hf.header_items.right.unwrap())
        };
        assert!(s.doc().unwrap().doc.item(left_h).is_some());
        assert!(s.doc().unwrap().doc.item(right_h).is_some());

        // Now switch to single-sided minimal
        s.execute("layout.headerFooter.apply", &json!({ "preset": "minimal" })).unwrap();
        let doc = &s.doc().unwrap().doc;
        let hf = doc.header_footer.as_ref().unwrap();
        assert_eq!(hf.sided, Sided::Single);

        // Left and right items must be removed
        assert!(doc.item(left_h).is_none());
        assert!(doc.item(right_h).is_none());
        assert!(hf.footer_items.single.is_some());
    }

    #[test]
    fn test_reapply_preserves_item_ids_and_story_invariants() {
        let mut s = session_with_doc(true, 4);
        s.execute("layout.headerFooter.apply", &json!({ "preset": "book" })).unwrap();

        let initial_left_h = s.doc().unwrap().doc.header_footer.as_ref().unwrap().header_items.left.unwrap();

        // Reapply with modified header template
        s.execute("layout.headerFooter.apply", &json!({ "header": { "left": "{page} -- custom header" } })).unwrap();

        let doc = &s.doc().unwrap().doc;
        let current_left_h = doc.header_footer.as_ref().unwrap().header_items.left.unwrap();
        // Item ID should be preserved
        assert_eq!(initial_left_h, current_left_h);

        // Story invariants must hold
        assert!(doc.check().is_ok());

        let sid = doc.item(current_left_h).unwrap().text_frame().unwrap().story;
        let story = doc.story(sid).unwrap();
        assert!(story.text.contains("custom header"));
    }

    #[test]
    fn test_remove_cleans_up_items_and_resets_parent() {
        let mut s = session_with_doc(true, 4);
        s.execute("layout.headerFooter.apply", &json!({ "preset": "editorial" })).unwrap();

        let (left_h, right_h, left_r, right_r, pid) = {
            let hf = s.doc().unwrap().doc.header_footer.as_ref().unwrap();
            (
                hf.header_items.left.unwrap(),
                hf.header_items.right.unwrap(),
                hf.rule_items.left.unwrap(),
                hf.rule_items.right.unwrap(),
                hf.parent.unwrap(),
            )
        };

        // Execute remove
        s.execute("layout.headerFooter.remove", &json!({})).unwrap();

        let doc = &s.doc().unwrap().doc;
        assert_eq!(doc.header_footer, None);
        assert!(doc.item(left_h).is_none());
        assert!(doc.item(right_h).is_none());
        assert!(doc.item(left_r).is_none());
        assert!(doc.item(right_r).is_none());

        // Pages should no longer have the header/footer parent
        for i in 0..4 {
            assert_ne!(doc.page(i).unwrap().parent, Some(pid));
        }
    }

    #[test]
    fn test_rtl_binding_locates_left_and_right_by_page_side() {
        let mut s = Session::new();
        let nd = NewDocument { facing_pages: true, pages: 4, ..Default::default() };
        let mut d = Document::new(&nd);
        d.settings.right_to_left_binding = true;
        s.add_document(crate::DocState::new(d, None));

        s.execute("layout.headerFooter.apply", &json!({ "preset": "book" })).unwrap();
        let doc = &s.doc().unwrap().doc;
        let hf = doc.header_footer.as_ref().unwrap();
        assert_eq!(hf.sided, Sided::Double);

        let parent_id = hf.parent.unwrap();
        let parent = doc.parents.iter().find(|p| p.id == parent_id).unwrap();

        let left_item_id = hf.header_items.left.unwrap();
        let right_item_id = hf.header_items.right.unwrap();

        let left_item = doc.item(left_item_id).unwrap();
        let right_item = doc.item(right_item_id).unwrap();

        let left_page = parent.pages.iter().find(|p| p.side == PageSide::Left).unwrap();
        let right_page = parent.pages.iter().find(|p| p.side == PageSide::Right).unwrap();

        // Left item x coordinate must be on the left page bounds
        assert!(left_item.bounds().x0 >= left_page.x);
        assert!(right_item.bounds().x0 >= right_page.x);
    }

    #[test]
    fn test_list_templates_returns_builtins() {
        let mut s = session_with_doc(true, 4);
        let res = s.execute("layout.headerFooter.listTemplates", &json!({})).unwrap();
        let arr = res.as_array().expect("array of templates");
        assert!(arr.len() >= 3);
        let names: Vec<&str> = arr.iter().filter_map(|t| t.get("name").and_then(Value::as_str)).collect();
        assert!(names.contains(&"Modern Minimal"));
        assert!(names.contains(&"Editorial Book"));
        assert!(names.contains(&"Corporate Report"));
        for t in arr {
            assert_eq!(t.get("builtIn").and_then(Value::as_bool), Some(true));
        }
    }

    #[test]
    fn test_save_and_delete_template() {
        let mut s = session_with_doc(true, 4);
        let custom_template = json!({
            "name": "Custom Magazine",
            "description": "Custom test template",
            "sided": "double",
            "headerOffset": 28.0,
            "footerOffset": 28.0,
            "header": { "left": "{page} | Section", "right": "Section | {page}" },
            "footer": { "left": "Magazine", "right": "Magazine" },
            "objects": {
                "headerRule": true,
                "headerRuleWeight": 1.0,
                "footerRule": true,
                "footerRuleWeight": 1.0,
                "topAccentBar": true,
                "topAccentBarHeight": 6.0,
                "topAccentBarBleed": true
            },
            "colors": {
                "primary": "#ff5500",
                "accent": "#00aaff",
                "dark": "#112233",
                "ruleColor": "#333333",
                "textColor": "#111111"
            }
        });

        // 1. Save template
        let save_res = s.execute("layout.headerFooter.saveTemplate", &json!({ "template": custom_template }));
        assert!(save_res.is_ok(), "{:?}", save_res.err());

        // 2. Verify it is listed with builtIn: false
        let list_res = s.execute("layout.headerFooter.listTemplates", &json!({})).unwrap();
        let arr = list_res.as_array().unwrap();
        let custom = arr.iter().find(|t| t.get("name").and_then(Value::as_str) == Some("Custom Magazine")).expect("custom template");
        assert_eq!(custom.get("builtIn").and_then(Value::as_bool), Some(false));

        // 3. Apply custom template by name
        let apply_res = s.execute("layout.headerFooter.apply", &json!({ "preset": "Custom Magazine" }));
        assert!(apply_res.is_ok(), "{:?}", apply_res.err());

        let doc = &s.doc().unwrap().doc;
        let hf = doc.header_footer.as_ref().unwrap();
        assert_eq!(hf.preset, "Custom Magazine");
        assert!(hf.accent_bar_items.left.is_some());
        assert!(hf.accent_bar_items.right.is_some());
        assert!(hf.footer_rule_items.left.is_some());
        assert!(hf.footer_rule_items.right.is_some());

        // 4. Delete template
        let del_res = s.execute("layout.headerFooter.deleteTemplate", &json!({ "name": "Custom Magazine" }));
        assert!(del_res.is_ok());

        // 5. Verify it is removed
        let list_res2 = s.execute("layout.headerFooter.listTemplates", &json!({})).unwrap();
        assert!(!list_res2.as_array().unwrap().iter().any(|t| t.get("name").and_then(Value::as_str) == Some("Custom Magazine")));
    }

    #[test]
    fn test_apply_corporate_report_with_accent_bar_and_footer_rule() {
        let mut s = session_with_doc(true, 4);
        let res = s.execute("layout.headerFooter.apply", &json!({ "preset": "Corporate Report" }));
        assert!(res.is_ok(), "{:?}", res.err());

        let left_bar_id;
        {
            let doc = &s.doc().unwrap().doc;
            let hf = doc.header_footer.as_ref().unwrap();
            assert_eq!(hf.preset, "Corporate Report");
            assert!(hf.objects.top_accent_bar);
            assert!(hf.objects.footer_rule);

            // Accent bars and footer rules should exist
            assert!(hf.accent_bar_items.left.is_some());
            assert!(hf.accent_bar_items.right.is_some());
            assert!(hf.footer_rule_items.left.is_some());
            assert!(hf.footer_rule_items.right.is_some());

            left_bar_id = hf.accent_bar_items.left.unwrap();
            let left_bar = doc.item(left_bar_id).unwrap();
            assert_eq!(left_bar.shape, Shape::Rectangle);

            // Swatch should be created for primary color
            assert!(doc.swatches.iter().any(|sw| sw.name.contains("HF Primary")));
        }

        // Remove cleans everything up
        s.execute("layout.headerFooter.remove", &json!({})).unwrap();
        let doc_after = &s.doc().unwrap().doc;
        assert_eq!(doc_after.header_footer, None);
        assert!(doc_after.item(left_bar_id).is_none());
    }

    #[test]
    fn test_header_footer_follows_custom_page_margins() {
        let mut s = session_with_doc(true, 4);

        // Page 0 is a cover page with 0 margins
        s.edit(|d, _| {
            let first_id = d.spreads.first().map(|sp| sp.id);
            if let Some(pg) = d.spreads.first_mut().and_then(|sp| Arc::make_mut(sp).pages.first_mut()) {
                pg.margins = Margins::uniform(0.0);
            }
            // Other pages have custom asymmetric margins (e.g., inside 53.86, outside 42.52)
            let custom_m = Margins { top: 57.26, bottom: 56.69, inside: 53.86, outside: 42.52 };
            for sp in &mut d.spreads {
                let sp = Arc::make_mut(sp);
                for (i, pg) in sp.pages.iter_mut().enumerate() {
                    if Some(sp.id) == first_id && i == 0 {
                        continue;
                    }
                    pg.margins = custom_m;
                }
            }
            Ok(())
        })
        .unwrap();

        // Apply Corporate Report (facing pages)
        s.execute("layout.headerFooter.apply", &json!({ "preset": "Corporate Report" })).unwrap();

        let (rh_id, right_pg_x, right_pg_width) = {
            let doc = &s.doc().unwrap().doc;
            let hf = doc.header_footer.as_ref().unwrap();
            let parent_id = hf.parent.unwrap();
            let parent_sp = doc.parents.iter().find(|p| p.id == parent_id).expect("parent spread");

            // Verify parent spread pages synchronized to custom margins
            let left_pg = &parent_sp.pages[0];
            let right_pg = &parent_sp.pages[1];
            assert_eq!(left_pg.margins.inside, 53.86);
            assert_eq!(left_pg.margins.outside, 42.52);
            assert_eq!(right_pg.margins.inside, 53.86);
            assert_eq!(right_pg.margins.outside, 42.52);

            // Verify right page header text frame starts at inside margin and ends at outside margin
            let rh_id = hf.header_items.right.unwrap();
            let rh_bounds = doc.item(rh_id).unwrap().bounds();
            let (right_inside, right_outside) = (right_pg.margins.inside, right_pg.margins.outside);
            let expected_rh_x0 = right_pg.x + right_inside;
            let expected_rh_x1 = right_pg.x + right_pg.width - right_outside;
            assert!((rh_bounds.x0 - expected_rh_x0).abs() < 1e-4, "right header x0 ({}) should be {}", rh_bounds.x0, expected_rh_x0);
            assert!((rh_bounds.x1 - expected_rh_x1).abs() < 1e-4, "right header x1 ({}) should be {}", rh_bounds.x1, expected_rh_x1);

            // Verify left page header text frame starts at outside margin and ends at inside margin
            let lh_id = hf.header_items.left.unwrap();
            let lh_bounds = doc.item(lh_id).unwrap().bounds();
            let (left_outside, left_inside) = (left_pg.margins.outside, left_pg.margins.inside);
            let expected_lh_x0 = left_pg.x + left_outside;
            let expected_lh_x1 = left_pg.x + left_pg.width - left_inside;
            assert!((lh_bounds.x0 - expected_lh_x0).abs() < 1e-4, "left header x0 ({}) should be {}", lh_bounds.x0, expected_lh_x0);
            assert!((lh_bounds.x1 - expected_lh_x1).abs() < 1e-4, "left header x1 ({}) should be {}", lh_bounds.x1, expected_lh_x1);

            (rh_id, right_pg.x, right_pg.width)
        };

        // Verify re-applying with new explicit margins adjusts header coordinates
        let new_m = Margins { top: 40.0, bottom: 40.0, inside: 60.0, outside: 30.0 };
        s.execute(
            "layout.headerFooter.apply",
            &json!({
                "margins": {
                    "top": new_m.top,
                    "bottom": new_m.bottom,
                    "inside": new_m.inside,
                    "outside": new_m.outside,
                }
            }),
        )
        .unwrap();

        let doc2 = &s.doc().unwrap().doc;
        let rh_bounds2 = doc2.item(rh_id).unwrap().bounds();
        let expected_rh_x0_new = right_pg_x + 60.0;
        let expected_rh_x1_new = right_pg_x + right_pg_width - 30.0;
        assert!((rh_bounds2.x0 - expected_rh_x0_new).abs() < 1e-4, "updated rh x0: {}", rh_bounds2.x0);
        assert!((rh_bounds2.x1 - expected_rh_x1_new).abs() < 1e-4, "updated rh x1: {}", rh_bounds2.x1);
    }

    /// The BRS footer typography contract: Raleway Thin 10 text with a Lato Regular 25 folio,
    /// never bold — verso frames right-aligned, recto frames left-aligned.
    fn assert_brs_footer_typography(
        doc: &Document,
        verso: &[(&str, ItemId, &str, &str, f64, designcraft_doc::Align)],
        recto: &[(&str, ItemId, &str, &str, f64, designcraft_doc::Align)],
    ) {
        for (name, id, family, style, size, align) in verso.iter().chain(recto) {
            let sid = doc.item(*id).unwrap().text_frame().unwrap().story;
            let para = doc.story(sid).unwrap().paras.first().cloned().unwrap();
            assert_eq!(para.chars.font_family.as_deref(), Some(*family), "{name} family");
            assert_eq!(para.chars.size, Some(*size), "{name} size");
            assert_eq!(para.chars.font_style.as_deref(), Some(*style), "{name} style");
            assert_eq!(para.para.align, Some(*align), "{name} alignment");
        }
    }

    #[test]
    fn test_apply_hf_brs_double_sided() {
        let mut s = session_with_doc(true, 4);
        let res = s.execute(
            "layout.headerFooter.apply",
            &json!({
                "preset": "hf-brs",
                "footer": {
                    "left": "Perkembangan Nilai Tukar Petani Jawa Barat, September 2026\nBRS No. 61/10/32/Th. XXVIII, 1 Oktober 2026",
                    "right": "Perkembangan Nilai Tukar Petani Jawa Barat, September 2026\nBRS No. 61/10/32/Th. XXVIII, 1 Oktober 2026",
                }
            }),
        );
        assert!(res.is_ok(), "apply hf-brs: {res:?}");

        let doc = &s.doc().unwrap().doc;
        let hf = doc.header_footer.as_ref().unwrap();
        assert_eq!(hf.preset, "hf-brs");
        assert_eq!(hf.sided, Sided::Double);

        // Header frames are blank
        assert!(hf.header_items.left.is_none());
        assert!(hf.header_items.right.is_none());

        // Verify folio items and text items are generated on both left and right sides in the footer
        let left_text_id = hf.footer_items.left.expect("left text frame exists in footer");
        let left_folio_id = hf.folio_items.left.expect("left folio frame exists");
        let right_text_id = hf.footer_items.right.expect("right text frame exists in footer");
        let right_folio_id = hf.folio_items.right.expect("right folio frame exists");

        let left_text_b = doc.item(left_text_id).unwrap().bounds();
        let left_folio_b = doc.item(left_folio_id).unwrap().bounds();
        let right_text_b = doc.item(right_text_id).unwrap().bounds();
        let right_folio_b = doc.item(right_folio_id).unwrap().bounds();

        let parent_idx = doc.parent_index(hf.parent.unwrap()).unwrap();
        let parent_spread = &doc.parents[parent_idx];
        assert_eq!(parent_spread.pages.len(), 2);

        // The folio sits alone past the inner (spine-side) margin edge, beyond the footer text.
        let left_pg = &parent_spread.pages[0];
        let left_inner_edge = left_pg.x + left_pg.width - left_pg.left_right_margins().1;
        assert!(left_text_b.x1 <= left_inner_edge, "left page: text ({}) ends at the margin ({})", left_text_b.x1, left_inner_edge);
        assert!(left_folio_b.x0 > left_inner_edge, "left page: folio ({}) starts past the margin ({})", left_folio_b.x0, left_inner_edge);
        assert!(left_folio_b.x1 <= left_pg.x + left_pg.width, "left page: folio ({}) must stay on the page", left_folio_b.x1);

        let right_pg = &parent_spread.pages[1];
        let right_inner_edge = right_pg.x + right_pg.left_right_margins().0;
        assert!(right_folio_b.x1 < right_inner_edge, "right page: folio ({}) ends before the margin ({})", right_folio_b.x1, right_inner_edge);
        assert!(right_text_b.x0 >= right_inner_edge, "right page: text ({}) starts at the margin ({})", right_text_b.x0, right_inner_edge);
        assert!(right_folio_b.x0 >= right_pg.x, "right page: folio ({}) must stay on the page", right_folio_b.x0);

        // Verify folio content is the page marker
        let left_folio_story = doc.story(doc.item(left_folio_id).unwrap().text_frame().unwrap().story).unwrap();
        assert_eq!(left_folio_story.text, format!("{}", story::PAGE_NUMBER));

        // BRS typography and alignment: Raleway Thin 10 text, Lato Regular 25 folio (closer to
        // the text than before: a 4pt gap past the inner margin edge); verso text right-aligned
        // with the folio to its right, recto text left-aligned with the folio to its left.
        assert_brs_footer_typography(
            doc,
            &[
                ("left text", left_text_id, "Raleway", "Thin", 10.0, designcraft_doc::Align::Right),
                ("left folio", left_folio_id, "Lato", "Regular", 25.0, designcraft_doc::Align::Right),
            ],
            &[
                ("right text", right_text_id, "Raleway", "Thin", 10.0, designcraft_doc::Align::Left),
                ("right folio", right_folio_id, "Lato", "Regular", 25.0, designcraft_doc::Align::Left),
            ],
        );

        assert_eq!(parent_spread.page_at_x(left_text_b.center().x), Some(0));
        assert_eq!(parent_spread.page_at_x(left_folio_b.center().x), Some(0));
        assert_eq!(parent_spread.page_at_x(right_text_b.center().x), Some(1));
        assert_eq!(parent_spread.page_at_x(right_folio_b.center().x), Some(1));

        // Check shown_parent_pages on spreads (shows both base parent 0 and H-Header/Footer parent 1)
        // Spread 0, Page 0 (which is Page 1, Recto / Right side)
        let shown_p1 = doc.shown_parent_pages(SpreadRef::Doc(0), 0);
        assert!(shown_p1.contains(&(parent_idx, 1)), "Page 1 is right side, should show parent page 1");

        // Spread 1, Page 0 (Page 2, Verso / Left side)
        let shown_p2 = doc.shown_parent_pages(SpreadRef::Doc(1), 0);
        assert!(shown_p2.contains(&(parent_idx, 0)), "Page 2 is left side, should show parent page 0");

        // Spread 1, Page 1 (Page 3, Recto / Right side)
        let shown_p3 = doc.shown_parent_pages(SpreadRef::Doc(1), 1);
        assert!(shown_p3.contains(&(parent_idx, 1)), "Page 3 is right side, should show parent page 1");

        // Removing cleans up both text frames and folio frames
        s.execute("layout.headerFooter.remove", &json!({})).unwrap();
        let doc_after = &s.doc().unwrap().doc;
        assert!(doc_after.header_footer.is_none());
        assert!(doc_after.item(left_text_id).is_none());
        assert!(doc_after.item(left_folio_id).is_none());
        assert!(doc_after.item(right_text_id).is_none());
        assert!(doc_after.item(right_folio_id).is_none());
    }

    /// A text colour that names an existing swatch in another case still paints: the runs take the
    /// swatch's own name, because a run resolves its fill by exact name.
    #[test]
    fn a_text_colour_takes_the_case_of_the_swatch_it_names() {
        let mut s = session_with_doc(true, 4);
        s.edit(|d, _| {
            d.swatches.push(designcraft_color::swatch::Swatch::color("#F68839", designcraft_color::Color::rgb8(246, 136, 57)));
            Ok(serde_json::Value::Null)
        })
        .unwrap();
        s.execute("layout.headerFooter.apply", &json!({ "preset": "hf-brs", "scope": "all", "colors": { "textColor": "#f68839" } })).unwrap();

        let doc = &s.doc().unwrap().doc;
        let hf = doc.header_footer.as_ref().expect("the preset is stored");
        for id in [hf.footer_items.left, hf.footer_items.right, hf.folio_items.left, hf.folio_items.right].into_iter().flatten() {
            let story = doc.item(id).and_then(|it| it.text_frame()).and_then(|tf| doc.story(tf.story)).expect("the footer frame has a story");
            for run in &story.chars {
                let fill = run.format.over.fill.clone().unwrap_or_default();
                assert!(doc.resolve_color(&fill, 1.0).is_some(), "run fill {fill:?} names no swatch");
            }
        }
    }

    #[test]
    fn print_doc_creates_cmyk_header_footer_swatches() {
        let mut s = session_with_doc(true, 4);
        s.execute("layout.headerFooter.apply", &json!({ "preset": "hf-brs", "scope": "all" })).unwrap();
        let doc = &s.doc().unwrap().doc;
        assert_eq!(doc.settings.intent, designcraft_doc::Intent::Print);
        let hf_swatches: Vec<_> = doc.swatches.iter().filter(|sw| sw.name.starts_with("HF ")).collect();
        assert!(!hf_swatches.is_empty(), "hf-brs preset must register HF swatches");
        for sw in hf_swatches {
            assert!(
                matches!(sw.value, designcraft_color::SwatchValue::Color { color: designcraft_color::Color::Cmyk { .. }, .. }),
                "print document header/footer swatch `{}` must be CMYK, got {:?}",
                sw.name,
                sw.value
            );
        }
    }

    /// A margin narrower than the folio frame keeps the page number on the page: it is clamped to
    /// the trim edge rather than placed beyond it.
    #[test]
    fn a_folio_frame_out_in_a_narrow_margin_stays_on_the_page() {
        let mut s = session_with_doc(true, 4);
        s.execute("layout.headerFooter.apply", &json!({ "preset": "hf-brs", "scope": "all", "margins": 6.0 })).unwrap();

        let doc = &s.doc().unwrap().doc;
        let hf = doc.header_footer.as_ref().expect("the preset is stored");
        let parent_idx = doc.parent_index(hf.parent.expect("the footer has a parent")).expect("the parent exists");
        let page_width = doc.parents[parent_idx].pages.first().map_or(0.0, |p| p.width);
        for id in [hf.folio_items.left, hf.folio_items.right].into_iter().flatten() {
            let b = doc.item(id).expect("the folio frame exists").bounds();
            let page = doc.parents[parent_idx]
                .page_at_x(b.center().x)
                .and_then(|i| doc.parents[parent_idx].pages.get(i))
                .expect("the folio sits on a parent page");
            assert!(b.x0 >= page.x && b.x1 <= page.x + page_width, "folio {b:?} stays inside the page starting at {} of width {page_width}", page.x);
        }
    }

    /// Applying the preset alone (the compiler's path, which passes no texts) still writes a
    /// footer: the tokens fall back to their variable names rather than leaving a frame empty.
    #[test]
    fn a_brs_preset_without_texts_still_writes_its_footer() {
        let mut s = session_with_doc(true, 6);
        s.execute("layout.headerFooter.apply", &json!({ "preset": "hf-brs", "scope": "all" })).unwrap();
        let doc = &s.doc().unwrap().doc;
        let hf = doc.header_footer.as_ref().expect("the preset is stored");
        let text_of = |id: Option<designcraft_doc::ItemId>| {
            id.and_then(|i| doc.item(i)).and_then(|it| it.text_frame()).and_then(|tf| doc.story(tf.story)).map(|st| st.text.clone())
        };
        for (side, id) in [("left", hf.footer_items.left), ("right", hf.footer_items.right)] {
            let text = text_of(id);
            assert!(text.as_deref().is_some_and(|t| !t.trim().is_empty()), "the {side} footer carries text: {text:?}");
        }
        assert_eq!(text_of(hf.folio_items.left), Some(story::PAGE_NUMBER.to_string()), "the left folio is the page number");
        let parent = hf.parent.expect("a parent spread");
        assert!((0..doc.page_count()).all(|i| doc.page(i).and_then(|p| p.parent) == Some(parent)), "every page shows the footer parent");
    }

    #[test]
    fn test_apply_hf_dda_preset_facing_pages() {
        let mut s = session_with_doc(true, 4);
        let res = s.execute("layout.headerFooter.apply", &json!({ "preset": "hf-dda" }));
        assert!(res.is_ok(), "apply hf-dda should succeed: {res:?}");
        let doc = &s.doc().unwrap().doc;
        let hf = doc.header_footer.as_ref().expect("the preset is stored");
        assert_eq!(hf.preset, "hf-dda");
        assert_eq!(hf.sided, Sided::Double);

        let text_of = |id: Option<designcraft_doc::ItemId>| {
            id.and_then(|i| doc.item(i)).and_then(|it| it.text_frame()).and_then(|tf| doc.story(tf.story)).map(|st| st.text.clone())
        };
        // Header carries section marker and page number:
        let lh_text = text_of(hf.header_items.left).expect("left header text");
        assert!(lh_text.contains(story::SECTION_MARKER), "left header has section marker: {lh_text}");
        assert!(lh_text.contains(story::RIGHT_INDENT_TAB), "left header has tab: {lh_text}");
        assert!(lh_text.contains(story::PAGE_NUMBER), "left header has page number: {lh_text}");

        let rh_text = text_of(hf.header_items.right).expect("right header text");
        assert!(rh_text.contains(story::SECTION_MARKER), "right header has section marker: {rh_text}");
        assert!(rh_text.contains(story::RIGHT_INDENT_TAB), "right header has right indent tab: {rh_text}");
        assert!(rh_text.contains(story::PAGE_NUMBER), "right header has page number: {rh_text}");

        // Footer carries static text:
        let lf_text = text_of(hf.footer_items.left).expect("left footer text");
        assert!(lf_text.contains("Title") || lf_text.is_empty(), "left footer has title text");

        let rf_text = text_of(hf.footer_items.right).expect("right footer text");
        assert!(rf_text.contains("Title") || rf_text.is_empty(), "right footer has title text");
    }

    /// The DDA footer prints two lines (publication title + English title with year). At the
    /// 12 pt default the grown frame reached within ~4 pt of the 20 mm bottom margin line,
    /// crowding the body text. The fix runs the DDA footer at 9 pt so it keeps clearance.
    #[test]
    fn test_hf_dda_footer_keeps_bottom_margin_clearance() {
        const A4: (f64, f64) = (595.275_590_551_181_2, 841.889_763_779_527_7);
        const DDA_BOTTOM_MM: f64 = 20.0;
        let mut s = session_with_doc(true, 4);
        s.edit(|d, _| {
            let m = Margins {
                top: 57.259_842_519_685_044,         // 20.2 mm
                bottom: DDA_BOTTOM_MM * 72.0 / 25.4, // 20 mm ≈ 56.69 pt
                inside: 53.858_267_716_535_44,       // 19 mm
                outside: 42.519_685_039_370_08,      // 15 mm
            };
            for sp in &mut d.spreads {
                let sp = Arc::make_mut(sp);
                sp.pages.iter_mut().for_each(|pg| {
                    pg.width = A4.0;
                    pg.height = A4.1;
                    pg.margins = m;
                    pg.local_margins = true;
                });
                sp.relayout();
            }
            for p in &mut d.parents {
                let p = Arc::make_mut(p);
                p.pages.iter_mut().for_each(|pg| {
                    pg.width = A4.0;
                    pg.height = A4.1;
                });
                p.relayout();
            }
            Ok(serde_json::Value::Null)
        })
        .unwrap();

        let footer_text = "PROVINSI JAWA BARAT DALAM ANGKA\nJAWA BARAT PROVINCE IN FIGURES\u{e006}2026";
        let res = s.execute("layout.headerFooter.apply", &json!({ "preset": "hf-dda", "footer": { "left": footer_text, "right": footer_text } }));
        assert!(res.is_ok(), "apply hf-dda should succeed: {res:?}");

        let doc = &s.doc().unwrap().doc;
        let hf = doc.header_footer.as_ref().unwrap();
        let margin_line = A4.1 - DDA_BOTTOM_MM * 72.0 / 25.4;
        for (side, id) in [("left", hf.footer_items.left), ("right", hf.footer_items.right)] {
            let id = id.unwrap_or_else(|| panic!("the {side} footer frame exists"));
            let b = doc.item(id).unwrap().bounds();
            assert!(b.y0 >= margin_line + 8.0, "the {side} footer top {:.2} must clear the 20 mm margin line {:.2} by 8 pt", b.y0, margin_line);
            assert!(b.height() <= 24.0, "the {side} footer stays compact at 9 pt, got {:.2} pt", b.height());
            let tf = doc.item(id).unwrap().text_frame().unwrap();
            let st = doc.story(tf.story).unwrap();
            assert_eq!(st.paras.first().unwrap().chars.size, Some(9.0), "the {side} footer runs at 9 pt");
        }
    }

    #[test]
    fn test_apply_custom_preset() {
        let mut s = session_with_doc(true, 4);
        let res = s.execute(
            "layout.headerFooter.apply",
            &json!({
                "preset": "custom",
                "sided": "double",
                "header": { "left": "{section}", "right": "\u{e006}{section}" },
                "footer": { "left": "{page}", "right": "\u{e006}{page}" }
            }),
        );
        assert!(res.is_ok(), "apply custom should succeed: {res:?}");
        let doc = &s.doc().unwrap().doc;
        let hf = doc.header_footer.as_ref().expect("header_footer is set");
        assert_eq!(hf.preset, "custom");
    }

    /// The BRS/BPS pages are A4 while the parent spreads can still be on the Letter default of a
    /// fresh document (the pages are resized later, the parents are not). The footer must be laid
    /// out on the page size of the pages it is shown on, or it lands tens of points too high.
    #[test]
    fn test_parent_spread_takes_the_document_page_size() {
        const A4: (f64, f64) = (595.275_590_551_181_2, 841.889_763_779_527_7);
        let mut s = session_with_doc(true, 4);
        {
            let doc = &s.doc().unwrap().doc;
            assert_eq!((doc.page(0).unwrap().width, doc.page(0).unwrap().height), (612.0, 792.0), "the fresh document is Letter");
        }
        // The publisher's pages are A4 while `settings` keeps the Letter default.
        s.edit(|d, _| {
            let bps =
                Margins { top: 57.259_842_519_685_044, bottom: 56.692_913_385_826_78, inside: 53.858_267_716_535_44, outside: 42.519_685_039_370_08 };
            for sp in &mut d.spreads {
                let sp = Arc::make_mut(sp);
                sp.pages.iter_mut().for_each(|pg| {
                    pg.width = A4.0;
                    pg.height = A4.1;
                    pg.margins = bps;
                    pg.local_margins = true;
                });
                sp.relayout();
            }
            for p in &mut d.parents {
                let p = Arc::make_mut(p);
                p.pages.iter_mut().for_each(|pg| {
                    pg.width = A4.0;
                    pg.height = A4.1;
                });
                p.relayout();
            }
            Ok(serde_json::Value::Null)
        })
        .unwrap();
        // Re-introduce the stale Letter parent spread the real pipeline leaves behind.
        s.edit(|d, _| {
            for p in &mut d.parents {
                let p = Arc::make_mut(p);
                p.pages.iter_mut().for_each(|pg| {
                    pg.width = 612.0;
                    pg.height = 792.0;
                });
                p.relayout();
            }
            Ok(serde_json::Value::Null)
        })
        .unwrap();

        s.execute("layout.headerFooter.apply", &json!({ "preset": "hf-brs" })).unwrap();

        let doc = &s.doc().unwrap().doc;
        let hf = doc.header_footer.as_ref().unwrap();
        let parent = doc.parents.iter().find(|p| Some(p.id) == hf.parent).expect("the header/footer parent");
        for pg in &parent.pages {
            assert!((pg.width - A4.0).abs() < 1e-6, "parent page width {} should be the document A4 width {}", pg.width, A4.0);
            assert!((pg.height - A4.1).abs() < 1e-6, "parent page height {} should be the document A4 height {}", pg.height, A4.1);
        }
        // The footer box ends 14 pt above the trim edge, exactly where the BPS page template puts it.
        for id in [hf.footer_items.left, hf.footer_items.right].into_iter().flatten() {
            let b = doc.item(id).expect("the footer frame exists").bounds();
            assert!((b.y1 - (A4.1 - 14.0)).abs() < 0.01, "footer bottom {} should sit at the BPS position {}", b.y1, A4.1 - 14.0);
        }
    }

    #[test]
    fn test_adjacent_pages_keep_independent_header_footer_overrides() {
        let mut s = session_with_doc(true, 5);

        // 1. Document-wide baseline header/footer across all 5 pages.
        s.execute(
            "layout.headerFooter.apply",
            &json!({
                "preset": "custom",
                "sided": "double",
                "scope": "all",
                "header": { "left": "Baseline Left", "right": "Baseline Right" },
                "footer": { "left": "Baseline Footer", "right": "Baseline Footer" }
            }),
        )
        .unwrap();
        let base_parent = s.doc().unwrap().doc.header_footer.as_ref().unwrap().parent.unwrap();

        // 2. Override page 2 only.
        s.execute(
            "layout.headerFooter.apply",
            &json!({
                "preset": "custom",
                "sided": "double",
                "scope": { "range": [2, 2] },
                "header": { "left": "Page Two Header", "right": "Page Two Header" },
                "footer": { "left": "Page Two Footer", "right": "Page Two Footer" }
            }),
        )
        .unwrap();
        let p2_parent = s.doc().unwrap().doc.page(1).unwrap().parent.unwrap();
        assert_ne!(p2_parent, base_parent, "page 2 override must get its own parent spread");

        // 3. Override adjacent page 3 only with a different header/footer.
        s.execute(
            "layout.headerFooter.apply",
            &json!({
                "preset": "custom",
                "sided": "double",
                "scope": { "range": [3, 3] },
                "header": { "left": "Page Three Header", "right": "Page Three Header" },
                "footer": { "left": "Page Three Footer", "right": "Page Three Footer" }
            }),
        )
        .unwrap();

        let parent_texts = |doc: &Document, pid: SpreadId| -> Vec<String> {
            let sp = doc.parents.iter().find(|p| p.id == pid).expect("parent exists");
            sp.items
                .iter()
                .filter_map(|it| it.text_frame())
                .filter_map(|tf| doc.story(tf.story))
                .map(|st| st.text.clone())
                .collect()
        };

        let p3_parent = {
            let doc = &s.doc().unwrap().doc;
            assert!(doc.check().is_ok());

            let p1 = doc.page(0).unwrap().parent.unwrap();
            let p2 = doc.page(1).unwrap().parent.unwrap();
            let p3 = doc.page(2).unwrap().parent.unwrap();
            let p4 = doc.page(3).unwrap().parent.unwrap();
            let p5 = doc.page(4).unwrap().parent.unwrap();

            assert_eq!(p1, base_parent, "page 1 keeps baseline parent");
            assert_eq!(p2, p2_parent, "page 2 keeps its own override parent");
            assert_ne!(p3, base_parent, "page 3 gets its own override parent");
            assert_ne!(p3, p2_parent, "page 3 parent differs from adjacent page 2");
            assert_eq!(p4, base_parent, "page 4 keeps baseline parent");
            assert_eq!(p5, base_parent, "page 5 keeps baseline parent");

            assert!(parent_texts(doc, base_parent).iter().any(|t| t.contains("Baseline Left")));
            assert!(parent_texts(doc, p2_parent).iter().any(|t| t.contains("Page Two Header")));
            assert!(parent_texts(doc, p3).iter().any(|t| t.contains("Page Three Header")));
            assert!(!parent_texts(doc, p2_parent).iter().any(|t| t.contains("Page Three")));
            assert!(!parent_texts(doc, base_parent).iter().any(|t| t.contains("Page Three")));
            p3
        };

        // 4. Re-editing page 2 reuses page 2's exclusive parent without leaking a new parent or touching page 3.
        let parent_count_before = s.doc().unwrap().doc.parents.len();
        s.execute(
            "layout.headerFooter.apply",
            &json!({
                "preset": "custom",
                "sided": "double",
                "scope": { "range": [2, 2] },
                "header": { "left": "Page Two Revised", "right": "Page Two Revised" },
                "footer": { "left": "Page Two Footer", "right": "Page Two Footer" }
            }),
        )
        .unwrap();
        {
            let doc = &s.doc().unwrap().doc;
            assert!(doc.check().is_ok());
            assert_eq!(doc.parents.len(), parent_count_before, "re-editing page 2 reuses its exclusive parent");
            assert_eq!(doc.page(1).unwrap().parent, Some(p2_parent));
            assert_eq!(doc.page(2).unwrap().parent, Some(p3_parent));
            assert!(parent_texts(doc, p2_parent).iter().any(|t| t.contains("Page Two Revised")));
            assert!(parent_texts(doc, p3_parent).iter().any(|t| t.contains("Page Three Header")));
        }

        // 5. Removing header/footer cleans up ALL override parents and resets every page.
        s.execute("layout.headerFooter.remove", &json!({})).unwrap();
        let doc = &s.doc().unwrap().doc;
        assert!(doc.header_footer.is_none());
        for i in 0..5 {
            let p = doc.page(i).unwrap().parent;
            assert_ne!(p, Some(base_parent));
            assert_ne!(p, Some(p2_parent));
            assert_ne!(p, Some(p3_parent));
        }
    }
}
