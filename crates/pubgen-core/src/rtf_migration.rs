//! One-time `.rtf` -> native `.pubgen` v3 (`FragmentDoc` / `NarrativeDoc`) migration and RTF bridge.
//!
//! Custom front-matter (`A02`, `A03`, `A04`, `B01`, `G00`–`G02`) converts to [`FragmentDoc`]
//! (`designcraft_doc::Story`) so mixed alignments, page breaks, and rich styling stay lossless.
//! Uniform review chapters (`RXX`) convert to [`NarrativeDoc`] for structured bilingual editing.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use crate::container::OpenedProject;
use crate::native_docs::{FragmentDoc, NarrativeBlock, NarrativeDoc, TextAlign, TextSpan};
use crate::workspace::{CardKind, CardSource};
use designcraft_doc::{Align, Story};

/// Imports an `.rtf` payload into a lossless native [`FragmentDoc`].
pub fn import_rtf_to_fragment(name: &str, bytes: &[u8]) -> Result<FragmentDoc, String> {
    let imported = designcraft_textimport::import(name, bytes).map_err(|e| e.to_string())?;
    Ok(FragmentDoc { story: imported.story, assets: Vec::new() })
}

/// Imports an `.rtf` payload into a structured [`NarrativeDoc`] (Indonesian blocks).
pub fn import_rtf_to_narrative(name: &str, bytes: &[u8]) -> Result<NarrativeDoc, String> {
    let imported = designcraft_textimport::import(name, bytes).map_err(|e| e.to_string())?;
    let blocks_id = story_to_narrative_blocks(&imported.story, true);
    let title_id = first_heading_text(&blocks_id).unwrap_or_default();
    Ok(NarrativeDoc { title_id, title_en: None, blocks_id, blocks_en: Vec::new() })
}

fn first_heading_text(blocks: &[NarrativeBlock]) -> Option<String> {
    for block in blocks {
        if let NarrativeBlock::Heading { spans, .. } | NarrativeBlock::Paragraph { spans, .. } = block {
            let text: String = spans.iter().map(|s| s.text.as_str()).collect();
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn map_doc_align(align: Align) -> TextAlign {
    match align {
        Align::Center => TextAlign::Center,
        Align::Right => TextAlign::Right,
        Align::LeftJustified | Align::CenterJustified | Align::RightJustified | Align::FullyJustified => TextAlign::Justify,
        Align::Left | Align::TowardsSpine | Align::AwayFromSpine => TextAlign::Left,
    }
}

fn story_to_narrative_blocks(story: &Story, detect_headings: bool) -> Vec<NarrativeBlock> {
    let mut blocks = Vec::new();
    let para_texts: Vec<&str> = story.text.split('\n').collect();
    let mut byte_cursor = 0usize;

    for (idx, raw_para) in para_texts.iter().enumerate() {
        let para_len = raw_para.len();
        let para_end = byte_cursor + para_len;
        let align = story.paras.get(idx).and_then(|p| p.para.align).map(map_doc_align).unwrap_or(TextAlign::Left);

        if raw_para.contains('\u{000C}') {
            blocks.push(NarrativeBlock::PageBreak);
        }

        let clean = raw_para.replace('\u{000C}', "");
        let trimmed = clean.trim();
        if !trimmed.is_empty() {
            let spans = extract_spans(story, byte_cursor, para_end);
            let spans = if spans.is_empty() { vec![TextSpan::plain(trimmed)] } else { spans };
            let para_style = story.paras.get(idx).map(|p| p.style.as_str()).unwrap_or("");
            let heading_level = if para_style.eq_ignore_ascii_case("Heading 1") {
                Some(1)
            } else if para_style.eq_ignore_ascii_case("Heading 2") {
                Some(2)
            } else if para_style.eq_ignore_ascii_case("Heading 3") {
                Some(3)
            } else {
                None
            };
            if let Some(level) = heading_level {
                blocks.push(NarrativeBlock::Heading { level, spans });
            } else if let Some(item) = trimmed.strip_prefix("• ").or_else(|| trimmed.strip_prefix("- ")) {
                let bullet_spans = vec![TextSpan::plain(item.trim())];
                if let Some(NarrativeBlock::BulletList { items }) = blocks.last_mut() {
                    items.push(bullet_spans);
                } else {
                    blocks.push(NarrativeBlock::BulletList { items: vec![bullet_spans] });
                }
            } else if detect_headings && idx == 0 && spans.iter().all(|s| s.bold) {
                blocks.push(NarrativeBlock::Heading { level: 1, spans });
            } else {
                blocks.push(NarrativeBlock::Paragraph { align, spans });
            }
        }

        byte_cursor = para_end.saturating_add(1);
    }

    blocks
}

fn extract_spans(story: &Story, start: usize, end: usize) -> Vec<TextSpan> {
    let mut out: Vec<TextSpan> = Vec::new();
    let mut cursor = 0usize;
    for run in &story.chars {
        let run_start = cursor;
        let run_end = cursor.saturating_add(run.len);
        cursor = run_end;
        if run_end <= start || run_start >= end {
            continue;
        }
        let s = run_start.max(start);
        let e = run_end.min(end);
        if s >= e {
            continue;
        }
        if let Some(slice) = story.text.get(s..e) {
            let clean = slice.replace('\u{000C}', "");
            if clean.is_empty() {
                continue;
            }
            let style = run.format.over.font_style.as_deref().unwrap_or("");
            let lower = style.to_ascii_lowercase();
            let bold = lower.contains("bold");
            let italic = lower.contains("italic") || lower.contains("oblique");
            if let Some(prev) = out.last_mut()
                && prev.bold == bold
                && prev.italic == italic
            {
                prev.text.push_str(&clean);
            } else {
                out.push(TextSpan { text: clean, bold, italic });
            }
        }
    }
    out
}

/// Serializes a [`NarrativeDoc`] into RTF bytes for layout-engine / template consumption.
pub fn narrative_to_rtf(doc: &NarrativeDoc, use_en: bool) -> Vec<u8> {
    let blocks = if use_en && !doc.blocks_en.is_empty() { &doc.blocks_en } else { &doc.blocks_id };
    let has_headings = blocks.iter().any(|b| matches!(b, NarrativeBlock::Heading { .. }));
    let mut out = String::from("{\\rtf1\\ansi\\deff0\n");
    if has_headings {
        out.push_str("{\\stylesheet{\\s0 Normal;}{\\s1 heading 1;}{\\s2 heading 2;}{\\s3 heading 3;}}\n");
    }
    for block in blocks {
        match block {
            NarrativeBlock::Heading { level, spans } => {
                let s_idx = (*level).clamp(1, 3);
                out.push_str(&format!("\\pard\\s{s_idx}\\sb120\\sa80{{\\b "));
                for s in spans {
                    push_rtf_span(&mut out, s);
                }
                out.push_str("}\\par\n");
            }
            NarrativeBlock::Paragraph { align, spans } => {
                out.push_str("\\pard");
                out.push_str(match align {
                    TextAlign::Left => "\\ql",
                    TextAlign::Center => "\\qc",
                    TextAlign::Right => "\\qr",
                    TextAlign::Justify => "\\qj",
                });
                out.push(' ');
                for s in spans {
                    push_rtf_span(&mut out, s);
                }
                out.push_str("\\par\n");
            }
            NarrativeBlock::BulletList { items } => {
                for item in items {
                    out.push_str("\\pard\\li360 \\bullet  ");
                    for s in item {
                        push_rtf_span(&mut out, s);
                    }
                    out.push_str("\\par\n");
                }
            }
            NarrativeBlock::PageBreak => {
                out.push_str("\\page\n");
            }
        }
    }
    out.push('}');
    out.into_bytes()
}

/// Serializes a [`FragmentDoc`] back into RTF bytes while preserving paragraph styles
/// (`Heading 1`, `Heading 2`, `Title`, …), alignments, and bold/italic runs.
pub fn fragment_to_rtf(fragment: &FragmentDoc) -> Vec<u8> {
    let doc = designcraft_doc::Document::new(&designcraft_doc::build::NewDocument::default());
    designcraft_textimport::export::rtf(&doc, &fragment.story).into_bytes()
}

fn push_rtf_span(out: &mut String, span: &TextSpan) {
    if span.bold {
        out.push_str("{\\b ");
    }
    if span.italic {
        out.push_str("{\\i ");
    }
    for ch in span.text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '\n' => out.push_str("\\line "),
            c if c.is_ascii() => out.push(c),
            c => {
                let code = c as u32;
                if code <= 0x7FFF {
                    out.push_str(&format!("\\u{code}?"));
                } else if code <= 0xFFFF {
                    let signed = code as i16;
                    out.push_str(&format!("\\u{signed}?"));
                } else {
                    out.push('?');
                }
            }
        }
    }
    if span.italic {
        out.push('}');
    }
    if span.bold {
        out.push('}');
    }
}

/// Returns `true` when a card ID/name looks like a uniform review chapter (`R01`, `R02`, ...).
pub fn is_review_chapter_id(id: &str) -> bool {
    let upper = id.trim().to_ascii_uppercase();
    upper.starts_with('R') && upper.len() >= 2 && upper[1..].chars().all(|c| c.is_ascii_digit())
}

/// Converts a legacy [`crate::excel::IngestReport`] (from `.xlsx` + `.rtf`) into a self-contained
/// [`OpenedProject`] v3 with embedded `narratives/` and `fragments/`.
pub fn opened_project_from_ingest_v3(project_name: String, report: crate::excel::IngestReport) -> Result<OpenedProject, String> {
    let mut opened = OpenedProject {
        manifest: crate::workspace::ProjectManifest {
            format_version: crate::workspace::PUBGEN_FORMAT_VERSION,
            name: project_name,
            template: false,
            slots: Vec::new(),
            catalog: None,
        },
        metadata: report.metadata,
        glossary: crate::workspace::Glossary::default(),
        tm: crate::translation::TranslationMemory::default(),
        content: crate::container::ProjectContent { csv: report.csv, text: report.text, assets: report.assets, ..Default::default() },
    };
    convert_project_external_to_v3(&mut opened)?;
    Ok(opened)
}

/// Converts legacy external/embedded RTF payloads in an [`OpenedProject`] into native v3
/// `narratives/` (for `RXX`) and `fragments/` (for `AXX`/`BXX`/`GXX`), updating each card's
/// `card_source`. Returns the number of cards converted.
pub fn convert_project_external_to_v3(opened: &mut OpenedProject) -> Result<usize, String> {
    let mut converted = 0usize;
    for card in &mut opened.metadata.cards {
        if card.kind != CardKind::Narrative || card.card_source.is_some() {
            continue;
        }
        let Some(src) = card.source.as_deref() else {
            continue;
        };
        let bytes_opt =
            opened.content.text.iter().find(|(name, _)| name == src || name.ends_with(&format!("/{src}"))).map(|(_, bytes)| bytes.clone());
        let Some(bytes) = bytes_opt else {
            continue;
        };

        if is_review_chapter_id(&card.id) {
            let doc = import_rtf_to_narrative(src, &bytes)?;
            opened.content.put_narrative(&card.id, &doc).map_err(|e| e.to_string())?;
            card.card_source = Some(CardSource::EmbeddedNarrative(format!("{}.json", card.id)));
        } else {
            let frag = import_rtf_to_fragment(src, &bytes)?;
            opened.content.put_fragment(&card.id, &frag).map_err(|e| e.to_string())?;
            card.card_source = Some(CardSource::EmbeddedFragment(format!("{}.json", card.id)));
        }
        converted = converted.saturating_add(1);
    }
    Ok(converted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::translation::TranslationMemory;
    use crate::workspace::{CardScope, Glossary, Language, PUBGEN_FORMAT_VERSION, PageLayout, ProjectManifest, PublicationCard, PublicationMetadata};
    use std::collections::BTreeMap;

    #[test]
    fn rtf_to_fragment_preserves_axx_formatting() {
        let rtf = br"{\rtf1\ansi\deff0
\pard\qc\b KATA PENGANTAR\par
\pard\qj Publikasi ini menyajikan data statistik.\par
}";
        let frag = import_rtf_to_fragment("A02.rtf", rtf).expect("import A02");
        assert!(frag.story.text.contains("KATA PENGANTAR"));
        assert!(frag.story.text.contains("Publikasi ini"));
        assert_eq!(frag.story.paras[0].para.align, Some(Align::Center));
        assert!(frag.story.paras[1].para.align.is_some_and(Align::is_justified));

        let round_tripped = fragment_to_rtf(&frag);
        let rtf_str = String::from_utf8_lossy(&round_tripped);
        assert!(rtf_str.contains("\\qc"), "centered alignment preserved: {rtf_str}");
        assert!(rtf_str.contains("\\qj"), "justified alignment preserved: {rtf_str}");
    }

    #[test]
    fn rtf_to_narrative_and_back_round_trips() {
        let rtf = br"{\rtf1\ansi\deff0
{\pard\b Bab 1 Geografi\par}
{\pard\qj Wilayah Kabupaten Karawang seluas 1.753 km2.\par}
}";
        let doc = import_rtf_to_narrative("R01.rtf", rtf).expect("import R01");
        assert!(!doc.blocks_id.is_empty());
        let out = narrative_to_rtf(&doc, false);
        let out_str = String::from_utf8_lossy(&out);
        assert!(out_str.contains("Bab 1 Geografi"));
        assert!(out_str.contains("Karawang"));
    }

    #[test]
    fn convert_project_external_to_v3_embeds_narratives_and_fragments() {
        let mut content = crate::container::ProjectContent::default();
        content.text.push(("rtf/A02.rtf".into(), br"{\rtf1{\pard\qc KATA PENGANTAR\par}}".to_vec()));
        content.text.push(("rtf/R01.rtf".into(), br"{\rtf1{\pard\qj Ulasan bab satu.\par}}".to_vec()));

        let mut opened = OpenedProject {
            manifest: ProjectManifest { format_version: PUBGEN_FORMAT_VERSION, name: "Mig".into(), template: false, slots: vec![], catalog: None },
            metadata: PublicationMetadata {
                profile_id: "bps_dda".into(),
                layout: PageLayout::Double,
                language: Language::Id,
                title: "Test".into(),
                title_en: None,
                cards: vec![
                    PublicationCard {
                        id: "A02".into(),
                        kind: CardKind::Narrative,
                        scope: CardScope::NewPage,
                        source: Some("rtf/A02.rtf".into()),
                        card_source: None,
                        title: "Kata Pengantar".into(),
                        settings: BTreeMap::new(),
                    },
                    PublicationCard {
                        id: "R01".into(),
                        kind: CardKind::Narrative,
                        scope: CardScope::NewPage,
                        source: Some("rtf/R01.rtf".into()),
                        card_source: None,
                        title: "Bab 1".into(),
                        settings: BTreeMap::new(),
                    },
                ],
                extra: BTreeMap::new(),
            },
            glossary: Glossary::default(),
            tm: TranslationMemory::default(),
            content,
        };

        let n = convert_project_external_to_v3(&mut opened).expect("convert");
        assert_eq!(n, 2);
        assert_eq!(opened.metadata.cards[0].card_source, Some(CardSource::EmbeddedFragment("A02.json".into())));
        assert_eq!(opened.metadata.cards[1].card_source, Some(CardSource::EmbeddedNarrative("R01.json".into())));
        assert!(opened.content.get_fragment("A02").expect("frag").is_some());
        assert!(opened.content.get_narrative("R01").expect("narr").is_some());
    }
}
