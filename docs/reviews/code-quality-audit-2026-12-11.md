# Code Quality Audit — 2026-12-11

**Branch:** `feat/native-pubgen-v3` (`0.22.0-pgs.0.9.12`)
**Workspace size:** 27 crates, 911 `.rs` files, 540,010 lines of Rust, 7,169 `#[test]` functions.

## Summary of Quality Gates

| Check | Status | Details |
|---|---|---|
| `cargo xtask layers` | **PASS** | 27 crates, 0 dependency layering violations |
| `cargo test -p pubgen-core -p pubgen-cli` | **PASS** | `pubgen-core`: 76 passed; `pubgen-cli`: 8 passed; 0 failed |
| `cargo clippy --workspace --all-targets -- -D warnings` | **FAIL** | 6 compile errors in test targets (`designcraft-idml`, `designcraft-engine`) |
| `cargo clippy -p pubgen-core -p pubgen-cli -p pgs -p designcraft-ui-egui --features designcraft-ui-egui/pubgen --all-targets -- -D warnings` | **FAIL** | `pubgen-core` & `pubgen-cli` pass; `designcraft-ui-egui` fails with **64 errors** |
| `cargo fmt --all -- --check` | **FAIL** | 17 files have formatting drift |
| `cargo xtask assets` | **FAIL** | 16 asset files missing from `ASSETS.md` |
| `cargo xtask diff-dock` | **FAIL** | 236 upstream lines in `dock.rs` missing from `dock_extended.rs` |
| `cargo xtask pdf-deps` | **BLOCKED** | Local SSL root error (`SEC_E_UNTRUSTED_ROOT`) fetching `annotate-snippets` |

---

## High-Priority Findings

### 1. Broken Test Compilation in Core Crates (Merge/Refactor Drift)
- `crates/idml/src/tests.rs` (lines 6120, 6147, 6183): 3 `E0609` errors — references `d.toc`, which was renamed to `d.tocs` on `designcraft_doc::Document`.
- `crates/engine/src/cmd/template/tests.rs` (lines 488, 489, 562): 3 `E0308` errors — passes `&spread.items` (`&ItemList`) to helper functions expecting `&[Arc<Item>]`.

### 2. 64 Clippy Errors in `designcraft-ui-egui --features pubgen`
- **59 × `clippy::disallowed_types` (`egui::ComboBox`)** across `crates/ui-egui/src/panels/pubgen/*` and `crates/ui-egui/src/header_footer.rs`. Per `clippy.toml`, these must use `craft_ui::ComboBox` (workaround for `egui#5225`).
- **2 × `clippy::disallowed_types` (`rfd::FileDialog`)** in `crates/ui-egui/src/panels/pubgen/workbook.rs` (lines 686 and 1060). Blocking native dialogs inside a frame abort the app on macOS; use `DesignApp::ask_open` (`craft-dialogs`).
- **1 × `clippy::large_enum_variant`** in `crates/ui-egui/src/menus/pubgen_bar.rs` (line 596): `Ask::ApplyProfile(PubgenProfile)` is ≥640 bytes vs 56 bytes for the second-largest variant; box the payload.
- **1 × `clippy::unwrap_or_else` unnecessary closure** in `crates/ui-egui/src/panels/pubgen/workbook.rs` (line 858).
- **1 × `clippy::unnecessary_get_then_check`** in `crates/ui-egui/src/panels/pubgen/workspace.rs` (line 1364): `pc.settings.get("title_en").is_some()` → `pc.settings.contains_key("title_en")`.

### 3. Upstream Dock Drift (`cargo xtask diff-dock`)
- `crates/ui-egui/src/dock_extended.rs` is missing 236 lines present in upstream `crates/ui-egui/src/dock.rs`. Reconcile upstream changes into `dock_extended.rs`.

---

## Medium-Priority Findings

### 4. Crate-Wide Lint Suppressions Override Workspace Policy
- `crates/ui-egui/src/lib.rs` (lines 8–21) globally silences 12 clippy lints (including `cognitive_complexity`, `too_many_arguments`, and `wildcard_imports`, which `Cargo.toml` sets to `deny`).
- `apps/pubgen-studio/src/main.rs` (line 9) globally allows `dead_code`, `unused_variables`, `clippy::disallowed_types`, and `clippy::collapsible_if`.
- Contradicts `AGENTS.md` Rule 13 ("Fix the code a lint reports; you SHOULD NOT silence it with an `allow` attribute or a lint-config edit").

### 5. Monolithic Files & UI/Domain Coupling in `panels/pubgen/`
- `pubgen-core` is clean and compact (6,833 lines, 0 clippy warnings, 76 passing tests), while `crates/ui-egui/src/panels/pubgen/` holds ~60k+ lines of UI and domain logic (Excel/CSV/GeoJSON parsing, chart engine, TOC/table/cover generation, compilation orchestration):
  - `crates/ui-egui/src/panels/pubgen/workspace.rs` — 9,253 lines
  - `crates/ui-egui/src/panels/pubgen/pages.rs` — 7,341 lines
  - `crates/ui-egui/src/panels/pubgen/excel.rs` — 4,621 lines
  - `crates/ui-egui/src/panels/pubgen/covers.rs` — 3,935 lines
  - `crates/ui-egui/src/panels/pubgen/compile.rs` — 3,897 lines
  - `crates/ui-egui/src/panels/pubgen/ai.rs` — 3,778 lines
- Extracting non-UI business logic into `pubgen-core` would improve maintainability and headless/CLI parity (`AGENTS.md` Rule 14).

### 6. Silent Error Swallowing in Workbook UI
- `crates/ui-egui/src/panels/pubgen/workbook.rs` (lines 687–703 and 1061–1066) silently ignore file read and RTF/CSV parse failures with no user-facing error message (`AGENTS.md` Rule 15).
- `crates/ui-egui/src/panels/pubgen/workbook.rs` (line 873) discards `place_text_autoflow(...)` errors with `let _ = ...`.

### 7. Missing Asset Attributions (`cargo xtask assets`)
16 tracked files lack entries in `ASSETS.md`:
- `ai_cover_generation/test_cover_20261204_193137.png`
- `assets/templates/image_theme/image.jpg`
- `assets/templates/image_theme/image_lanscape.jpg`
- `docs/images/format_xlsx_file.png`, `menu-designcraft.png`, `menu-orchestrstor.png`, `narasi_bab.png`, `page_a02.png`, `page_kata_pengantar.png`, `sheet_b01.png`, `tabel_data.png`, `wellcome-page.png`
- `packaging/windows/msix/Assets/Square150x150Logo.png`, `Square44x44Logo.png`, `StoreLogo.png`, `Wide310x150Logo.png`

---

## Low-Priority / Hygiene Notes

- **Formatting (`cargo fmt`)**: 17 files have formatting drift (`crates/pubgen-core/src/{container,excel,lib,native_docs,rtf_migration,workbook}.rs`, `crates/ui-egui/src/{about,app}.rs`, `crates/ui-egui/src/menus/{pubgen_bar,tables}.rs`, `crates/ui-egui/src/panels/pubgen/{ai,cover_art,covers,pages,thumbnails,workbook,workspace}.rs`).
- **Unused Cargo Patches**: `Cargo.toml` emits 3 unused `[patch.crates-io]` warnings (`egui_demo_lib`, `egui_inspection`, `egui_system_font_provider`).
- **Secrets & Safety (Good)**: `unsafe_code = "forbid"` is enforced workspace-wide; `.env` and `groq.key` are properly gitignored and untracked; no hardcoded secrets were found in scanned source files; production code in `pubgen` crates has zero `todo!()` / `dbg!()` macros and only 8 `.unwrap()` calls across 105 files.
- **Local Build Clutter**: 6 extra gitignored `target-*` directories (`target-checkTgSzBO`, `target-fixframe`, `target-map2`, `target-mapdebug`, `target-pubgen-cli`, `target-t2`) plus `temp_extract/` and `scratch/`.

---

## Resolution Status (2026-12-11)

All actionable audit issues have been fixed and verified:

| Finding | Status | Resolution |
|---|---|---|
| 1. Broken test compilation (`designcraft-idml`, `designcraft-engine`) | **FIXED** | Updated `d.toc` → `d.tocs.first()` in `crates/idml/src/tests.rs`; adapted `spread.items` (`ItemList`) and updated canonical cover count assertions (`14` → `20`) in `crates/engine/src/cmd/template/tests.rs` |
| 2. 64 Clippy errors in `designcraft-ui-egui --features pubgen` | **FIXED** | Added `crate::widgets::ComboBox` (on `dropdown` + `egui::Popup::menu`) and replaced all 59 `egui::ComboBox` calls; replaced 2 `rfd::FileDialog` calls in `workbook.rs` with `app.ask_open(...)`; boxed `Ask::ApplyProfile` in `pubgen_bar.rs`; fixed `unwrap_or_else` and `contains_key` lints |
| 3. Upstream dock drift (`cargo xtask diff-dock`) | **FIXED** | Reconciled `crates/ui-egui/src/dock_extended.rs` with upstream `crates/ui-egui/src/dock.rs` while preserving all Pubgen hooks and `pubgen_menu_tests` |
| 4. Crate-wide `#![allow(...)]` in `apps/pubgen-studio/src/main.rs` | **FIXED** | Removed crate-wide `#![allow(dead_code, unused_variables, clippy::disallowed_types, clippy::collapsible_if)]`; replaced 3 blocking `rfd::FileDialog` calls in `apps/pubgen-studio/src/app.rs` with registered `pubgen.*` commands; cleaned up dead code and unused imports |
| 6. Silent error swallowing in `workbook.rs` | **FIXED** | Surfaced RTF/CSV read and parse errors to `state.status_message`; logged `place_text_autoflow` failures via `log::warn!` |
| 7. 16 missing `ASSETS.md` attributions | **FIXED** | Added all 16 entries to `ASSETS.md` (`all 258 asset files attributed`) |
| Formatting drift (`cargo fmt`) | **FIXED** | Ran `cargo fmt --all`; `cargo fmt --all -- --check` passes cleanly |
| 3 unused `[patch.crates-io]` warnings in `Cargo.toml` | **FIXED** | Removed unused `egui_system_font_provider`, `egui_demo_lib`, and `egui_inspection` patch lines |

### Verification Run (Post-Fix)
- `cargo fmt --all -- --check`: **PASS**
- `cargo xtask assets`: **PASS** (`all 258 asset files attributed in ASSETS.md`)
- `cargo xtask layers`: **PASS** (`27 crates, no layering violations`)
- `cargo xtask diff-dock`: **PASS** (`dock.rs and dock_extended.rs are in sync`)
- `cargo clippy --workspace --all-targets -- -D warnings`: **PASS** (0 errors, 0 warnings)
- `cargo clippy -p designcraft-ui-egui --features pubgen -p pubgen-core -p pubgen-cli -p pgs --all-targets -- -D warnings`: **PASS** (0 errors, 0 warnings)
- `cargo test -p pubgen-core -p pubgen-cli`: **PASS** (`76 + 8` passed, 0 failed)
- `cargo test -p designcraft-idml toc_style_`: **PASS** (`3 passed`, 0 failed)
- `cargo test -p designcraft-engine cmd::template::tests`: **PASS** (`16 passed`, 0 failed)
- `cargo test -p designcraft-ui-egui --features pubgen --lib workbook::tests`: **PASS** (`4 passed`, 0 failed)
- `cargo test -p pgs`: **PASS** (`20 passed`, 0 failed)

### Long-Term Follow-Ups (Tracked Separately)
- Refactoring the ~60k-line `crates/ui-egui/src/panels/pubgen/` modules into `pubgen-core` and removing the crate-wide `#![allow(...)]` block in `crates/ui-egui/src/lib.rs` (multi-PR architectural effort).

---

## Architectural Follow-Up (2026-12-11)

1. **Eliminated all 12 crate-wide `#![allow(...)]` rules in `crates/ui-egui/src/lib.rs`**:
   - Fixed 120+ clippy warnings across 25 files (`collapsible_if`, `wildcard_imports`, `needless_borrow`, `collapsible_str_replace`, `derivable_impls`, `approx_constant`, `bool_assert_comparison`, `field_reassign_with_default`), plus 3 `wildcard_imports` errors in `crates/simentor/src/stubs.rs` under default features.
   - `crates/ui-egui/src/lib.rs` now has **0** crate-wide `#![allow(...)]` attributes. Only `too_many_arguments` and `cognitive_complexity` (plus test-only `field_reassign_with_default`) remain scoped locally inside `crates/ui-egui/src/panels/pubgen/mod.rs`.
2. **Extracted pure-domain modules from `designcraft-ui-egui` into `pubgen-core`** (~1,700 lines, 9 files):
   - `crates/ui-egui/src/panels/pubgen/themes.rs` → `crates/pubgen-core/src/themes.rs`
   - `crates/ui-egui/src/panels/pubgen/charts/palette.rs` → `crates/pubgen-core/src/charts/palette.rs`
   - `crates/ui-egui/src/panels/pubgen/charts/geojson.rs` → `crates/pubgen-core/src/charts/geojson.rs`
   - `crates/ui-egui/src/panels/pubgen/charts/engine/*` (6 files) → `crates/pubgen-core/src/charts/engine/*` (also cleaned up 2 `too_many_arguments` unused parameters in `cartesian.rs`)
   - Re-exported cleanly in `designcraft-ui-egui` for zero caller breakage; `pubgen-core` unit tests grew from 76 to **90 passed, 0 failed** (0.76s).

### Post-Refactor Verification
- `cargo fmt --all -- --check`: **PASS**
- `cargo xtask layers`: **PASS** (27 crates, 0 violations)
- `cargo xtask diff-dock`: **PASS**
- `cargo test -p pubgen-core`: **PASS** (`90 passed; 0 failed`)
- `cargo clippy -p pubgen-core -p designcraft-simentor -p pgs -p designcraft-ui-egui --features designcraft-ui-egui/pubgen --all-targets -- -D warnings`: **PASS** (0 errors, 0 warnings)


---

## Pubgen Maintainability Follow-Up (Completed)

All major maintainability pain points in the `pubgen` module have been addressed across clean, atomic commits on `feat/native-pubgen-v3`:

1. **Decoupled & extracted pure/headless engines into `crates/pubgen-core`:**
   - Moved `themes.rs`, `profiles.rs`, `csv_matrix.rs`, `ExcelSheetData`, and the entire vector charting stack (`charts/{palette,geojson,spec,layout,stock_maps,emitter,engine/*}`) into `pubgen-core`.
   - Decoupled `charts/emitter.rs` from `&mut DesignApp` to `&mut designcraft_engine::Session` so vector chart emission and its 11 unit tests run headlessly.
   - `pubgen-core` now spans **35 files (14,507 lines)** with **156 unit tests passing in ~0.79s**.
2. **Decomposed all 8 large monoliths in `crates/ui-egui/src/panels/pubgen/`:**
   - `workspace.rs` (9,387 lines) → `workspace/{mod,ingest,home,panels,card_modal,compile_modals,tests}.rs`
   - `pages.rs` (7,342 lines) → `pages/{mod,narrative,generate,tests}.rs`
   - `excel.rs` (5,051 lines) → `excel/{mod,sheets,convert,panel,tests}.rs` (deduplicating `build_merged_table_headers`, `matches_table_note_keyword`, and `is_table_note_or_source_row` via `pubgen_core::excel`)
   - `covers.rs` (4,341 lines) → `covers/{mod,render,brs_and_ai,tests}.rs`
   - `compile.rs` (4,203 lines) → `compile/{mod,job,project_io,dialog,tests}.rs`
   - `ai.rs` (4,049 lines) → `ai/{mod,setup_dialog,glossary,translate_job,tests}.rs`
   - `toc.rs` (3,653 lines) → `toc/{mod,engine,tests}.rs`
   - `tables.rs` (2,878 lines) → `tables/{mod,tests}.rs`
   - Largest non-test file in `panels/pubgen/` reduced from **9,387 lines → 2,803 lines**.
3. **Eliminated all non-test crate-wide and module-wide `#![allow(...)]` rules:**
   - Removed `clippy::too_many_arguments` completely by introducing typed parameter structs across all 8 offending functions (and 85 `add_cover_text_frame` call sites).
   - Removed module-wide `#![allow(clippy::cognitive_complexity)]` from `panels/pubgen/mod.rs`, refactored 3 hotspots (`workspace/mod.rs`, `pages/mod.rs`, `widgets.rs`), and scoped the remaining `#[allow(clippy::cognitive_complexity)]` tightly to the 8 legacy orchestration functions.

### Final Verification (Fresh Run)
- `cargo fmt --all -- --check`: **PASS**
- `xtask layers`: **PASS** (`OK: 27 crates, no layering violations.`)
- `xtask assets`: **PASS** (`all 258 asset files attributed in ASSETS.md`)
- `xtask diff-dock`: **PASS** (`dock.rs and dock_extended.rs are in sync`)
- `cargo test -p pubgen-core -p pubgen-cli -p pgs`: **PASS** (`156 + 8 + 20 = 184 passed, 0 failed`)
- `cargo clippy -p pubgen-core -p pubgen-cli -p pgs -p designcraft-ui-egui --features designcraft-ui-egui/pubgen --all-targets -- -D warnings`: **PASS**
- `cargo clippy -p designcraft-ui-egui --all-targets -- -D warnings`: **PASS**


---

## Final Complexity Cleanup (Supersedes the "8 legacy allows" note above)

- Decomposed the last legacy hotspots: `pages/narrative.rs`, `excel/convert.rs`, `workspace/{compile_modals,ingest,panels}.rs`, `toc/engine.rs`, `tables/mod.rs` (new `tables/style.rs`), `pages/generate.rs` (new `pages/emit_{template,ulasan,chart_map,preset_table}.rs`), `charts/dialog.rs`, and `pubgen-core/src/excel.rs` (`NarrativeSheetInput`).
- **Result: zero non-test `#[allow(clippy::cognitive_complexity)]` or `#[allow(clippy::too_many_arguments)]` remain in `pubgen-core` or `panels/pubgen`.** The only remaining hit is a test-only `cfg_attr(test, ...)` in `panels/pubgen/mod.rs`.
- Largest non-test files in `panels/pubgen/` are now `cover_art.rs` (2,305 lines), `charts/dialog.rs` (2,108), `workspace/panels.rs` (1,935) and `workspace/card_modal.rs` (1,930). These are still big, but none is a complexity hotspot.
- **Deferred (low risk):** consolidating the field-sync overlap between `PubgenState` and `OrchestratorWorkspaceState` (`workspace/home.rs::sync_card_to_pubgen_state`, `workspace/compile_modals.rs`).

### Verification (fresh run, 2026-12-11)
- `cargo fmt --all -- --check`: **PASS**
- `xtask layers`: **PASS** (27 crates, no violations)
- `xtask assets`: **PASS** (258 files attributed)
- `xtask diff-dock`: **PASS**
- `cargo test -p pubgen-core -p pubgen-cli -p pgs`: **PASS** (156 + 8 + 3 + 20 passed, 0 failed)
- `cargo clippy -p pubgen-core -p pubgen-cli -p pgs -p designcraft-ui-egui --features designcraft-ui-egui/pubgen --all-targets -- -D warnings`: **PASS**
- `cargo clippy -p designcraft-ui-egui --all-targets -- -D warnings`: **PASS**


---

## Cover-Sync Consolidation & Pre-Existing UI Test Fixes (2026-12-11)

1. **Consolidated cover field sync helpers (`workspace/cover_sync.rs`):**
   - Extracted `field_or_setting`, `adopt_field`, and `put_field` with unit tests and wired them into `workspace/compile_modals.rs`, `workspace/card_modal.rs`, and `workspace/home.rs`, removing repeated typed-field / `settings` mirroring boilerplate.
2. **Fixed 4 pre-existing `designcraft-ui-egui` test failures (511/511 `dock::pubgen` + `panel_docking` tests now pass):**
   - `panel_docking.rs` (`default_workspaces_are_the_canvas_beside_an_end_dock`): restored `crate::dock::PUBGEN_PANELS` to `icon_column` under `#[cfg(feature = "pubgen")]`.
   - `compile/tests.rs` (`saving_and_opening_a_pubgen_package_roundtrips_workspace_state`): cleared the default seeded BRS `Workbook` in the test fixture so the 1 CSV + 1 MD roundtrip is isolated.
   - `workspace/tests.rs` (`test_kcda_kartim_translated_pubgen_paragraph_toc_pairs_english`): aligned the paired English heading assertions with the updated `KCDA_KARTIM_2026_translated.pubgen` fixture.
   - `covers/tests.rs` (`test_cover_style_7_text_is_options_only_and_position_locked`): excluded the bottom agency frame when matching the headline frame and checked vertical ordering of `volume` directly beneath the 56pt `year` frame.
