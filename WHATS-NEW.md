# What's New

Release highlights for Publication Generator Studio (PGS), from v0.9.0 onward.

## v0.11.0 — 2026-12-15

- `pubgen-cli build <PROJECT.pubgen> --out dist` compiles a `.pubgen` container **in process**, with no `designcraft` binary and no window: it writes the `.designcraft`, a PDF/X-4 by default, a JSON report and a non-zero exit on a preflight error.
- The print contract moved into the CLI: `--standard x4|x1a|a2b|none`, `--bleed-mm` (converted to points), `--no-marks`, `--compress-images`, `--tagged`, `--digital`. Preflight findings name the rule, page and item, and a golden fixture (`crates/pubgen-compile/tests/it/fixtures/brs-mini/`) pins the output byte for byte.
- `--epub` and `--html` add the reader channels in the same pass: the EPUB splits on `Heading 1` with one entry per chapter card, the HTML is one self-contained page. Neither is written for a publication that could not supply its own content.
- Every build finding carries a stable `code` and, when it is about one card, that card's id (`input.missing`, `card.failed`, `engine.chart`, `cover.plain`, `preflight.…`). A code starting `input.` writes the report and the document but **no PDF**, so an incomplete publication is never handed out looking finished.
- The worksheet catalog can be described explicitly per workbook (`catalog` in the manifest, role → header text). No index defaults, no sentinel 999; a missing role fails with `catalog.missingColumn` naming the sheet and the role.
- `cargo xtask pubgen-lints` budgets swallowed results (`let _ =`, `.unwrap_or_default()`) in the generation path and fails when a tree grows past its budget.
- Chart cards are drawn as native vector frames from the container payload or, for the older packages, from the card's `csv` sheet. A card with neither is reported, never dropped. A hex chart colour becomes a CMYK swatch in a print document, so a chart adds no `preflight: rgbColor` warning and no PDF/X-4 RGB page finding (BRS: 17 warnings before the chart was drawn in CMYK, 3 after); an RGB document keeps the hex swatch.
- A `map_chart` card draws from a GeoJSON the project carries (`assets/<name>.geojson`), which the compiler stages for the emitter. No map data ships in this repository (`assets/pubgen/maps/` is gitignored; the add-ons market installs those packs), so a payload naming a stock map id is reported as `engine.chart` instead of drawn silently.
- Unified the Workspace Orchestrator (`generate_from_workspace`) onto `pubgen-compile` (`Path B`) and retired the legacy Excel/manifest generation pipeline (`pages/generate.rs`, `compile/job.rs`, `divider_art.rs`), with cover art (`template.page.apply`), vector charts, GeoJSON maps, and bilingual captions running through the same headless compiler.
- Added `validate-pdf` CI gating in `.github/workflows/pubgen.yml`, `WidgetInfo` accessibility & keyboard-only workflow support (`scripts/pubgen-keyboard-only.ps1`), full English `i18n::tr` key coverage, and merged `v0.10.8` (`bps_brs` market add-on) plus `upstream/main`. See [README-PUBGEN.md](README-PUBGEN.md#current-limits) and the [roadmap plan](docs/plans/2026-12-13-publication-generator-roadmap.md).
- Windows x64 Portable: `designcraft-0.22.0-pgs.0.11.0-windows-x64-portable.zip`.
- Microsoft Store MSIX: `pgs-0.11.0.0-windows-x64.msix`.

## v0.10.8 — 2026-12-15

- Moved **BPS Berita Resmi Statistik (BRS)** (`bps_brs`) out of built-in publications/add-ons into `pgs-addons-market` (`bps_brs.pgsaddon`, including profile, `hf-brs` header/footer, cover template, thumbnail, and preview).
- Gated BRS cover (`cover_style == 13`) and `hf-brs` preset in the UI on `bps_brs` add-on installation, while keeping engine `hf-brs` rendering for installed add-ons and existing documents.
- Synced `upstream/main` (`storytold/designcraft`) updates into `pgs-0.10.X`.
- Windows x64 Portable: `designcraft-0.22.0-pgs.0.10.8-windows-x64-portable.zip`.
- Microsoft Store MSIX: `pgs-0.10.8.0-windows-x64.msix`.

## v0.10.5 — 2026-12-12

- Introduced the data-driven **`.pgsaddon` Add-ons ecosystem** (profiles, cover/page templates, thumbnails, GeoJSON maps, themes, glossaries, AI cover presets, and non-secret AI proxy presets) with Zip Slip/size/secret validation, reserved built-in ID protection, and a mandatory `note` field.
- Migrated all built-in assets (5 profiles, 20 cover templates, page templates, 25 thumbnails, and glossary) into `assets/addons/` and made BRS/DDA layout rules (`slots`, `header_footer`, `page_numbering`, `paragraph_layout`, table sizing, and `blank_before_markers`) declarative.
- Added a dedicated **Add-ons & Market** page in the Orchestrator (`Installed`, `Built-in`, and live **`Market`** tabs) with a responsive card grid, dynamic category filter, `All / Free / Paid` filter, background HTTPS fetch/download, SHA-256 verification, and offline registry caching backed by `diorz38/pgs-addons-market` (27 West Java GeoJSON map packs available).
- Added dynamic **blank header before Kata Pengantar** for BPS DDA via `blank_before_markers` in `assets/addons/bps_dda/extensions.json`.
- Merged add-on themes (`themes.json`), AI cover presets (`ai_cover_presets.json`), and GeoJSON maps (`maps_dir`, including single-file `*_desa.geojson` cover fallbacks with clean Title Case labels) directly into runtime UI dropdowns.
- Fixed Choropleth/MapChart resolution so add-on GeoJSON paths flow cleanly into `build_map_spec` and `compute_layout`.
- Fixed the per-card **`Apply table footer (last-row shading)`** option on Table cards so each table can independently enable or disable footer row shading.
- Bundled `assets/addons/` and `assets/templates/image_theme/` into the Microsoft Store MSIX package (`pgs-0.10.5.0-windows-x64.msix`).
- Windows x64 Portable: `designcraft-0.22.0-pgs.0.10.5-windows-x64-portable.zip`.
- Microsoft Store MSIX: `pgs-0.10.5.0-windows-x64.msix`.

## v0.9.12 — 2026-12-11

- Updated the DesignCraft base to v0.22.0.
- Added a dedicated `ROADMAP-PGS.md`, keeping PGS roadmap history separate from upstream `ROADMAP.md`.
- fix all cover template layouts.
- Windows x64 Portable: `designcraft-0.22.0-pgs.0.9.12-windows-x64-portable.zip`.

## v0.9.11 — 2026-12-10

- Refreshed four cover templates and added six new styles: Azure Facets, Amber Slash, Hex Frame, Orbital Rings, Angled Mosaic, and Navy Crown.
- Updated cover previews and moved thumbnail assets into the application assets folder.

## v0.9.10 — 2026-12-10

- Redesigned cover templates 002 and 004; improved default cover-image fallback and cover-title synchronization.
- Added dynamic A02 publication placeholders, including catalogue number, ISSN, volume, and final page values.
- Added Microsoft Store MSIX packaging and privacy-policy support.

## v0.9.9 — 2026-12-07

- Restored PGS window controls, Orchestrator menus, workspace-close confirmation, two-level table headers, and self-update behavior after upstream synchronization.
- Improved Simentor endpoint and model configuration, `.env` fallback, and portable `appsettings.json` handling.

## v0.9.8 — 2026-12-04

- Added Simentor-managed AI credentials for translation and cover generation, including device enrollment and encrypted local credential caching.
- Improved Orchestrator generation controls and reduced repeated state cloning during card rendering.

## v0.9.7 — 2026-11-16

- Added a native vector chart engine with smooth spline, 100% stacked bar, and dual-axis combination charts.
- Added bilingual data-table formatting, chart grid values, secondary-axis ticks, and a quick chart-archetype selector.
- Fixed upstream-sync regressions in RTF parsing, review type checks, and signatory handling.
- Removed blank-page padding and added linked-image support for publication prefaces.

## v0.9.6 — 2026-11-14

- Added Cloudflare account setup to the AI configuration dialog.
- Improved AI cover credential lookup from the workbook project's `.env` file.

## v0.9.5 — 2026-11-14

- Added an in-app updater for portable PGS installations.
- Fixed attribution for bundled PGS sample assets.

## v0.9.4 — 2026-11-13

- Fixed regressions in the unified PubGen feature set after upstream synchronization.

## v0.9.3 — 2026-11-13

- Added paginated cards to the Orchestrator.
- Improved cover generation reliability: applying an AI cover no longer replaces the back cover, and cover failures preserve generated body pages.
- Improved cover-template application reporting and handling of locked slots.
- Fixed cover-map selection reaching generation and corrected the DDA A4 profile and footer clearance.

## v0.9.2 — 2026-11-11

- Added the BPS General Report publication profile and expanded workbook-driven translation, table-note translation, and table-of-contents sheet handling.
- Improved chart data normalization, bilingual titles, TOC translation, and sample packaging.
- Packaged publication samples in a flatter, easier-to-find folder layout.

## v0.9.1 — 2026-11-10

- Added AI-assisted bilingual translation, with Groq, custom OpenAI-compatible, and local providers; persistent translation memory; glossary enforcement; and a translation review workflow.
- Added the headless `pgs-cli translate` command and translation support for publication narratives and BRS output.
- Introduced tabbed Orchestrator workspaces, editable publication cards, `.pubgen` workspace packaging, and Windows file association.
- Improved DDA/KCDA generation, bilingual layout, cover handling, and publication samples.
- Added Indonesian PubGen user guidance and documentation for workbook structure, card types, and page-number styles.

## v0.9.0 — 2026-11-07

- Introduced Publication Generator Studio as a unified dual-mode application: Orchestrator for publication workflows and DesignCraft for page layout and PDF/X-4 export.
- Added the `.pubgen` project container and a recompile guard to protect manual layout changes.
- Reworked DDA/BPS generation with bilingual layouts, chapter dividers, table-note formatting, front matter, and map charts with stock or custom GeoJSON.
