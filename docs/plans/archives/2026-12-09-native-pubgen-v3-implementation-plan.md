# Implementation Plan: Native `.pubgen` Authoring Without `.xlsx` and `.rtf`

**Branch:** `feat/native-pubgen-v3` (branched from `pgs-0.9.X`)  
**Parent Architecture Doc:** [`2026-12-07-native-pubgen-without-xlsx-rtf.md`](2026-12-07-native-pubgen-without-xlsx-rtf.md)

## Guiding Principles

1. **Keep backward compatibility intact:** Existing v1/v2 `.pubgen` containers (`pubgen.json` + `ProjectContent { csv, text, assets, template }`) and `.xlsx` + `.rtf` manifest imports must continue to open and compile identically.
2. **Ship vertical slices:** Each phase leaves `pgs` and `pgs-cli` compiling, passing tests, and usable by end users without waiting for later phases.
3. **Never force plain Markdown onto rich front-matter:** Uniform review chapters (`RXX`) become structured `NarrativeDoc` blocks; mixed-layout front-matter (`A02`, `A03`, `A04`, `B01`, `G00`–`G02`) becomes native DesignCraft `Story` + `Asset` fragments (`fragments/<card_id>.json` + `assets/*`) so alignment, page breaks, and embedded images/signatures stay 100% lossless.

---

## Phase 0 — Core Container & Schema Foundation (`pubgen-core`)

**Goal:** Extend `pubgen-core` so `.pubgen` containers can store native `NarrativeDoc`, `TableData`, `ChartData`, and `FragmentRef` payloads alongside legacy `csv/` and `text/` entries.

### Tasks
1. **Define native data models in `crates/pubgen-core/src/`:**
   - `NarrativeDoc` (`narratives/<card_id>.json`): structured blocks (`Heading { level, text }`, `Paragraph { spans }`, `BulletList { items }`, `PageBreak`) with `Span { text, bold, italic }` and ID/EN bilingual fields.
   - `TableData` (`tables/<card_id>.json`): `header_tree: Vec<ColumnNode>` (up to 3 levels deep, `label_id`, `label_en`, `children`), `rows: Vec<Vec<String>>`, `footer_row_count: usize`, `notes: Vec<TableNoteItem>`, `theme_override: Option<String>`.
   - `ChartData` (`charts/<card_id>.json`): archetype, title ID/EN, categories, series, optional GeoJSON/map config.
   - `FragmentDoc` (`fragments/<card_id>.json`): serialized `designcraft_doc::Story` (or page item slice) + list of referenced `assets/<id>` keys.
2. **Extend `ProjectContent` & `ProjectManifest` (`crates/pubgen-core/src/container.rs`, `workspace.rs`):**
   - Add `narratives`, `tables`, `charts`, and `fragments` maps/vectors to `ProjectContent` (defaulting to empty when opening older `.pubgen` archives).
   - Add `CardSource` enum on card specs (`ExternalPath` | `EmbeddedCsv` | `EmbeddedText` | `EmbeddedNarrative` | `EmbeddedFragment` | `EmbeddedTable` | `EmbeddedChart`) with `#[serde(default)]` fallback so v1/v2 `pubgen.json` files deserialize cleanly.
   - Update `save_pubgen` / `open_pubgen` (with `MAX_ENTRIES` / `MAX_ENTRY_BYTES` and zip-slip path validation preserved) to round-trip the new directories.

### Acceptance Criteria
- [x] `cargo test -p pubgen-core` passes (`66 passed` at Phase 0), including:
  - `container_v3_round_trip`: saving and reopening a `.pubgen` archive containing `NarrativeDoc`, `TableData` (2- and 3-level `ColumnNode` headers), `ChartData`, and `FragmentDoc` + `assets/*` produces structurally identical data with zero external disk reads.
  - `v1_v2_backward_compat_deserializes_cards_without_card_source`: existing `.pubgen` fixtures without `narratives/`, `tables/`, `charts/`, or `fragments/` open and validate without error.
- [x] `cargo clippy -p pubgen-core --all-targets -- -D warnings` passes with 0 warnings.

---

## Phase 1 — Profile-Seeded `New Blank Publication` & Card CRUD (Eliminate `.xlsx` Catalog)

**Goal:** Users can start a publication directly in `pgs` from a profile (`BPS BRS`, `BPS DDA`, `Corporate Annual`, `Academic Monograph`, `Blank`) and manage the card list without preparing an external `.xlsx` workbook.

### Tasks
1. **Profile seeding (`crates/pubgen-core/src/profile.rs`, `workspace.rs`):**
   - Add `ProfileService::seed_cards(profile_id) -> Vec<CardSpec>` returning sensible starter cards per profile (e.g., Front Cover, `A02` Kata Pengantar, `A03` Tim Penyusun, TOC, Chapter 1 Divider, Review, Table, Chart, Back Cover).
2. **New Blank Publication UI (`apps/pubgen-studio`, `crates/ui-egui/src/panels/pubgen/workspace.rs`, `menus/pubgen_bar.rs`):**
   - Wire `pubgen.newProject` / **File ▸ New Blank Publication…** to a profile picker modal (or Orchestrator Home cards) that creates an in-memory `OpenedProject` seeded with the chosen profile's cards.
3. **Card CRUD & Reorder (`crates/ui-egui/src/panels/pubgen/workspace.rs`):**
   - Implement **Add Card** (choose type: Cover, Front Matter, Divider, Review, Table, Chart, Map, Back Cover), **Duplicate Card**, **Delete Card** (with confirmation if non-empty), and **Move Up / Move Down / Drag-and-Drop Reorder**.
   - Recompute automatic chapter/table numbering when cards are reordered or added/removed.
   - Ensure `save_pubgen` persists card order and metadata cleanly.

### Acceptance Criteria
- [x] In `pgs`, clicking a profile card (`DDA BPS`, `BRS BPS`, `General`, `BPS General Report`) on Home seeds starter cards via `ProfileService::seed_cards` with **zero** `.xlsx` or `.rtf` files on disk (`seed_workspace_from_profile_populates_blank_project_only`).
- [x] Users can add, duplicate, delete, and reorder (`◀` / `▶`) cards in Orchestrator.
- [x] `cargo test -p pubgen-core` (`seed_cards_produces_valid_unique_cards_per_profile`) and `cargo test -p designcraft-ui-egui --features pubgen seed_workspace_from_profile` pass.
- [x] `cargo check -p pgs --bin pgs` and `cargo check -p pubgen-cli` pass.

---

## Phase 2 — Replace `.rtf` Files Without Ruining Layout

**Goal:** Eliminate mandatory `.rtf` files while preserving 100% layout fidelity for both uniform `RXX` review chapters and custom `AXX`/`BXX`/`GXX` front-matter pages.

### Tasks
1. **One-time `.rtf` → Native Importer (`crates/pubgen-core`, `crates/textimport`):**
   - Add converter functions using `designcraft_textimport`:
     - `import_rtf_to_fragment(bytes, assets) -> FragmentDoc`: converts `.rtf` into a native `designcraft_doc::Story` + extracted `Asset` images (`\qc`, `\qj`, `\page`, `\pict`, bold/italic/font sizes preserved).
     - `import_rtf_to_narrative(bytes) -> NarrativeDoc`: converts `RXX` `.rtf` into structured `NarrativeDoc` blocks for bilingual editing.
   - Add **"Convert External Files into `.pubgen`"** action in Orchestrator so existing `.xlsx`/`.rtf` projects embed all external files into v3 payloads and detach external file paths.
2. **Compiler & Pipeline Integration (`crates/pubgen-core/src/compiler.rs`, `crates/ui-egui/src/panels/pubgen/pages.rs`, `translation_units.rs`):**
   - Teach `pages.rs` and `compiler.rs` to render `EmbeddedNarrative` and `EmbeddedFragment` directly from `ProjectContent` before falling back to legacy `rtf/` or external disk paths.
   - Wire `NarrativeDoc` into `translation_units.rs` so AI Translate and `BpsGlossary` translate `RXX` blocks directly without `.rtf` intermediate files.
3. **In-App Editors & Starter Templates (`crates/ui-egui/src/panels/pubgen/workspace.rs`, `assets/pubgen/templates/`):**
   - **Review Cards (`RXX`):** Add an in-app **Structured Narrative Editor** in the card inspector (ID + EN side-by-side or stacked, toolbar for Heading / Bold / Italic / Bullet / PageBreak, direct "Translate" button).
   - **Front-Matter Cards (`AXX`, `BXX`, `GXX`):**
     - Ship native starter `FragmentDoc` templates (*Kata Pengantar*, *Tim Penyusun*, *Daftar Isi*) for `BRS` and `DDA` profiles.
     - Add **"Edit Page in Layout Studio"** on fragment-backed cards: opens the target page in DesignCraft mode and saves the edited `Story` + `Asset`s back to `fragments/<card_id>.json` inside `.pubgen` so recompiles keep the layout.

### Acceptance Criteria
- [x] `rtf_to_fragment_preserves_axx_formatting`: importing `A02.rtf`-style RTF into `FragmentDoc` preserves paragraph alignments (`Center`, `Justified`), bold/italic runs, and round-trips via `fragment_to_rtf`.
- [x] `rtf_to_narrative_and_back_round_trips` and `convert_project_external_to_v3_embeds_narratives_and_fragments` pass in `pubgen-core`.
- [x] In-app Structured Narrative Editor on `CardKind::Narrative` cards edits `NarrativeDoc` blocks and syncs to `cached_content` without touching disk (`native_narrative_syncs_to_cached_rtf_without_disk_files`).
- [ ] Full `pgs-cli compile` on a v3 `.pubgen` project with **no `.rtf` files** in the directory (end-to-end CLI wiring).

---

## Phase 3 — In-App Table & Chart Grid Editor (Eliminate `.xlsx` Data Sheets)

**Goal:** Users can create, paste, and edit multi-level tables and chart data inside `pgs` without maintaining external `.xlsx` sheets or typing `--` header syntax.

### Tasks
1. **Compile `TableData` & `ChartData` (`crates/pubgen-core`, `crates/ui-egui/src/panels/pubgen/tables.rs`, `charts/`):**
   - Compile `TableData.header_tree` directly into the `HeaderGrid` / matrix consumed by `tables.rs` and `translation_units.rs` (supporting up to 3 header levels without `--` syntax, while keeping `--` parsing on CSV/XLSX import).
   - Compile `ChartData` directly into the vector chart builder (`charts/spec.rs`).
2. **Interactive Table Grid Editor UI (`crates/ui-egui/src/panels/pubgen/workspace.rs`):**
   - Editable cell grid: add/delete/reorder rows & columns, mark footer/total rows, edit `Sumber` / `Catatan` / `Keterangan` notes.
   - **Visual Multi-Level Header Builder:** select adjacent columns → **Group Header** → enter parent label (ID/EN), plus **Ungroup** action.
   - **Clipboard Paste (`Ctrl+V`):** parse tab-separated (`\t`) and newline-separated clipboard data from Excel / Google Sheets / LibreOffice Calc directly into the grid, auto-expanding rows/columns as needed.
3. **Chart & Map Data Grid:**
   - Reuse the grid editor for `ChartData` (series + categories) and integrate with existing GeoJSON map card settings.

### Acceptance Criteria
- [x] `table_data_group_headers_translate_bilingually`: compiling a `TableData` with 2-level grouped `ColumnNode` headers through `to_csv_bytes()` and `translation_units::collect_units` collects both parent and child headers as `UnitRole::TableHeader`.
- [x] Pasting TSV data (`TableData::from_tsv_paste` / `table_data_from_tsv_paste_handles_ragged_rows`) populates cells and expands rows/columns cleanly without panicking on ragged rows.
- [x] In-app Native Table Grid Editor (`render_table_grid_editor_section` + `sync_native_table_to_cache` + `native_table_syncs_to_cached_csv_without_disk_files`) edits rows/columns, groups/ungroups headers, and syncs to `cached_content` with zero `.xlsx` files on disk.
- [ ] Full end-to-end `pgs` GUI compile + PDF export walkthrough of a blank-seeded publication (Cover + Front Matter + Divider + Review + Table + Chart + Back Cover).

---

## Phase 4 — Optional Connectors & Legacy Import Wizard

**Goal:** Keep smooth interoperability with external data sources and legacy BPS workflows.

### Tasks
1. **Legacy Import Wizard (`pubgen.importXlsx`):**
   - Convert imported `.xlsx` + `.rtf` workbooks into v3 `TableData`, `ChartData`, `NarrativeDoc`, and `FragmentDoc` entries inside `.pubgen`, then detach external file paths.
2. **Per-Card CSV / TSV / JSON Import:**
   - Allow importing `.csv` / `.tsv` / `.json` directly into a Table or Chart card's `TableData` / `ChartData`.
3. **Optional BPS WebAPI Connector:**
   - Fetch statistical tables by table ID/URL directly into `TableData` (with explicit error/offline handling).

### Acceptance Criteria
- [x] `opened_project_from_ingest_v3` converts legacy `.xlsx` + `.rtf` `IngestReport` payloads into self-contained `.pubgen` v3 archives (`narratives/`, `fragments/`).
- [x] `TableData::from_csv_bytes`, `ChartData::from_csv_bytes`, and `TableData::from_bps_webapi_json` parse external CSV/WebAPI JSON into native v3 models (`table_and_chart_import_from_csv_and_bps_webapi_json`), wired to `"Import CSV into Grid"` in the Table Grid Editor.
- [x] `cargo test -p pubgen-core`, `cargo test -p pubgen-cli`, and `cargo check -p pgs --bin pgs` all pass.
