//! Single canonical source for publication profiles, margins, and geometry.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use serde::{Deserialize, Serialize};

/// Predefined canonical publication profile identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProfileId {
    BpsBrs,
    BpsDda,
    GenericBook,
    GenericReport,
}

impl ProfileId {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().replace('-', "_").as_str() {
            "bps_brs" | "brs" => Some(Self::BpsBrs),
            "bps_dda" | "dda" => Some(Self::BpsDda),
            "generic_book" | "book" => Some(Self::GenericBook),
            "generic_report" | "report" => Some(Self::GenericReport),
            _ => None,
        }
    }

    pub fn id_str(&self) -> &'static str {
        match self {
            Self::BpsBrs => "bps_brs",
            Self::BpsDda => "bps_dda",
            Self::GenericBook => "generic_book",
            Self::GenericReport => "generic_report",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::BpsBrs => "BPS Berita Resmi Statistik (BRS)",
            Self::BpsDda => "BPS Daerah Dalam Angka (DDA)",
            Self::GenericBook => "Buku Standar / General Book",
            Self::GenericReport => "Laporan Publikasi / General Report",
        }
    }
}

/// Page geometry and margin specifications.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayoutGeometry {
    pub paper_size: String,
    pub width_mm: f32,
    pub height_mm: f32,
    pub margin_top_mm: f32,
    pub margin_bottom_mm: f32,
    pub margin_left_mm: f32,
    pub margin_right_mm: f32,
    pub facing_pages: bool,
}

impl LayoutGeometry {
    pub fn width_pt(&self) -> f32 {
        self.width_mm * 72.0 / 25.4
    }

    pub fn height_pt(&self) -> f32 {
        self.height_mm * 72.0 / 25.4
    }
}

/// Canonical publication profile definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PublicationProfile {
    pub id: ProfileId,
    pub geometry: LayoutGeometry,
    pub bilingual: bool,
    pub running_header_template: String,
    pub running_footer_template: String,
    pub table_alternating_rows: bool,
    pub toc_show_leaders: bool,
}

/// Profile service providing canonical defaults.
pub struct ProfileService;

impl ProfileService {
    pub fn resolve(id_str: &str) -> Option<PublicationProfile> {
        let pid = ProfileId::parse(id_str)?;
        Some(Self::for_id(pid))
    }

    pub fn for_id(id: ProfileId) -> PublicationProfile {
        match id {
            ProfileId::BpsBrs => PublicationProfile {
                id: ProfileId::BpsBrs,
                geometry: LayoutGeometry {
                    paper_size: "A4".to_string(),
                    width_mm: 210.0,
                    height_mm: 297.0,
                    margin_top_mm: 18.0,
                    margin_bottom_mm: 18.0,
                    margin_left_mm: 20.0,
                    margin_right_mm: 20.0,
                    facing_pages: true,
                },
                bilingual: false,
                running_header_template: "BERITA RESMI STATISTIK".to_string(),
                running_footer_template: "Halaman {page}".to_string(),
                table_alternating_rows: false,
                toc_show_leaders: true,
            },
            ProfileId::BpsDda => PublicationProfile {
                id: ProfileId::BpsDda,
                geometry: LayoutGeometry {
                    // BPS DDA prints A4 with 20.2/20/19/15 mm margins (top/bottom/inside/outside),
                    // matching `assets/pubgen/profiles/bps_dda.json` and the app profile manager.
                    paper_size: "A4".to_string(),
                    width_mm: 210.0,
                    height_mm: 297.0,
                    margin_top_mm: 20.2,
                    margin_bottom_mm: 20.0,
                    margin_left_mm: 19.0,
                    margin_right_mm: 15.0,
                    facing_pages: true,
                },
                bilingual: true,
                running_header_template: "PROVINSI JAWA BARAT DALAM ANGKA".to_string(),
                running_footer_template: "{page} | BPS PROVINSI JAWA BARAT".to_string(),
                table_alternating_rows: true,
                toc_show_leaders: true,
            },
            ProfileId::GenericBook => PublicationProfile {
                id: ProfileId::GenericBook,
                geometry: LayoutGeometry {
                    paper_size: "A5".to_string(),
                    width_mm: 148.0,
                    height_mm: 210.0,
                    margin_top_mm: 15.0,
                    margin_bottom_mm: 15.0,
                    margin_left_mm: 20.0,
                    margin_right_mm: 15.0,
                    facing_pages: true,
                },
                bilingual: false,
                running_header_template: "{chapter_title}".to_string(),
                running_footer_template: "{page}".to_string(),
                table_alternating_rows: false,
                toc_show_leaders: true,
            },
            ProfileId::GenericReport => PublicationProfile {
                id: ProfileId::GenericReport,
                geometry: LayoutGeometry {
                    paper_size: "A4".to_string(),
                    width_mm: 210.0,
                    height_mm: 297.0,
                    margin_top_mm: 20.0,
                    margin_bottom_mm: 20.0,
                    margin_left_mm: 20.0,
                    margin_right_mm: 20.0,
                    facing_pages: false,
                },
                bilingual: false,
                running_header_template: "{title}".to_string(),
                running_footer_template: "{page}".to_string(),
                table_alternating_rows: true,
                toc_show_leaders: false,
            },
        }
    }

    /// Converts an add-on's `blueprint.json` cards into workspace [`PublicationCard`] items.
    pub fn cards_from_blueprint(blueprint: &crate::addons::AddonBlueprint) -> Vec<crate::workspace::PublicationCard> {
        use crate::workspace::{CardKind, CardScope, PublicationCard};
        use std::collections::BTreeMap;

        blueprint
            .cards
            .iter()
            .filter_map(|spec| {
                let kind = match spec.kind.trim().to_ascii_lowercase().replace('-', "_").as_str() {
                    "cover" => CardKind::Cover,
                    "toc" => CardKind::Toc,
                    "divider" => CardKind::Divider,
                    "narrative" => CardKind::Narrative,
                    "table" => CardKind::Table,
                    "chart" => CardKind::Chart,
                    "map" | "map_chart" | "mapchart" => CardKind::MapChart,
                    "image" => CardKind::Image,
                    _ => return None,
                };
                let mut settings = BTreeMap::new();
                for (k, v) in &spec.settings {
                    settings.insert(k.clone(), serde_json::Value::String(v.clone()));
                }
                let scope = if spec.new_page.unwrap_or(true) { CardScope::NewPage } else { CardScope::NewObject };
                Some(PublicationCard {
                    id: spec.id.clone(),
                    kind,
                    scope,
                    source: None,
                    card_source: None,
                    title: spec.title.clone(),
                    settings,
                })
            })
            .collect()
    }

    /// Generates an initial set of publication cards for `profile_id`, checking installed add-on
    /// `blueprint.json` definitions first before falling back to built-in starter stacks.
    pub fn seed_cards_with_addons(profile_id: &str, addons_dir: Option<&std::path::Path>) -> Vec<crate::workspace::PublicationCard> {
        if let Some(addon) = crate::addons::find_installed_addon(addons_dir, profile_id)
            && let Some(ref bp) = addon.blueprint
        {
            let cards = Self::cards_from_blueprint(bp);
            if !cards.is_empty() {
                return cards;
            }
        }
        Self::seed_cards(profile_id)
    }

    /// Generates an initial set of publication cards for a blank project using the given profile id,
    /// allowing users to author publications without an external `.xlsx` catalog.
    pub fn seed_cards(profile_id: &str) -> Vec<crate::workspace::PublicationCard> {
        use crate::workspace::{CardKind, CardScope, PublicationCard};
        use std::collections::BTreeMap;

        let make = |id: &str, kind: CardKind, title: &str, extra: &[(&str, &str)]| -> PublicationCard {
            let mut settings = BTreeMap::new();
            for (k, v) in extra {
                settings.insert((*k).to_string(), serde_json::Value::String((*v).to_string()));
            }
            PublicationCard {
                id: id.to_string(),
                kind,
                scope: CardScope::NewPage,
                source: None,
                card_source: None,
                title: title.to_string(),
                settings,
            }
        };

        match profile_id.to_ascii_lowercase().replace('-', "_").as_str() {
            "bps_brs" | "brs" => vec![
                make("COV", CardKind::Cover, "Sampul Berita Resmi Statistik (BRS)", &[("role", "front_cover")]),
                make("R01", CardKind::Narrative, "Ringkasan Eksekutif & Ulasan", &[("section", "BRS")]),
                make("T01", CardKind::Table, "Tabel Ringkasan Indikator", &[]),
                make("G01", CardKind::Chart, "Grafik Perkembangan Utama", &[]),
            ],
            "bps_dda" | "dda" => vec![
                make("COV", CardKind::Cover, "Sampul Publikasi Daerah Dalam Angka", &[("role", "front_cover")]),
                make("A02", CardKind::Narrative, "Kata Pengantar", &[("template", "kata_pengantar")]),
                make("A03", CardKind::Narrative, "Tim Penyusun", &[("template", "tim_penyusun")]),
                make("TOC", CardKind::Toc, "Daftar Isi", &[]),
                make("DIV_01", CardKind::Divider, "Bab 1: Geografi dan Iklim", &[("chapter", "01")]),
                make("R01", CardKind::Narrative, "Ulasan Bab 1", &[("chapter", "01")]),
                make("T01", CardKind::Table, "Tabel 1.1 Luas Daerah Menurut Kecamatan", &[("chapter", "01")]),
                make("G01", CardKind::Chart, "Grafik 1.1 Persentase Luas Wilayah", &[("chapter", "01")]),
                make("BCV", CardKind::Cover, "Sampul Belakang", &[("role", "back_cover")]),
            ],
            "bps_general_report" => vec![
                make("COV", CardKind::Cover, "Sampul Laporan Publikasi BPS", &[("role", "front_cover")]),
                make("A02", CardKind::Narrative, "Kata Pengantar", &[("template", "kata_pengantar")]),
                make("TOC", CardKind::Toc, "Daftar Isi", &[]),
                make("DIV_01", CardKind::Divider, "Bab 1: Pendahuluan", &[("chapter", "01")]),
                make("R01", CardKind::Narrative, "Bab 1: Pendahuluan", &[("chapter", "01")]),
                make("T01", CardKind::Table, "Tabel 1.1 Indikator Utama", &[("chapter", "01")]),
                make("BCV", CardKind::Cover, "Sampul Belakang", &[("role", "back_cover")]),
            ],
            _ => vec![
                make("COV", CardKind::Cover, "Sampul Publikasi", &[("role", "front_cover")]),
                make("TOC", CardKind::Toc, "Daftar Isi", &[]),
                make("R01", CardKind::Narrative, "Bab 1: Pendahuluan", &[("chapter", "01")]),
                make("T01", CardKind::Table, "Tabel 1.1 Data Utama", &[("chapter", "01")]),
                make("G01", CardKind::Chart, "Grafik 1.1 Ringkasan", &[("chapter", "01")]),
                make("BCV", CardKind::Cover, "Sampul Belakang", &[("role", "back_cover")]),
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The DDA profile prints A4 with the BPS 20.2/20/19/15 mm margins — the same geometry
    /// as `assets/pubgen/profiles/bps_dda.json`; it shipped B5 before the fix.
    #[test]
    fn dda_profile_is_a4_with_bps_margins() {
        let p = ProfileService::for_id(ProfileId::BpsDda);
        assert_eq!(p.geometry.paper_size, "A4");
        assert_eq!((p.geometry.width_mm, p.geometry.height_mm), (210.0, 297.0));
        assert_eq!(p.geometry.margin_top_mm, 20.2);
        assert_eq!(p.geometry.margin_bottom_mm, 20.0);
        assert_eq!(p.geometry.margin_left_mm, 19.0);
        assert_eq!(p.geometry.margin_right_mm, 15.0);
        assert!(p.geometry.facing_pages);
    }

    #[test]
    fn seed_cards_produces_valid_unique_cards_per_profile() {
        use crate::workspace::{Language, PageLayout, PublicationMetadata};
        use std::collections::BTreeMap;

        for profile_id in ["bps_brs", "bps_dda", "bps_general_report", "generic_report"] {
            let cards = ProfileService::seed_cards(profile_id);
            assert!(!cards.is_empty(), "{profile_id} must seed starter cards");
            let meta = PublicationMetadata {
                profile_id: profile_id.to_string(),
                layout: PageLayout::Double,
                language: Language::Id,
                title: "Seeded".to_string(),
                title_en: None,
                cards,
                extra: BTreeMap::new(),
            };
            assert!(meta.validate().is_ok(), "{profile_id} seeded cards must validate");
        }
    }
}
