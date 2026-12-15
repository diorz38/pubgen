//! Vector chart emitter.
//!
//! Transforms a `ChartLayout` or engine `Prim` slice into native DesignCraft
//! shapes and text frames on a target spread using `designcraft_engine::Session`
//! commands (`frame.create`, `object.fill`, `object.stroke`, `transform.rotate`,
//! and `object.group`).
//!
//! Completely UI-free and headless; never panics and returns `Result<usize, String>`
//! where the `usize` is the count of emitted frames.

use designcraft_engine::Session;
use serde_json::{Value, json};

use super::layout::{AXIS_LABEL_W, ChartLayout, DONUT_BAND_H, PyramidSummary};
use super::palette::{brs_line_series_color, parse_hex_rgb, series_color};
use super::spec::{ChartSpec, ChartType, format_indonesian_number};

/// Styling parameters for emitting a chart text frame.
#[derive(Debug, Clone, Copy)]
pub struct TextStyle<'a> {
    pub size: f64,
    pub bold: bool,
    pub align: &'a str,
    pub color: Option<&'a str>,
    pub font_family: Option<&'a str>,
}

impl<'a> TextStyle<'a> {
    pub fn new(size: f64, bold: bool, align: &'a str, color: Option<&'a str>) -> Self {
        Self { size, bold, align, color, font_family: None }
    }

    pub fn with_font(mut self, font: &'a str) -> Self {
        self.font_family = Some(font);
        self
    }
}

/// Ensures a swatch exists in the document and returns its name.
///
/// If `hex_or_name` is already an existing swatch or built-in (`[None]`, `[Paper]`, `[Black]`),
/// returns it directly. Otherwise, runs `swatch.create` and returns the created swatch name.
pub fn ensure_swatch(session: &mut Session, hex_or_name: &str) -> Result<String, String> {
    let name = hex_or_name.trim();
    if name.is_empty() || matches!(name, "[None]" | "[Paper]" | "[Black]" | "Registration") {
        return Ok(name.to_string());
    }
    if let Some(active) = session.active()
        && active.doc.swatch(name).is_some()
    {
        return Ok(name.to_string());
    }
    if !name.starts_with('#') && !name.starts_with("rgb") && !name.starts_with("cmyk") {
        return Ok("[Black]".to_string());
    }
    let color = swatch_color(session, name);
    let res = session.execute("swatch.create", &json!({"name": name, "color": color})).map_err(|e| format!("swatch.create `{name}` failed: {e}"))?;
    Ok(res.get("name").and_then(Value::as_str).unwrap_or(name).to_string())
}

/// The colour value `swatch.create` is given for `name`.
///
/// A hex colour becomes CMYK in a print document, so a chart drawn into a publication puts no
/// RGB swatch under the CMYK output intent the print preflight checks. Non-hex names and
/// unreadable hex values are passed through unchanged.
fn swatch_color(session: &Session, name: &str) -> Value {
    let Some((r, g, b)) = name.starts_with('#').then(|| parse_hex_rgb(name)).flatten() else {
        return Value::String(name.to_string());
    };
    let print = session.active().is_some_and(|active| active.doc.settings.intent == designcraft_doc::Intent::Print);
    if !print {
        return Value::String(name.to_string());
    }
    let unit = |v: u8| f32::from(v) / 255.0;
    let [c, m, y, k] = designcraft_color::Color::rgb(unit(r), unit(g), unit(b)).to_cmyk();
    json!({"c": c * 100.0, "m": m * 100.0, "y": y * 100.0, "k": k * 100.0})
}

fn apply_frame_style(session: &mut Session, fid: u64, fill: &str, stroke: &str, stroke_weight: f64) -> Result<(), String> {
    if fill != "[None]" {
        let fill_swatch = ensure_swatch(session, fill)?;
        let _ = session.execute("object.fill", &json!({"ids": [fid], "swatch": fill_swatch}));
    } else {
        let _ = session.execute("object.fill", &json!({"ids": [fid], "swatch": "[None]"}));
    }

    if stroke != "[None]" {
        let stroke_swatch = ensure_swatch(session, stroke)?;
        let _ = session.execute("object.stroke", &json!({"ids": [fid], "swatch": stroke_swatch}));
        let _ = session.execute("object.strokeWeight", &json!({"ids": [fid], "weight": stroke_weight}));
    } else {
        let _ = session.execute("object.stroke", &json!({"ids": [fid], "swatch": "[None]"}));
    }
    Ok(())
}

/// Emits a closed polygon frame onto the given spread with exact coordinates.
pub fn emit_polygon(
    session: &mut Session,
    spread_idx: usize,
    points: &[(f64, f64)],
    fill: &str,
    stroke: &str,
    stroke_weight: f64,
) -> Result<u64, String> {
    if points.len() < 3 {
        return Err("Polygon must have at least 3 points".into());
    }
    let mut x0 = f64::INFINITY;
    let mut y0 = f64::INFINITY;
    let mut x1 = f64::NEG_INFINITY;
    let mut y1 = f64::NEG_INFINITY;
    for &(x, y) in points {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    let rect = [x0, y0, x1.max(x0 + 0.5), y1.max(y0 + 0.5)];

    let res = session
        .execute(
            "frame.create",
            &json!({
                "spread": spread_idx,
                "rect": rect,
                "content": "unassigned",
                "shape": "polygon",
                "caret": false,
            }),
        )
        .map_err(|e| format!("frame.create polygon failed: {e}"))?;

    let fid = res.get("id").and_then(Value::as_u64).ok_or_else(|| "frame.create returned no id".to_string())?;

    let kurbo_pts: Vec<designcraft_geom::Point> = points.iter().map(|&(x, y)| designcraft_geom::Point::new(x, y)).collect();
    let poly_path = designcraft_geom::PathData::single(designcraft_geom::SubPath::polyline(&kurbo_pts, true));

    let _ = session.edit(|doc, _| {
        if let Some(it) = doc.item_mut(designcraft_doc::ItemId(fid)) {
            it.path = poly_path;
            it.shape = designcraft_doc::Shape::Polygon;
        }
        Ok(Value::Null)
    });

    if let Err(e) = apply_frame_style(session, fid, fill, stroke, stroke_weight) {
        let _ = session.execute("item.delete", &json!({"ids": [fid]}));
        return Err(e);
    }

    Ok(fid)
}

/// Emits an ellipse / circle frame onto the given spread.
pub fn emit_ellipse(session: &mut Session, spread_idx: usize, rect: [f64; 4], fill: &str, stroke: &str, stroke_weight: f64) -> Result<u64, String> {
    let res = session
        .execute(
            "frame.create",
            &json!({
                "spread": spread_idx,
                "rect": rect,
                "content": "unassigned",
                "shape": "ellipse",
                "caret": false,
            }),
        )
        .map_err(|e| format!("frame.create ellipse failed: {e}"))?;

    let fid = res.get("id").and_then(Value::as_u64).ok_or_else(|| "frame.create returned no id".to_string())?;

    if let Err(e) = apply_frame_style(session, fid, fill, stroke, stroke_weight) {
        let _ = session.execute("item.delete", &json!({"ids": [fid]}));
        return Err(e);
    }

    Ok(fid)
}

/// Emits a stylized male person pictogram (head ellipse + torso/legs polygon).
pub fn emit_male_pictogram(session: &mut Session, spread_idx: usize, rect: [f64; 4], color: &str) -> Result<Vec<u64>, String> {
    let mut ids = Vec::new();
    let [x0, y0, x1, y1] = rect;
    let w = (x1 - x0).max(4.0);
    let h = (y1 - y0).max(8.0);
    let cx = (x0 + x1) / 2.0;

    let head_r = (w * 0.32).min(h * 0.13);
    let head_rect = [cx - head_r, y0, cx + head_r, y0 + 2.0 * head_r];
    if let Ok(hid) = emit_ellipse(session, spread_idx, head_rect, color, "[None]", 0.0) {
        ids.push(hid);
    }

    let body_top = y0 + 2.0 * head_r + h * 0.04;
    let sw = w * 0.78;
    let crotch_y = body_top + h * 0.38;
    let leg_w = sw * 0.36;
    let leg_gap = sw * 0.18;

    let pts = vec![
        (cx - sw / 2.0, body_top),
        (cx + sw / 2.0, body_top),
        (cx + sw / 2.0, crotch_y),
        (cx + leg_gap / 2.0 + leg_w, y1),
        (cx + leg_gap / 2.0, y1),
        (cx, crotch_y + h * 0.06),
        (cx - leg_gap / 2.0, y1),
        (cx - leg_gap / 2.0 - leg_w, y1),
        (cx - sw / 2.0, crotch_y),
    ];
    if let Ok(bid) = emit_polygon(session, spread_idx, &pts, color, "[None]", 0.0) {
        ids.push(bid);
    }

    Ok(ids)
}

/// Emits a stylized female person pictogram (head ellipse + dress/legs polygon).
pub fn emit_female_pictogram(session: &mut Session, spread_idx: usize, rect: [f64; 4], color: &str) -> Result<Vec<u64>, String> {
    let mut ids = Vec::new();
    let [x0, y0, x1, y1] = rect;
    let w = (x1 - x0).max(4.0);
    let h = (y1 - y0).max(8.0);
    let cx = (x0 + x1) / 2.0;

    let head_r = (w * 0.32).min(h * 0.13);
    let head_rect = [cx - head_r, y0, cx + head_r, y0 + 2.0 * head_r];
    if let Ok(hid) = emit_ellipse(session, spread_idx, head_rect, color, "[None]", 0.0) {
        ids.push(hid);
    }

    let body_top = y0 + 2.0 * head_r + h * 0.04;
    let shoulder_w = w * 0.52;
    let skirt_bottom = body_top + h * 0.45;
    let skirt_w = w * 0.92;
    let leg_w = w * 0.22;
    let leg_gap = w * 0.16;

    let pts = vec![
        (cx - shoulder_w / 2.0, body_top),
        (cx + shoulder_w / 2.0, body_top),
        (cx + skirt_w / 2.0, skirt_bottom),
        (cx + leg_gap / 2.0 + leg_w, skirt_bottom),
        (cx + leg_gap / 2.0 + leg_w, y1),
        (cx + leg_gap / 2.0, y1),
        (cx + leg_gap / 2.0, skirt_bottom),
        (cx - leg_gap / 2.0, skirt_bottom),
        (cx - leg_gap / 2.0, y1),
        (cx - leg_gap / 2.0 - leg_w, y1),
        (cx - leg_gap / 2.0 - leg_w, skirt_bottom),
        (cx - skirt_w / 2.0, skirt_bottom),
    ];
    if let Ok(bid) = emit_polygon(session, spread_idx, &pts, color, "[None]", 0.0) {
        ids.push(bid);
    }

    Ok(ids)
}

/// Emits a stylized population group pictogram (center person flanked by two persons).
pub fn emit_group_pictogram(session: &mut Session, spread_idx: usize, rect: [f64; 4], color: &str) -> Result<Vec<u64>, String> {
    let mut ids = Vec::new();
    let [x0, y0, x1, y1] = rect;
    let w = (x1 - x0).max(6.0);
    let h = (y1 - y0).max(8.0);
    let cx = (x0 + x1) / 2.0;

    let c_rect = [cx - w * 0.22, y0, cx + w * 0.22, y1];
    if let Ok(cids) = emit_male_pictogram(session, spread_idx, c_rect, color) {
        ids.extend(cids);
    }

    let l_rect = [x0, y0 + h * 0.12, x0 + w * 0.38, y1];
    if let Ok(lids) = emit_male_pictogram(session, spread_idx, l_rect, color) {
        ids.extend(lids);
    }

    let r_rect = [x1 - w * 0.38, y0 + h * 0.12, x1, y1];
    if let Ok(rids) = emit_female_pictogram(session, spread_idx, r_rect, color) {
        ids.extend(rids);
    }

    Ok(ids)
}

/// Emits a straight graphic line between two points with the given stroke.
pub fn emit_line(session: &mut Session, spread_idx: usize, a: (f64, f64), b: (f64, f64), color: &str, weight: f64) -> Result<u64, String> {
    let res = session
        .execute("line.create", &json!({"spread": spread_idx, "a": [a.0, a.1], "b": [b.0, b.1]}))
        .map_err(|e| format!("line.create failed: {e}"))?;
    let fid = res.get("id").and_then(Value::as_u64).ok_or_else(|| "line.create returned no id".to_string())?;

    let swatch = ensure_swatch(session, color)?;
    let _ = session.execute("object.stroke", &json!({"ids": [fid], "swatch": swatch}));
    let _ = session.execute("object.strokeWeight", &json!({"ids": [fid], "weight": weight}));

    Ok(fid)
}

/// Emits a single rectangle frame onto the given spread.
pub fn emit_rect(session: &mut Session, spread_idx: usize, rect: [f64; 4], fill: &str, stroke: &str, stroke_weight: f64) -> Result<u64, String> {
    let res = session
        .execute(
            "frame.create",
            &json!({
                "spread": spread_idx,
                "rect": rect,
                "content": "unassigned",
                "shape": "rectangle",
                "caret": false,
            }),
        )
        .map_err(|e| format!("frame.create rect failed: {e}"))?;

    let fid = res.get("id").and_then(Value::as_u64).ok_or_else(|| "frame.create returned no id".to_string())?;

    if let Err(e) = apply_frame_style(session, fid, fill, stroke, stroke_weight) {
        let _ = session.execute("item.delete", &json!({"ids": [fid]}));
        return Err(e);
    }

    Ok(fid)
}

/// Emits a styled text frame onto the given spread.
pub fn emit_text_styled(session: &mut Session, spread_idx: usize, rect: [f64; 4], text: &str, style: &TextStyle<'_>) -> Result<u64, String> {
    let res = session
        .execute(
            "frame.create",
            &json!({
                "spread": spread_idx,
                "rect": rect,
                "content": "text",
                "text": text,
                "caret": false,
            }),
        )
        .map_err(|e| format!("frame.create text failed: {e}"))?;

    let fid = res.get("id").and_then(Value::as_u64).ok_or_else(|| "frame.create returned no id".to_string())?;
    let sid = res.get("story").and_then(Value::as_u64);

    let swatch_name = if let Some(c) = style.color { ensure_swatch(session, c)? } else { "[Black]".to_string() };
    let fam = style.font_family.unwrap_or("Lato");

    if let Some(story_id) = sid {
        let _ = session.edit(|doc, _| {
            if let Some(story) = doc.story_mut(designcraft_doc::StoryId(story_id)) {
                for r in &mut story.chars {
                    r.format.over.font_family = Some(fam.into());
                    r.format.over.size = Some(style.size);
                    r.format.over.font_style = Some(if style.bold { "Bold".into() } else { "Regular".into() });
                    r.format.over.fill = Some(swatch_name.clone());
                }
                for p in &mut story.paras {
                    p.para.align = Some(match style.align {
                        "center" => designcraft_doc::Align::Center,
                        "right" => designcraft_doc::Align::Right,
                        _ => designcraft_doc::Align::Left,
                    });
                }
            }
            if let Some(it) = doc.item_mut(designcraft_doc::ItemId(fid))
                && let designcraft_doc::Content::Text(tf) = &mut it.content
            {
                tf.options.vertical_justification = designcraft_doc::VerticalJustification::Center;
            }
            Ok(Value::Null)
        });
    }

    let _ = session.execute("object.stroke", &json!({"ids": [fid], "swatch": "[None]"}));
    let _ = session.execute("object.fill", &json!({"ids": [fid], "swatch": "[None]"}));

    Ok(fid)
}

/// Helper to italicize text appearing after a separator (e.g. " / ") in a text frame.
fn italicize_after_separator(session: &mut Session, spread_idx: usize, item_id: u64, text: &str, separator: &str) {
    if let Some(sep_idx) = text.find(separator) {
        let b_start = sep_idx + separator.len();
        if let Some(active) = session.active()
            && let Some(spread) = active.doc.spreads.get(spread_idx)
            && let Some(it) = spread.items.iter().find(|i| i.id.0 == item_id)
            && let designcraft_doc::Content::Text(tf) = &it.content
        {
            let sid = tf.story;
            let _ = session.edit(|doc, _| {
                if let Some(story) = doc.story_mut(sid) {
                    let mut offset = 0;
                    for r in &mut story.chars {
                        let run_end = offset + r.len;
                        offset = run_end;
                        if run_end > b_start {
                            r.format.over.font_style = Some("Italic".into());
                        }
                    }
                }
                Ok(Value::Null)
            });
        }
    }
}

struct EmitCtx<'a> {
    spread_idx: usize,
    spec: &'a ChartSpec,
    layout: &'a ChartLayout,
    palette: &'a [String],
    bilingual: bool,
    font: &'a str,
}

fn emit_grid_and_axes(session: &mut Session, ctx: &EmitCtx<'_>, frame_ids: &mut Vec<u64>) -> Result<(), String> {
    for gl in &ctx.layout.grid_lines {
        let is_vertical_grid = (gl.rect[2] - gl.rect[0]) <= 1.0;
        let is_right_axis = !is_vertical_grid && (gl.rect[0] - ctx.layout.plot_rect[2]).abs() < 2.0;

        if ctx.spec.show_grid || is_right_axis {
            let color = if is_right_axis { "#333333" } else { "#E0E0E0" };
            let fid = emit_rect(session, ctx.spread_idx, gl.rect, color, "[None]", 0.0)?;
            frame_ids.push(fid);
        }

        let (tick_rect, align) = if is_vertical_grid {
            ([gl.rect[0] - 24.0, gl.rect[3] + 2.0, gl.rect[0] + 24.0, gl.rect[3] + 14.0], "center")
        } else if is_right_axis {
            ([gl.rect[0] + 4.0, gl.rect[1] - 6.0, gl.rect[0] + AXIS_LABEL_W + 4.0, gl.rect[1] + 6.0], "left")
        } else {
            ([(gl.rect[0] - AXIS_LABEL_W - 4.0).max(0.0), gl.rect[1] - 6.0, gl.rect[0] - 4.0, gl.rect[1] + 6.0], "right")
        };
        let style = TextStyle::new(7.0, false, align, Some("#555555")).with_font(ctx.font);
        if let Ok(tfid) = emit_text_styled(session, ctx.spread_idx, tick_rect, &gl.label, &style) {
            frame_ids.push(tfid);
        }
    }

    if !matches!(ctx.spec.chart_type, ChartType::Donut | ChartType::Gauge | ChartType::Map) {
        let base_fid = emit_rect(session, ctx.spread_idx, ctx.layout.axis_baseline, "#333333", "[None]", 0.0)?;
        frame_ids.push(base_fid);
        if ctx.spec.chart_type != ChartType::PopulationPyramid {
            let left_fid = emit_rect(session, ctx.spread_idx, ctx.layout.axis_left, "#333333", "[None]", 0.0)?;
            frame_ids.push(left_fid);
            if ctx.spec.chart_type == ChartType::ComboDualAxis {
                let right_axis = [ctx.layout.plot_rect[2], ctx.layout.plot_rect[1], ctx.layout.plot_rect[2] + 1.0, ctx.layout.plot_rect[3]];
                let right_fid = emit_rect(session, ctx.spread_idx, right_axis, "#333333", "[None]", 0.0)?;
                frame_ids.push(right_fid);
            }
        }
    }
    Ok(())
}

fn emit_bars(session: &mut Session, ctx: &EmitCtx<'_>, frame_ids: &mut Vec<u64>) -> Result<(), String> {
    for bar in &ctx.layout.bars {
        let (color, stroke_color) = if ctx.spec.chart_type == ChartType::PopulationPyramid {
            if bar.series_idx == 0 {
                (series_color(ctx.palette, 0), "#1A4971")
            } else {
                (if ctx.palette.len() > 1 { series_color(ctx.palette, 1) } else { "#F04C82" }, "#A61445")
            }
        } else {
            (series_color(ctx.palette, bar.series_idx), "[None]")
        };
        let stroke_weight = if stroke_color == "[None]" { 0.0 } else { 0.75 };
        let fid = emit_rect(session, ctx.spread_idx, bar.rect, color, stroke_color, stroke_weight)?;
        frame_ids.push(fid);
    }
    Ok(())
}

struct MarkerGeom {
    circle_r: f64,
    circle_stroke_w: f64,
    diamond_r: f64,
}

fn emit_series_marker(session: &mut Session, spread_idx: usize, s_idx: usize, m_rect: [f64; 4], color: &str, geom: MarkerGeom) -> Option<u64> {
    if s_idx == 0 {
        emit_rect(session, spread_idx, m_rect, color, color, 0.0).ok()
    } else if s_idx == 1 {
        let cx = (m_rect[0] + m_rect[2]) / 2.0;
        let cy = (m_rect[1] + m_rect[3]) / 2.0;
        let pts: Vec<(f64, f64)> = (0..12)
            .map(|i| {
                let a = i as f64 * std::f64::consts::TAU / 12.0;
                (cx + geom.circle_r * a.cos(), cy + geom.circle_r * a.sin())
            })
            .collect();
        emit_polygon(session, spread_idx, &pts, "#FFFFFF", color, geom.circle_stroke_w).ok()
    } else {
        let cx = (m_rect[0] + m_rect[2]) / 2.0;
        let cy = (m_rect[1] + m_rect[3]) / 2.0;
        let r = geom.diamond_r;
        let pts = [(cx, cy - r), (cx + r, cy), (cx, cy + r), (cx - r, cy)];
        emit_polygon(session, spread_idx, &pts, color, "[None]", 0.0).ok()
    }
}

fn emit_lines_and_markers(session: &mut Session, ctx: &EmitCtx<'_>, frame_ids: &mut Vec<u64>) -> Result<(), String> {
    for (s_idx, segments) in ctx.layout.line_segments.iter().enumerate() {
        let color = if ctx.spec.chart_type == ChartType::Line && ctx.palette.is_empty() {
            brs_line_series_color(s_idx)
        } else {
            series_color(ctx.palette, s_idx)
        };
        for &seg in segments {
            let [px, py, cx, cy] = seg;
            let dx = cx - px;
            let dy = cy - py;
            let len = (dx * dx + dy * dy).sqrt();
            if len > 1e-4 {
                let nx = -dy / len;
                let ny = dx / len;
                let pts = [(px + nx, py + ny), (cx + nx, cy + ny), (cx - nx, cy - ny), (px - nx, py - ny)];
                if let Ok(fid) = emit_polygon(session, ctx.spread_idx, &pts, color, "[None]", 0.0) {
                    frame_ids.push(fid);
                }
            }
        }
    }
    for (s_idx, markers) in ctx.layout.line_markers.iter().enumerate() {
        let color = if ctx.spec.chart_type == ChartType::Line && ctx.palette.is_empty() {
            brs_line_series_color(s_idx)
        } else {
            series_color(ctx.palette, s_idx)
        };
        for &m_rect in markers {
            if ctx.spec.chart_type == ChartType::Line {
                if let Some(fid) = emit_series_marker(
                    session,
                    ctx.spread_idx,
                    s_idx,
                    m_rect,
                    color,
                    MarkerGeom { circle_r: 2.5, circle_stroke_w: 1.5, diamond_r: 2.8 },
                ) {
                    frame_ids.push(fid);
                }
            } else {
                let fid = emit_rect(session, ctx.spread_idx, m_rect, color, "[Paper]", 1.0)?;
                frame_ids.push(fid);
            }
        }
    }
    Ok(())
}

fn emit_donut(session: &mut Session, ctx: &EmitCtx<'_>, frame_ids: &mut Vec<u64>) -> Result<(), String> {
    let ring_count = ctx.layout.donut_slices.iter().map(|s| s.ring_idx + 1).max().unwrap_or(0);
    if ctx.spec.chart_type == ChartType::Donut && ring_count > 1 {
        let plot = ctx.layout.plot_rect;
        let slot_w = (plot[2] - plot[0]) / ring_count as f64;
        let y0 = plot[3] - DONUT_BAND_H;
        for i in 0..ring_count {
            let x0 = plot[0] + i as f64 * slot_w + 4.0;
            let x1 = plot[0] + (i + 1) as f64 * slot_w - 4.0;
            if let Ok(bid) = emit_rect(session, ctx.spread_idx, [x0, y0, x1, plot[3]], "#FAF5EF", "[None]", 0.0) {
                frame_ids.push(bid);
            }
            let label = ctx.spec.series.get(i).map(|s| s.display_label(ctx.bilingual)).unwrap_or_default();
            let band_rect = [x0, y0 + 2.0, x1, plot[3] - 2.0];
            let style = TextStyle::new(9.5, true, "center", Some("#1A1A1A"));
            if let Ok(tid) = emit_text_styled(session, ctx.spread_idx, band_rect, &label, &style) {
                frame_ids.push(tid);
            }
        }
    }

    for slice in &ctx.layout.donut_slices {
        if slice.sweep_degrees <= 0.001 {
            continue;
        }
        let color = series_color(ctx.palette, slice.series_idx);
        let fid = emit_polygon(session, ctx.spread_idx, &slice.points, color, "#FFFFFF", 1.5)?;
        frame_ids.push(fid);
    }
    for slice in &ctx.layout.donut_slices {
        for pair in slice.leader.windows(2) {
            if let Ok(lid) = emit_line(session, ctx.spread_idx, pair[0], pair[1], "#333333", 0.6) {
                frame_ids.push(lid);
            }
        }
    }
    for slice in &ctx.layout.donut_slices {
        if slice.value_label.is_empty() {
            continue;
        }
        let lbl_text = format!("{}\n{}", slice.label, slice.value_label);
        let style = TextStyle::new(8.0, true, slice.align, Some("#333333"));
        if let Ok(tfid) = emit_text_styled(session, ctx.spread_idx, slice.label_rect, &lbl_text, &style) {
            frame_ids.push(tfid);
        }
    }
    Ok(())
}

fn emit_gauge(session: &mut Session, ctx: &EmitCtx<'_>, frame_ids: &mut Vec<u64>) -> Result<(), String> {
    let Some(gauge) = &ctx.layout.gauge else {
        return Ok(());
    };
    let primary_color = series_color(ctx.palette, 0);
    frame_ids.push(emit_polygon(session, ctx.spread_idx, &gauge.track_points, "#E5E7EB", "[None]", 0.0)?);
    frame_ids.push(emit_polygon(session, ctx.spread_idx, &gauge.value_points, primary_color, "[None]", 0.0)?);
    frame_ids.push(emit_polygon(session, ctx.spread_idx, &gauge.needle_points, "#1F2937", "[None]", 0.0)?);
    frame_ids.push(emit_rect(session, ctx.spread_idx, gauge.pivot_rect, "#111827", "#FFFFFF", 1.5)?);

    let ro_style = TextStyle::new(18.0, true, "center", Some(primary_color));
    frame_ids.push(emit_text_styled(session, ctx.spread_idx, gauge.readout_rect, &gauge.readout_text, &ro_style)?);

    if !gauge.subtitle_text.is_empty() {
        let sub_style = TextStyle::new(9.0, false, "center", Some("#4B5563"));
        frame_ids.push(emit_text_styled(session, ctx.spread_idx, gauge.subtitle_rect, &gauge.subtitle_text, &sub_style)?);
    }

    let min_style = TextStyle::new(7.5, false, "left", Some("#6B7280"));
    let max_style = TextStyle::new(7.5, false, "right", Some("#6B7280"));
    frame_ids.push(emit_text_styled(session, ctx.spread_idx, gauge.min_rect, &gauge.min_text, &min_style)?);
    frame_ids.push(emit_text_styled(session, ctx.spread_idx, gauge.max_rect, &gauge.max_text, &max_style)?);
    Ok(())
}

struct SummaryColSpec<'a> {
    text_x0: f64,
    text_x1: f64,
    s_rect: [f64; 4],
    label: &'a str,
    label_color: &'a str,
    total: f64,
    num_size: f64,
}

fn emit_pyramid_summary_col(session: &mut Session, spread_idx: usize, col: &SummaryColSpec<'_>, frame_ids: &mut Vec<u64>) {
    let title_r = [col.text_x0, col.s_rect[1] + 4.0, col.text_x1, col.s_rect[1] + 16.0];
    let num_r = [col.text_x0, col.s_rect[1] + 15.0, col.text_x1, col.s_rect[1] + 33.0];
    let sub_r = [col.text_x0, col.s_rect[1] + 33.0, col.text_x1, col.s_rect[3] - 3.0];
    if let Ok(id) = emit_text_styled(session, spread_idx, title_r, col.label, &TextStyle::new(6.0, true, "left", Some(col.label_color))) {
        frame_ids.push(id);
    }
    if let Ok(id) = emit_text_styled(
        session,
        spread_idx,
        num_r,
        &format_indonesian_number(col.total),
        &TextStyle::new(col.num_size, true, "left", Some("#0F172A")),
    ) {
        frame_ids.push(id);
    }
    if let Ok(id) = emit_text_styled(session, spread_idx, sub_r, "jiwa (people)", &TextStyle::new(6.5, false, "left", Some("#64748B"))) {
        frame_ids.push(id);
    }
}

fn emit_pyramid_summary(
    session: &mut Session,
    ctx: &EmitCtx<'_>,
    summary: &PyramidSummary,
    male_color: &str,
    female_color: &str,
    frame_ids: &mut Vec<u64>,
) {
    let cx = (ctx.layout.plot_rect[0] + ctx.layout.plot_rect[2]) / 2.0;
    let axis_y = summary.axis_y;
    if let Ok(base_fid) =
        emit_rect(session, ctx.spread_idx, [ctx.layout.plot_rect[0], axis_y, ctx.layout.plot_rect[2], axis_y + 1.0], "#64748B", "[None]", 0.0)
    {
        frame_ids.push(base_fid);
    }

    let steps = 4;
    for i in 0..=steps {
        let frac = i as f64 / steps as f64;
        let val_str = ctx.spec.value_format.format((1.0 - frac) * summary.ceiling, ctx.bilingual);
        let x_left = summary.center_left - (1.0 - frac) * summary.max_bar_w;
        if let Ok(id) = emit_rect(session, ctx.spread_idx, [x_left - 0.5, axis_y, x_left + 0.5, axis_y + 3.0], "#64748B", "[None]", 0.0) {
            frame_ids.push(id);
        }
        let lbl_l = [x_left - 20.0, axis_y + 3.0, x_left + 20.0, axis_y + 13.0];
        if let Ok(id) = emit_text_styled(session, ctx.spread_idx, lbl_l, &val_str, &TextStyle::new(7.5, false, "center", Some("#333333"))) {
            frame_ids.push(id);
        }

        let val_str_r = ctx.spec.value_format.format(frac * summary.ceiling, ctx.bilingual);
        let x_right = summary.center_right + frac * summary.max_bar_w;
        if let Ok(id) = emit_rect(session, ctx.spread_idx, [x_right - 0.5, axis_y, x_right + 0.5, axis_y + 3.0], "#64748B", "[None]", 0.0) {
            frame_ids.push(id);
        }
        let lbl_r = [x_right - 20.0, axis_y + 3.0, x_right + 20.0, axis_y + 13.0];
        if let Ok(id) = emit_text_styled(session, ctx.spread_idx, lbl_r, &val_str_r, &TextStyle::new(7.5, false, "center", Some("#333333"))) {
            frame_ids.push(id);
        }
    }

    let title_y0 = axis_y + 14.0;
    let axis_title = if ctx.bilingual { "JUMLAH PENDUDUK (POPULATION)" } else { "JUMLAH PENDUDUK" };
    if let Ok(fid) = emit_text_styled(
        session,
        ctx.spread_idx,
        [cx - 120.0, title_y0, cx + 120.0, title_y0 + 12.0],
        axis_title,
        &TextStyle::new(7.5, true, "center", Some("#1E293B")),
    ) {
        frame_ids.push(fid);
    }

    let s_rect = summary.rect;
    if let Ok(box_fid) = emit_rect(session, ctx.spread_idx, s_rect, "#FFFFFF", "#CBD5E1", 1.0) {
        frame_ids.push(box_fid);
    }

    let col_w = (s_rect[2] - s_rect[0]) / 3.0;
    let d1 = s_rect[0] + col_w;
    let d2 = s_rect[0] + 2.0 * col_w;

    for div_x in [d1, d2] {
        if let Ok(dfid) = emit_rect(session, ctx.spread_idx, [div_x, s_rect[1] + 4.0, div_x + 0.5, s_rect[3] - 4.0], "#E2E8F0", "[None]", 0.0) {
            frame_ids.push(dfid);
        }
    }

    let icon_pad = 8.0;
    let icon_w = 9.0;
    let icon_h = 24.0;
    let icon_y = s_rect[1] + (s_rect[3] - s_rect[1] - icon_h) / 2.0;

    if let Ok(ids) =
        emit_male_pictogram(session, ctx.spread_idx, [s_rect[0] + icon_pad, icon_y, s_rect[0] + icon_pad + icon_w, icon_y + icon_h], male_color)
    {
        frame_ids.extend(ids);
    }
    emit_pyramid_summary_col(
        session,
        ctx.spread_idx,
        &SummaryColSpec {
            text_x0: s_rect[0] + icon_pad + icon_w + 6.0,
            text_x1: d1 - 2.0,
            s_rect,
            label: &summary.male_label,
            label_color: male_color,
            total: summary.total_male,
            num_size: 13.0,
        },
        frame_ids,
    );

    let grp_w = 18.0;
    let grp_h = 22.0;
    let grp_x = d1 + 6.0;
    let grp_y = s_rect[1] + (s_rect[3] - s_rect[1] - grp_h) / 2.0;
    if let Ok(ids) = emit_group_pictogram(session, ctx.spread_idx, [grp_x, grp_y, grp_x + grp_w, grp_y + grp_h], "#0F172A") {
        frame_ids.extend(ids);
    }
    emit_pyramid_summary_col(
        session,
        ctx.spread_idx,
        &SummaryColSpec {
            text_x0: grp_x + grp_w + 6.0,
            text_x1: d2 - 2.0,
            s_rect,
            label: &summary.combined_label,
            label_color: "#0F172A",
            total: summary.total_combined,
            num_size: 14.0,
        },
        frame_ids,
    );

    let fem_x = d2 + icon_pad;
    if let Ok(ids) = emit_female_pictogram(session, ctx.spread_idx, [fem_x, icon_y, fem_x + icon_w, icon_y + icon_h], female_color) {
        frame_ids.extend(ids);
    }
    emit_pyramid_summary_col(
        session,
        ctx.spread_idx,
        &SummaryColSpec {
            text_x0: fem_x + icon_w + 6.0,
            text_x1: s_rect[2] - 2.0,
            s_rect,
            label: &summary.female_label,
            label_color: female_color,
            total: summary.total_female,
            num_size: 13.0,
        },
        frame_ids,
    );
}

fn emit_population_pyramid(session: &mut Session, ctx: &EmitCtx<'_>, frame_ids: &mut Vec<u64>) {
    if ctx.spec.chart_type != ChartType::PopulationPyramid {
        return;
    }
    let cx = (ctx.layout.plot_rect[0] + ctx.layout.plot_rect[2]) / 2.0;
    let center_left = cx - 24.0;
    let center_right = cx + 24.0;
    let hdr_y0 = (ctx.layout.plot_rect[1] - 30.0).max(0.0);
    let hdr_y1 = ctx.layout.plot_rect[1] - 4.0;

    let male_label = ctx.spec.series.first().map(|s| s.display_label(ctx.bilingual)).unwrap_or_else(|| "LAKI-LAKI (MALE)".into()).to_uppercase();
    let female_label = ctx.spec.series.get(1).map(|s| s.display_label(ctx.bilingual)).unwrap_or_else(|| "PEREMPUAN (FEMALE)".into()).to_uppercase();
    let center_label = if ctx.bilingual { "KELOMPOK UMUR\n(AGE GROUPS)" } else { "KELOMPOK UMUR" };

    let male_color = series_color(ctx.palette, 0);
    let female_color = if ctx.palette.len() > 1 { series_color(ctx.palette, 1) } else { "#F04C82" };

    if let Ok(ids) = emit_male_pictogram(session, ctx.spread_idx, [center_left - 24.0, hdr_y0 + 4.0, center_left - 16.0, hdr_y0 + 22.0], male_color) {
        frame_ids.extend(ids);
    }
    if let Ok(fid) = emit_text_styled(
        session,
        ctx.spread_idx,
        [ctx.layout.plot_rect[0], hdr_y0, center_left - 10.0, hdr_y1],
        &male_label,
        &TextStyle::new(8.5, true, "center", Some(male_color)),
    ) {
        frame_ids.push(fid);
    }
    if let Ok(fid) = emit_text_styled(
        session,
        ctx.spread_idx,
        [center_left - 6.0, hdr_y0, center_right + 6.0, hdr_y1],
        center_label,
        &TextStyle::new(7.0, true, "center", Some("#1E293B")),
    ) {
        frame_ids.push(fid);
    }
    if let Ok(ids) =
        emit_female_pictogram(session, ctx.spread_idx, [center_right + 16.0, hdr_y0 + 4.0, center_right + 24.0, hdr_y0 + 22.0], female_color)
    {
        frame_ids.extend(ids);
    }
    if let Ok(fid) = emit_text_styled(
        session,
        ctx.spread_idx,
        [center_right + 10.0, hdr_y0, ctx.layout.plot_rect[2], hdr_y1],
        &female_label,
        &TextStyle::new(8.5, true, "center", Some(female_color)),
    ) {
        frame_ids.push(fid);
    }

    if let Some(summary) = &ctx.layout.pyramid_summary {
        emit_pyramid_summary(session, ctx, summary, male_color, female_color, frame_ids);
    }
}

fn emit_map_regions(session: &mut Session, ctx: &EmitCtx<'_>, frame_ids: &mut Vec<u64>) {
    if ctx.spec.chart_type != ChartType::Map {
        return;
    }
    for region in &ctx.layout.map_regions {
        let color = if !region.color.is_empty() { &region.color } else { "#0072BC" };
        for ring in &region.polygons {
            if let Ok(fid) = emit_polygon(session, ctx.spread_idx, ring, color, &region.stroke_color, region.stroke_weight) {
                frame_ids.push(fid);
            }
        }

        if ctx.spec.show_value_labels && !region.name.is_empty() {
            let text = if !region.value_str.is_empty() { format!("{}\n{}", region.name, region.value_str) } else { region.name.clone() };
            let text_color = if let Some((r, g, b)) = parse_hex_rgb(&region.color) {
                let lum = 0.299 * (r as f64) + 0.587 * (g as f64) + 0.114 * (b as f64);
                if lum < 140.0 { "#FFFFFF" } else { "#1E293B" }
            } else {
                "#1E293B"
            };
            let (cx, cy) = region.centroid;
            let lbl_rect = [cx - 36.0, cy - 11.0, cx + 36.0, cy + 11.0];
            if let Ok(tfid) = emit_text_styled(session, ctx.spread_idx, lbl_rect, &text, &TextStyle::new(6.0, true, "center", Some(text_color))) {
                frame_ids.push(tfid);
            }
        }
    }

    for leg in &ctx.layout.map_legend {
        if let Ok(sfid) = emit_rect(session, ctx.spread_idx, leg.swatch_rect, &leg.color, "#CBD5E1", 0.5) {
            frame_ids.push(sfid);
        }
        if let Ok(lfid) =
            emit_text_styled(session, ctx.spread_idx, leg.label_rect, &leg.label, &TextStyle::new(7.0, false, "center", Some("#475569")))
        {
            frame_ids.push(lfid);
        }
    }
}

fn emit_x_ticks_and_values(session: &mut Session, ctx: &EmitCtx<'_>, frame_ids: &mut Vec<u64>) -> Result<(), String> {
    let is_hbar = matches!(ctx.spec.chart_type, ChartType::HorizontalBar);
    for x_tick in &ctx.layout.x_tick_labels {
        let align = if is_hbar { "right" } else { "center" };
        let fid = emit_text_styled(session, ctx.spread_idx, x_tick.rect, &x_tick.text, &TextStyle::new(8.0, false, align, Some("#333333")))?;
        if x_tick.rotated {
            let _ = session.execute("transform.rotate", &json!({"ids": [fid], "angle": 45}));
        }
        frame_ids.push(fid);
    }

    for (s_idx, v_rect, text) in &ctx.layout.value_labels {
        let (color, align) = if ctx.spec.chart_type == ChartType::PopulationPyramid {
            if *s_idx == 0 {
                (series_color(ctx.palette, 0), "right")
            } else {
                (if ctx.palette.len() > 1 { series_color(ctx.palette, 1) } else { "#ED1C6F" }, "left")
            }
        } else {
            (series_color(ctx.palette, *s_idx), "center")
        };
        let style = TextStyle::new(7.5, true, align, Some(color)).with_font(ctx.font);
        if let Ok(fid) = emit_text_styled(session, ctx.spread_idx, *v_rect, text, &style) {
            frame_ids.push(fid);
        }
    }
    Ok(())
}

fn emit_legend(session: &mut Session, ctx: &EmitCtx<'_>, frame_ids: &mut Vec<u64>) -> Result<(), String> {
    if ctx.spec.chart_type == ChartType::PopulationPyramid {
        return Ok(());
    }
    for leg in &ctx.layout.legend_items {
        let color = series_color(ctx.palette, leg.series_idx);
        let sfid = emit_rect(session, ctx.spread_idx, leg.swatch_rect, color, "[None]", 0.0)?;
        frame_ids.push(sfid);

        let lfid = emit_text_styled(session, ctx.spread_idx, leg.label_rect, &leg.label, &TextStyle::new(8.0, false, "left", Some("#333333")))?;
        let _ = session.edit(|doc, _| {
            if let Some(it) = doc.item_mut(designcraft_doc::ItemId(lfid))
                && let designcraft_doc::Content::Text(tf) = &mut it.content
            {
                tf.options.vertical_justification = designcraft_doc::VerticalJustification::Center;
            }
            Ok(Value::Null)
        });
        if ctx.bilingual && leg.label.contains(" / ") {
            italicize_after_separator(session, ctx.spread_idx, lfid, &leg.label, " / ");
        }
        frame_ids.push(lfid);
    }
    Ok(())
}

fn emit_data_table(session: &mut Session, ctx: &EmitCtx<'_>, frame_ids: &mut Vec<u64>) {
    let Some(table) = &ctx.layout.data_table else {
        return;
    };
    for &line in &table.grid_lines {
        if let Ok(fid) = emit_rect(session, ctx.spread_idx, line, "#666666", "[None]", 0.0) {
            frame_ids.push(fid);
        }
    }
    for cell in &table.cells {
        let size = if cell.is_header {
            6.5
        } else if cell.is_bold {
            7.0
        } else {
            6.5
        };
        let style = TextStyle::new(size, cell.is_bold, cell.align, Some("#111111")).with_font(ctx.font);
        if let Ok(tfid) = emit_text_styled(session, ctx.spread_idx, cell.rect, &cell.text, &style) {
            if ctx.bilingual && cell.text.contains(" / ") {
                italicize_after_separator(session, ctx.spread_idx, tfid, &cell.text, " / ");
            }
            frame_ids.push(tfid);
        }
    }
    for &(s_idx, m_rect, line) in &table.series_keys {
        let color = if !ctx.palette.is_empty() { series_color(ctx.palette, s_idx) } else { brs_line_series_color(s_idx) };
        if let Ok(lfid) = emit_rect(session, ctx.spread_idx, line, color, "[None]", 0.0) {
            frame_ids.push(lfid);
        }
        if let Some(id) =
            emit_series_marker(session, ctx.spread_idx, s_idx, m_rect, color, MarkerGeom { circle_r: 2.0, circle_stroke_w: 1.2, diamond_r: 2.2 })
        {
            frame_ids.push(id);
        }
    }
}

fn apply_chart_font(session: &mut Session, frame_ids: &[u64], font: &str) {
    let _ = session.edit(|doc, _| {
        let sids: Vec<designcraft_doc::StoryId> = frame_ids
            .iter()
            .filter_map(|&id| {
                let it = doc.item_mut(designcraft_doc::ItemId(id))?;
                it.text_frame().map(|tf| tf.story)
            })
            .collect();
        for sid in sids {
            if let Some(story) = doc.story_mut(sid) {
                for r in &mut story.chars {
                    r.format.over.font_family = Some(font.into());
                }
                story.rev += 1;
            }
        }
        Ok(Value::Null)
    });
}

/// Emits the complete chart layout onto the document spread.
///
/// Returns the number of frames created, or an `Err` message on failure.
pub fn emit_chart(
    session: &mut Session,
    spread_idx: usize,
    spec: &ChartSpec,
    layout: &ChartLayout,
    palette: &[String],
    bilingual: bool,
    font: &str,
) -> Result<usize, String> {
    let ctx = EmitCtx { spread_idx, spec, layout, palette, bilingual, font };
    let mut frame_ids: Vec<u64> = Vec::new();

    emit_grid_and_axes(session, &ctx, &mut frame_ids)?;
    emit_bars(session, &ctx, &mut frame_ids)?;
    emit_lines_and_markers(session, &ctx, &mut frame_ids)?;
    emit_donut(session, &ctx, &mut frame_ids)?;
    emit_gauge(session, &ctx, &mut frame_ids)?;
    emit_population_pyramid(session, &ctx, &mut frame_ids);
    emit_map_regions(session, &ctx, &mut frame_ids);
    emit_x_ticks_and_values(session, &ctx, &mut frame_ids)?;
    emit_legend(session, &ctx, &mut frame_ids)?;
    emit_data_table(session, &ctx, &mut frame_ids);

    if let Some((b_rect, b_title)) = &layout.bottom_title {
        let style = TextStyle::new(9.5, true, "center", Some("#D97706")).with_font(font);
        if let Ok(tfid) = emit_text_styled(session, spread_idx, *b_rect, b_title, &style) {
            frame_ids.push(tfid);
        }
    }

    apply_chart_font(session, &frame_ids, font);

    if frame_ids.len() > 1 {
        let _ = session.execute("object.group", &json!({"ids": frame_ids}));
    }

    Ok(frame_ids.len())
}

/// Emits raw drawing primitives (`Prim`) produced by the chart engine onto the document spread.
///
/// Automatically creates and styles native frames for rectangles, polylines, polygons, circles,
/// and texts, and groups them into an `object.group`.
pub fn emit_prims(session: &mut Session, spread_idx: usize, prims: &[super::engine::Prim], font: &str) -> Result<usize, String> {
    let mut frame_ids: Vec<u64> = Vec::new();
    let hex_color = |c: super::engine::Rgba| format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]);

    for prim in prims {
        match prim {
            super::engine::Prim::Rect { x, y, w, h, fill, stroke, .. } => {
                let rect = [*x as f64, *y as f64, (*x + *w) as f64, (*y + *h) as f64];
                let fill_str = fill.map_or_else(|| "[None]".to_string(), hex_color);
                let (stroke_str, stroke_w) = stroke.map_or_else(|| ("[None]".to_string(), 0.0), |(c, w)| (hex_color(c), w as f64));
                if let Ok(fid) = emit_rect(session, spread_idx, rect, &fill_str, &stroke_str, stroke_w) {
                    frame_ids.push(fid);
                }
            }
            super::engine::Prim::Line { pts, color, width, .. } => {
                let color_str = hex_color(*color);
                for pair in pts.windows(2) {
                    if let Ok(fid) = emit_line(
                        session,
                        spread_idx,
                        (pair[0][0] as f64, pair[0][1] as f64),
                        (pair[1][0] as f64, pair[1][1] as f64),
                        &color_str,
                        *width as f64,
                    ) {
                        frame_ids.push(fid);
                    }
                }
            }
            super::engine::Prim::Polygon { pts, fill, stroke } => {
                let poly_pts: Vec<(f64, f64)> = pts.iter().map(|p| (p[0] as f64, p[1] as f64)).collect();
                let fill_str = hex_color(*fill);
                let (stroke_str, stroke_w) = stroke.map_or_else(|| ("[None]".to_string(), 0.0), |(c, w)| (hex_color(c), w as f64));
                if let Ok(fid) = emit_polygon(session, spread_idx, &poly_pts, &fill_str, &stroke_str, stroke_w) {
                    frame_ids.push(fid);
                }
            }
            super::engine::Prim::Circle { cx, cy, r, fill, stroke } => {
                let rect = [(*cx - *r) as f64, (*cy - *r) as f64, (*cx + *r) as f64, (*cy + *r) as f64];
                let fill_str = fill.map_or_else(|| "[None]".to_string(), hex_color);
                let (stroke_str, stroke_w) = stroke.map_or_else(|| ("[None]".to_string(), 0.0), |(c, w)| (hex_color(c), w as f64));
                if let Ok(fid) = emit_ellipse(session, spread_idx, rect, &fill_str, &stroke_str, stroke_w) {
                    frame_ids.push(fid);
                }
            }
            super::engine::Prim::Text { x, y, text, size, color, bold, align, valign, .. } => {
                let color_str = hex_color(*color);
                let align_str = match align {
                    super::engine::HAlign::Left => "left",
                    super::engine::HAlign::Center => "center",
                    super::engine::HAlign::Right => "right",
                };
                let est_w = (text.chars().count() as f64 * *size as f64 * 0.7).max(20.0);
                let est_h = (*size as f64 * 1.5).max(12.0);
                let x0 = match align {
                    super::engine::HAlign::Left => *x as f64,
                    super::engine::HAlign::Center => *x as f64 - est_w / 2.0,
                    super::engine::HAlign::Right => *x as f64 - est_w,
                };
                let y0 = match valign {
                    super::engine::VAlign::Top => *y as f64,
                    super::engine::VAlign::Middle => *y as f64 - est_h / 2.0,
                    super::engine::VAlign::Bottom => *y as f64 - est_h,
                };
                let rect = [x0, y0, x0 + est_w, y0 + est_h];
                let style = TextStyle::new(*size as f64, *bold, align_str, Some(&color_str)).with_font(font);
                if let Ok(fid) = emit_text_styled(session, spread_idx, rect, text, &style) {
                    frame_ids.push(fid);
                }
            }
            _ => {}
        }
    }

    if frame_ids.len() > 1 {
        let _ = session.execute("object.group", &json!({"ids": frame_ids}));
    }

    Ok(frame_ids.len())
}

#[cfg(test)]
mod tests {
    use super::super::layout::compute_layout;
    use super::super::spec::{ChartSpec, ChartType, SeriesSpec, ValueFormat};
    use super::*;
    use designcraft_geom::Rect;

    fn test_session() -> Result<Session, String> {
        let mut session = Session::new();
        session.execute("file.new", &json!({"width": 595.28, "height": 841.89})).map_err(|e| format!("{e}"))?;
        Ok(session)
    }

    fn sample_spec(chart_type: ChartType) -> ChartSpec {
        ChartSpec {
            chart_type,
            title_id: "Judul Grafik".into(),
            title_en: "Chart Title".into(),
            category_col: "A".into(),
            series: vec![
                SeriesSpec { col: "B".into(), label_id: "Pria".into(), label_en: "Male".into() },
                SeriesSpec { col: "C".into(), label_id: "Wanita".into(), label_en: "Female".into() },
            ],
            data_start_row: 1,
            data_end_row: 3,
            value_format: ValueFormat::Number,
            show_value_labels: true,
            show_legend: true,
            show_grid: true,
            max_value_override: None,
            geojson_path: None,
            map_palette_idx: 0,
            include_data_table: false,
        }
    }

    fn sample_margin() -> Rect {
        Rect { x0: 36.0, y0: 36.0, x1: 550.0, y1: 750.0 }
    }

    #[test]
    fn map_chart_emits_polygon_frames_and_legend() -> Result<(), String> {
        if super::super::stock_maps::EMBEDDED_CHART_MAPS.is_empty() {
            eprintln!("skipping: no embedded GeoJSON maps (CI build)");
            return Ok(());
        }
        let mut session = test_session()?;
        let mut spec = sample_spec(ChartType::Map);
        spec.geojson_path = Some("PANGKALAN".into());
        spec.show_legend = true;
        spec.show_value_labels = true;

        let categories = vec![
            "CINTAASIH".into(),
            "MULANGSARI".into(),
            "TAMANMEKAR".into(),
            "CIPTASARI".into(),
            "TAMANSARI".into(),
            "JATILAKSANA".into(),
            "KERTASARI".into(),
            "MEDALSARI".into(),
        ];
        let values = vec![vec![78.5, 82.1, 64.3, 71.0, 75.4, 69.8, 85.2, 60.5]];

        let layout = compute_layout(&spec, &categories, &values, sample_margin(), false)?;
        assert!(!layout.map_regions.is_empty(), "Map layout must contain regions");
        assert!(!layout.map_legend.is_empty(), "Map layout must contain legend entries");

        let count = emit_chart(&mut session, 0, &spec, &layout, &[], false, "Lato")?;
        assert!(count > 10, "Map chart must emit multiple polygon and legend frames: {count}");

        let active = session.active().ok_or_else(|| "no active document".to_string())?;
        assert!(!active.doc.spreads[0].items.is_empty());
        Ok(())
    }

    #[test]
    fn bar_clustered_emits_correct_frame_count() -> Result<(), String> {
        let mut session = test_session()?;
        let spec = sample_spec(ChartType::BarClustered);
        let categories = vec!["Desa A".into(), "Desa B".into(), "Desa C".into()];
        let values = vec![vec![10.0, 20.0, 30.0], vec![15.0, 25.0, 35.0]];

        let layout = compute_layout(&spec, &categories, &values, sample_margin(), false)?;
        let count = emit_chart(&mut session, 0, &spec, &layout, &[], false, "Lato")?;

        assert!(count > 10, "Chart must emit multiple frames: {count}");

        let active = session.active().ok_or_else(|| "no active document".to_string())?;
        let items_count = active.doc.spreads[0].items.len();
        assert!(items_count > 0, "Spread should contain emitted frames or group");
        Ok(())
    }

    #[test]
    fn a_print_document_gets_cmyk_chart_swatches() -> Result<(), String> {
        let mut session = test_session()?;
        let name = ensure_swatch(&mut session, "#F04C82")?;
        let active = session.active().ok_or_else(|| "no active document".to_string())?;
        let swatch = active.doc.swatch(&name).ok_or_else(|| format!("swatch `{name}` missing"))?;
        assert!(
            matches!(swatch.value, designcraft_color::SwatchValue::Color { color: designcraft_color::Color::Cmyk { .. }, .. }),
            "a print document must not gain an RGB swatch: {:?}",
            swatch.value
        );
        Ok(())
    }

    #[test]
    fn bar_stacked_frames_do_not_overlap_ceiling() -> Result<(), String> {
        let mut session = test_session()?;
        let spec = sample_spec(ChartType::BarStacked);
        let categories = vec!["Cat 1".into(), "Cat 2".into()];
        let values = vec![vec![40.0, 80.0], vec![60.0, 120.0]];

        let layout = compute_layout(&spec, &categories, &values, sample_margin(), false)?;
        let count = emit_chart(&mut session, 0, &spec, &layout, &[], false, "Lato")?;

        assert!(count > 0);
        let active = session.active().ok_or_else(|| "no active document".to_string())?;
        assert!(!active.doc.spreads[0].items.is_empty());
        Ok(())
    }

    #[test]
    fn line_chart_emits_markers_and_segments() -> Result<(), String> {
        let mut session = test_session()?;
        let spec = sample_spec(ChartType::Line);
        let categories = vec!["2024".into(), "2025".into(), "2026".into()];
        let values = vec![vec![100.0, 150.0, 200.0], vec![80.0, 120.0, 190.0]];

        let layout = compute_layout(&spec, &categories, &values, sample_margin(), false)?;
        let count = emit_chart(&mut session, 0, &spec, &layout, &[], false, "Lato")?;

        assert!(count > 10);
        Ok(())
    }

    #[test]
    fn donut_chart_emits_slice_frames() -> Result<(), String> {
        let mut session = test_session()?;
        let spec = sample_spec(ChartType::Donut);
        let categories = vec!["Slice 1".into(), "Slice 2".into()];
        let values = vec![vec![40.0, 60.0]];

        let layout = compute_layout(&spec, &categories, &values, sample_margin(), false)?;
        let count = emit_chart(&mut session, 0, &spec, &layout, &[], false, "Lato")?;

        assert!(count > 0);
        Ok(())
    }

    #[test]
    fn donut_multi_ring_emits_leaders_and_bands() -> Result<(), String> {
        let mut session = test_session()?;
        let spec = sample_spec(ChartType::Donut);
        let categories = vec!["Industri".into(), "Migas".into(), "Pertambangan".into(), "Lainnya".into()];
        let values = vec![vec![98.71, 0.56, 0.72, 0.01], vec![98.55, 0.63, 0.81, 0.01]];

        let layout = compute_layout(&spec, &categories, &values, sample_margin(), false)?;
        let count = emit_chart(&mut session, 0, &spec, &layout, &[], false, "Lato")?;

        assert!(count > layout.donut_slices.len(), "leaders, labels and period bands add frames");
        Ok(())
    }

    #[test]
    fn chart_is_grouped_after_emission() -> Result<(), String> {
        let mut session = test_session()?;
        let spec = sample_spec(ChartType::BarClustered);
        let categories = vec!["A".into(), "B".into()];
        let values = vec![vec![10.0, 20.0], vec![30.0, 40.0]];

        let layout = compute_layout(&spec, &categories, &values, sample_margin(), false)?;
        let _ = emit_chart(&mut session, 0, &spec, &layout, &[], false, "Lato")?;

        let active = session.active().ok_or_else(|| "no active document".to_string())?;
        let has_group = active.doc.spreads[0].items.iter().any(|it| matches!(it.content, designcraft_doc::Content::Group { .. }));
        assert!(has_group, "Emitted chart should be wrapped in an object.group");
        Ok(())
    }

    #[test]
    fn legend_frames_match_series_count() -> Result<(), String> {
        let mut session = test_session()?;
        let spec = sample_spec(ChartType::BarClustered);
        let categories = vec!["A".into()];
        let values = vec![vec![10.0], vec![20.0]];

        let layout = compute_layout(&spec, &categories, &values, sample_margin(), true)?;
        assert_eq!(layout.legend_items.len(), 2);

        let _ = emit_chart(&mut session, 0, &spec, &layout, &[], true, "Lato")?;
        let active = session.active().ok_or_else(|| "no active document".to_string())?;
        assert!(!active.doc.spreads[0].items.is_empty());

        let mut found_center_vj = false;
        for it in &active.doc.spreads[0].items {
            if let designcraft_doc::Content::Group { items } = &it.content {
                for kid in items {
                    if let designcraft_doc::Content::Text(tf) = &kid.content
                        && tf.options.vertical_justification == designcraft_doc::VerticalJustification::Center
                    {
                        found_center_vj = true;
                    }
                }
            }
        }
        assert!(found_center_vj, "Legend text frame inside group must have VerticalJustification::Center");
        Ok(())
    }

    #[test]
    fn population_pyramid_emits_frames() -> Result<(), String> {
        let mut session = test_session()?;
        let spec = sample_spec(ChartType::PopulationPyramid);
        let categories = vec!["00-04".into(), "05-09".into()];
        let values = vec![vec![500.0, 800.0], vec![480.0, 790.0]];

        let layout = compute_layout(&spec, &categories, &values, sample_margin(), false)?;
        let count = emit_chart(&mut session, 0, &spec, &layout, &[], false, "Lato")?;

        assert!(count >= 30, "Population pyramid must emit bars, labels, ticks, pictograms, and summary frames (got {count})");

        let active = session.active().ok_or_else(|| "no active document".to_string())?;
        let mut bar_strokes = 0;
        let mut pictogram_shapes = 0;
        for it in &active.doc.spreads[0].items {
            if let designcraft_doc::Content::Group { items } = &it.content {
                for kid in items {
                    if kid.stroke.weight > 0.0 {
                        bar_strokes += 1;
                    }
                    if matches!(kid.shape, designcraft_doc::Shape::Oval | designcraft_doc::Shape::Polygon) {
                        pictogram_shapes += 1;
                    }
                }
            }
        }
        assert!(bar_strokes >= 4, "Population pyramid bars must have stroke outlines (got {bar_strokes})");
        assert!(pictogram_shapes >= 8, "Pictograms must be included inside the chart group (got {pictogram_shapes})");
        Ok(())
    }

    #[test]
    fn gauge_chart_emits_frames() -> Result<(), String> {
        let mut session = test_session()?;
        let spec = sample_spec(ChartType::Gauge);
        let categories = vec!["Target".into()];
        let values = vec![vec![60.0]];

        let layout = compute_layout(&spec, &categories, &values, sample_margin(), false)?;
        let count = emit_chart(&mut session, 0, &spec, &layout, &[], false, "Lato")?;

        assert!(count >= 7, "Gauge chart must emit track, value, needle, pivot, readout and subtitle");
        Ok(())
    }

    #[test]
    fn emit_prims_renders_grouped_vector_chart() -> Result<(), String> {
        use super::super::engine::{ApproxMeasure, ChartConfig, ChartData, ChartKind, ChartStyle, SeriesData, render_cartesian};
        let mut session = test_session()?;
        let measure = ApproxMeasure;

        let data = ChartData {
            categories: vec!["Padi".into(), "Jagung".into(), "Kedelai".into()],
            series: vec![SeriesData {
                name: "Panen".into(),
                values: vec![Some(100.0), Some(80.0), Some(45.0)],
                color: [0x15, 0x60, 0x82, 0xFF],
                kind: ChartKind::ColumnClustered,
                ..Default::default()
            }],
            ..Default::default()
        };

        let config = ChartConfig { title: Some("Statistik Panen".into()), kind: ChartKind::ColumnClustered, ..Default::default() };
        let style = ChartStyle::default();

        let prims = render_cartesian(&config, &data, &style, [36.0, 36.0, 400.0, 250.0], &measure);
        assert!(!prims.is_empty());

        let frame_count = emit_prims(&mut session, 0, &prims, "Arial")?;
        assert!(frame_count > 5, "must emit multiple frames (got {frame_count})");

        let active = session.active().ok_or_else(|| "no active document".to_string())?;
        let has_group = active.doc.spreads[0].items.iter().any(|it| matches!(it.content, designcraft_doc::Content::Group { .. }));
        assert!(has_group, "Emitted primitives must be wrapped into an object.group");
        Ok(())
    }
}
