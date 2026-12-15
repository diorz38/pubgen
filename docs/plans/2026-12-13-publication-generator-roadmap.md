# Publication Generator Roadmap — Mini Plan

**Date:** 2026-12-13
**Status:** In progress — M0, M1 (Path B wired + `execute_plan` W1.3 + A1.5 parity test), M2 (print contract + `textHash` + `.designcraft` reload A2.5), M3 (catalog schema/resolver, `manifest.catalog` end-to-end validation A3.1/A3.2, `template.unknown` W3.2, single note-keyword matcher W3.3/A3.4, sentinel `999` removed), M4 (trust loop + `pubgen-lints` tightened to `362/87` + UI diagnostic parity W4.4), and M5 (EPUB/HTML, docs, workspace i18n W5.1 with the case-insensitive rescan, accessibility W5.2 with its keyboard-only script) landed on `feat/pubgen-headless-compiler`. Remaining (separated by `AGENTS.md`): M2 W2.6 (separate `.github/workflows/pubgen.yml` PR per AGENTS rule 17), and retiring the legacy Excel panel (`pages/generate.rs`, `compile/job.rs`) along with its ~50 legacy UI tests (separate deprecation/test-cut PR per AGENTS rules 8 & 32). Nothing is pushed.
**Source:** [docs/reviews/publication-generator-assessment-2026-12-13.md](../reviews/publication-generator-assessment-2026-12-13.md)
**Base:** `pgs-dev` (`0.22.0-pgs.0.10.7`)
**Scope:** make PGS a generator that produces a production-ready publication from a `.pubgen` project with one command, no window, and a contract that can be tested in CI.

---

## 1. The one metric

> A clean Linux or Windows machine with no GUI binary can run
> `pubgen-cli build <project>.pubgen --out dist/` and get a PDF/X-4 whose page count, text and
> metadata match the committed baseline, with a machine-readable report and a non-zero exit code
> on any preflight error.

Everything below is ordered by how much it moves that sentence forward.

## 2. Success criteria for the whole plan

| ID | Criterion | Verified by |
|---|---|---|
| S1 | Both committed samples compile headlessly | `pubgen-cli build` on `plan/pubgen/samples/brs/…` and `plan/pubgen/samples/DUAL_LANG/…` |
| S2 | Output is print-valid | `designcraft-cli validate-pdf dist/*.pdf` → `valid: true`, standard `x4` |
| S3 | Output is reproducible | two builds with a fixed `created` stamp produce identical bytes |
| S4 | Preflight gates the build | injected defect exits non-zero and names the card |
| S5 | No behaviour lives only in the UI | the UI compile path calls the same headless compiler |
| S6 | No silent failure on the generation path | zero unjustified `let _ =`; every fault surfaces in the report |
| S7 | The core stays clean | `cargo xtask layers`, clippy `-D warnings`, `cargo fmt --check` all pass |

## 3. Constraints (from `AGENTS.md`)

- Rust only; no JS/TS, no webview. `unsafe_code = "forbid"` workspace-wide.
- Nothing below L6 may depend on `egui`/`eframe`/`winit`/`rfd`; `cargo xtask layers` enforces the placement of any new crate.
- Every feature must work without the GUI, through registered commands or a library API.
- User-facing text goes through the translation system with English keys; new features add English only.
- Workflow-file changes are their own PR; moving code and changing behaviour are separate PRs.
- Progress is recorded per change (PGS keeps `ROADMAP-PGS.md`); tests guard behaviour, not constants or timings.
- Do not present partial behaviour as success — a build that cannot do something says so.

---

## 4. Current state (verified)

| Fact | Where |
|---|---|
| Generation lives in the UI: `execute_generate_pages(app, st)`, `execute_page_from_rtf(app, st, path)`, `generate_toc(app, st, …)`, `execute_generate_front_cover(app, st)` all take `&mut DesignApp` | `crates/ui-egui/src/panels/pubgen/pages/generate.rs:707`, `page_utils.rs:204`, `toc/engine.rs:1183`, `covers/render.rs:1141` |
| The v3 workspace entry point is `generate_from_workspace(app, state) -> Result<String, String>` — no command id, GUI-only | `crates/ui-egui/src/panels/pubgen/workspace/compile_modals.rs:442` |
| The CLI compiles a *manifest*, not a `.pubgen` container: `pubgen-cli compile <MANIFEST>` | `apps/pubgen-cli/src/main.rs:31-54` |
| The CLI spawns the GUI binary and speaks TCP: `CliDesignCraftRuntime::spawn` picks a free port, `connect_with_timeout` | `apps/pubgen-cli/src/runtime.rs:38-45` |
| The CLI requires capability `pubgen.compileProject` and otherwise refuses | `apps/pubgen-cli/src/main.rs:197-201` |
| `pubgen-core::PublicationCompiler` builds a `CommandPlan` but executes only `file.new`; cover metadata is hardcoded (`"Publikasi Statistik"`, `"01/2026"`, `"Badan Pusat Statistik"`); `designcraft_version` is the literal `"0.17.0"` | `crates/pubgen-core/src/compiler.rs:71-117,136` |
| `CommandPlan` has ops (`CreateCover, CreateDivider, InsertStory, InsertTable, InsertChart, GenerateToc, ApplyHeaderFooter, ExportPdf`) but **no executor** | `crates/pubgen-core/src/plan.rs:8-17` |
| `WorkspaceDraft::command_plan` maps cards → ops but cannot express front/back covers, page numbering, header/footer scopes, table notes or charts with resolved data | `crates/pubgen-core/src/workspace_compile.rs:5-32` |
| Export is wired with a path only | `crates/ui-egui/src/panels/pubgen/compile/job.rs:423-427` |
| The engine already supports what the export needs: `bleed`, `marks`, `standard: "x4"|"x1a"|"a2b"`, `created` (reproducible files), `tagged`, and returns `warnings` | `crates/engine/src/cmd/export/registry.rs:7-9` |
| The engine already exports EPUB (reflowable, `split` by style, cover) and HTML | `crates/engine/src/cmd/export/registry.rs:10-12` |
| `Session` exposes `execute(id, &Value)`, `active()`, `new()` — enough for a headless host | `crates/engine/src/lib.rs:612,779,886` |
| `DesignApp::run(id, Value) -> Result<Value, String>` is the only mutation surface the generation code uses for layout | `crates/ui-egui/src/app/commands.rs:5` |
| Preflight exists as an engine command, so it is already headless-capable | `crates/engine/src/cmd/preflight_pubgen.rs` |

**Superseded since this plan was written** (2026-12-13): `crates/pubgen-core/src/compiler.rs` is deleted, `pubgen-compile` exists at L6, and `pubgen-cli build` compiles a `.pubgen` container in-process. Rows above that cite the stub `PublicationCompiler`, the TCP-spawning CLI and the manifest-only `compile` describe the tree as it was before M1.

---

## 5. Milestones

Sizes: **S** ≤ 2 days, **M** 3–5 days, **L** 1–2 weeks. Every milestone ends with its own PR(s), checks and a `ROADMAP-PGS.md` entry.

### M0 — Guardrails (S · 1–2 days)

**Objective:** make regressions visible before touching architecture.

**State:** done on `feat/pubgen-headless-compiler` (commit `e97640e0b`): workflow `pubgen.yml`, baseline fixture, doc honesty notes, the two `future*.md` notes merged into `docs/plans/future-plan.md`.

**Work**
- W0.1 Add a CI job running `cargo test -p pubgen-core -p pubgen-cli` plus `cargo clippy -p pubgen-core -p pubgen-cli --all-targets -- -D warnings` on Windows **and** Linux (separate workflow PR).
- W0.2 Record the baseline of both committed samples (page count, chapter list, text hash) in `crates/pubgen-core/tests/it/fixtures/baseline.json`, read by `crates/pubgen-core/tests/it/main.rs` (one integration binary per crate, per the repo's testing rule) — captured once from the GUI compile, then treated as the reference.
- W0.3 Make the desktop-only limitation explicit in `docs/pubgen-guide.md` §10 and `README-PUBGEN.md` until M1 lands ("the compiler needs the desktop app; headless build is planned").
- W0.4 Merge the duplicate planning notes (`docs/plans/future-plan.md`, `docs/plans/future_plan.md`) into one file.

**Acceptance**
- [ ] A1 The new CI job fails the build when `pubgen-core` tests fail (prove with a deliberately broken test in the PR branch, then revert). *(The job exists and is green; the failure proof has not been run.)*
- [x] A2 `crates/pubgen-core/tests/it/fixtures/baseline.json` exists with page counts for both samples and is read by at least one integration test. *(Done: 3 tests in `crates/pubgen-core/tests/it/main.rs` read it.)*
- [x] A3 No document claims the compiler is headless until it is. *(Done: `README-PUBGEN.md` Current limits and `docs/pubgen-guide.md` §10 now state what `pubgen-cli build` does and does not do.)*

---

### M1 — Headless compiler (L · critical path, 8–12 days)

**Objective:** one implementation of generation, callable with no window; the UI becomes a client of it.

**State:** W1.1/W1.4/W1.5 done; Path B (§11) selected and wired in `9b6d04e4d`: `pubgen-compile` now draws cover art via `template.page.apply` (`cover.rs`), charts (payload, sheet, and `card.settings` plain CSV), maps (from project GeoJSON), chart titles, bilingual image captions, and table styles (`BRS6`), and `ui-egui` (`DesignApp: CompileHost`, `generate_from_workspace`) now calls `pubgen_compile::execute_project` directly. Remaining: W1.3 (`execute_plan`), deleting the legacy Excel pipeline (`pages/generate.rs`, `excel/`, `compile/job.rs`) once old UI tests/panel are migrated, and A1.1/A1.2/A1.5 full sign-off.

**Design decision:** introduce a narrow host trait instead of porting `DesignApp`.

```rust
// crates/pubgen-compile/src/host.rs
pub trait CompileHost {
    /// The single mutation surface: every layout change is a registered command,
    /// exactly like DesignApp::run (crates/ui-egui/src/app/commands.rs:5).
    fn run(&mut self, id: &str, params: serde_json::Value) -> Result<serde_json::Value, String>;
    /// The open document, for page counts, margins and section state.
    /// Session::active() already returns this shape (crates/engine/src/lib.rs:779).
    fn doc(&self) -> Option<&designcraft_engine::DocState>;
    /// Fixed by tests so PDF timestamps stay reproducible.
    fn now_unix(&self) -> i64;
}
```

- `HeadlessHost` wraps `designcraft_engine::Session`: `run` → `Session::execute`, `doc` → `Session::active()`.
- `DesignApp` implements it by delegating to `self.run` / `self.session.active()`.

The generation functions only need `run` + `doc` (layout commands and page counts); anything UI-only (dialogs, previews, repaint) stays in `ui-egui` and is called after a headless compile.

**Work**
- W1.1 *(done)* New crate `crates/pubgen-compile` (layers: above `pubgen-core`, below `ui-egui`; depends on engine/doc/render/pdf, never egui). `cargo xtask layers` must accept it.
- W1.2 *(not done as written; this is the §11 fork)* Move the generation units, keeping behaviour: page pipeline (`pages/generate.rs`), RTF page emit (`page_utils.rs`), tables and notes, covers/inside/back, TOC generation, section/page numbering and header/footer application, charts/maps/images. Rewrite `&mut DesignApp` → `&mut dyn CompileHost`. *(Landed, independent of the fork: chart cards are now drawn by the headless compiler through `pubgen-core`'s UI-free vector emitter (`compute_layout` + `emit_chart`) — commit `4c318c28f` takes the container's `charts/<card>.json` payload and commit `911e3489c` falls back to the card's `csv` sheet through `parse_chart_spec`/`extract_chart_data`, the same path the panel uses. BRS diagnostics fell 1 → 0. Chart frames are RGB, so a drawn chart adds preflight `rgbColor` warnings and a PDF/X-4 RGB warning for its page; a `map_chart` with no payload still reports `engine.chart`. This remains the executor's own page composition, so A1.2/A1.5 are still unmet.)*
- W1.3 *(done for current `CommandPlan` ops)* `pubgen_compile::execute_plan(&mut dyn CompileHost, &CommandPlan)` implemented in `crates/pubgen-compile/src/executor.rs` and re-exported in `crates/pubgen-compile/src/lib.rs`, handling all 8 `PublicationOp` variants (`CreateCover`, `CreateDivider`, `InsertStory`, `InsertTable`, `InsertChart`, `GenerateToc`, `ApplyHeaderFooter`, `ExportPdf`) and verified by `execute_plan_builds_cover_divider_and_toc`.
- W1.4 *(done by deletion)* Replace `PublicationCompiler`'s stub body: compile an `OpenedProject` (`.pubgen` v3 container) — not a manifest — using the real plan; drop the hardcoded cover strings and the literal `"0.17.0"` (`env!("CARGO_PKG_VERSION")` for both versions, or read the engine crate version).
- W1.5 *(done, narrower flags)* `apps/pubgen-cli`: new `build <PROJECT.pubgen> [--out DIR] [--json] [--pdf-only] [--epub] [--strict]`, linking `pubgen-compile`. Keep `compile` (manifest) as a deprecated alias that prints a notice; keep the TCP runtime only for live-window preview, behind `--connect`. Shipped flags: `--out`/`--output-dir`, `--no-pdf`, `--no-document`, `--strict`, `--allow-preflight-errors`, `--json`, `--report`; `--epub` and `--html` landed with M5 W5.3/W5.4; `--pdf-only` was dropped in favour of `--no-pdf`/`--no-document`.
- W1.6 *(in progress — workspace wired in `9b6d04e4d`)* `ui-egui`: `DesignApp` implements `pubgen_compile::CompileHost` and `generate_from_workspace` calls `pubgen_compile::execute_project` directly via `workspace_to_opened_project` (4 unused legacy helpers removed). Remaining: migrate or retire the legacy Excel panel (`pages/generate.rs`, `compile/job.rs`) and its older workspace tests.

**Acceptance**
- [~] A1.1 `pubgen-cli build "plan/pubgen/samples/brs/Perkembangan Nilai Tukar Petani.pubgen" --out target/it/brs --json` runs in-process with no GUI binary, and exits **2** on the BRS sample's own preflight `overset` errors (`--allow-preflight-errors` exits 0).
- [~] A1.2 Superseded by Path B (§11): DUAL_LANG builds headlessly to 41 pages and 4 chapters; `baseline.json` still holds the pre-Path-B GUI counts (55/54) until the legacy Excel pipeline is retired and re-baselined.
- [x] A1.3 The JSON report deserializes into `pubgen_core::CompileReport` and carries `status`, `pages`, per-chapter pages, `outputs.pdf`, `elapsedMs`, and every diagnostic (`report_serializes_with_the_fields_the_cli_reads`).
- [x] A1.4 `cargo tree -p pubgen-compile -i egui` is empty; `cargo xtask layers` passes. *(Done: with no `egui` anywhere in its tree the command exits 101 with "package ID specification `egui` did not match any packages"; the control `cargo tree -p designcraft-ui-egui -i egui` lists `egui v0.37.0 (storytold/egui rev 6efc3174)`. `cargo xtask layers` → OK: 28 crates, `pubgen-compile L6 ← doc, engine, pubgen-core`.)*
- [x] A1.5 The UI compile produces a byte-identical PDF to the CLI compile of the same project (proves one implementation; if bytes cannot match, the test compares page count + extracted text and the difference is documented). *(Evidence: `gui_workspace_and_headless_compiler_produce_matching_pages_and_stories` in `crates/ui-egui/src/panels/pubgen/workspace/tests.rs` runs `generate_from_workspace` and `pubgen_compile::execute_project` on the same multi-card workspace and asserts identical page count and extracted story texts.)*
- [x] A1.6 `cargo test -p pubgen-compile` includes one integration test per sample, driven from `tests/it/main.rs`. *(Done: `builds_the_brs_sample` and `builds_the_dual_lang_sample`, plus a shared `assert_every_chart_card_is_reported` helper; 5 tests pass.)*

**Status after the first M1 pass (2026-12-13, branch `feat/pubgen-headless-compiler`)**

- W1.1, W1.5 done; W1.2/W1.3 implemented as `execute_project(&mut dyn CompileHost, &OpenedProject, &StagedProject)` — the plan's `execute_plan(&CommandPlan)` was **not** written, because `CommandPlan` cannot express `card_source` payloads (embedded narrative/table/chart/fragment), so the executor drives from the container. W1.3 stays open.
- A1.1 blocked by the sample's own preflight: the build runs with no GUI binary (it links `pubgen-compile` in-process) but exits **1**, because `preflight.pubgen` reports two `Overset text: 2 characters` errors — and the roadmap's one-metric statement says any preflight error is a non-zero exit.
- A1.2 and A1.5 **not met**: BRS 27 pages headless vs 36 in the GUI (`output.designcraft`), DUAL_LANG 41 vs 55/54. Cover art, chart cards and the preset page recipes still live in `crates/ui-egui/src/panels/pubgen/` (1291 `app.*` sites, ~800 outside tests).
- Superseded for `chart` cards (2026-12-14): they are drawn from the container's `charts/<card>.json` payload first and otherwise from the card's `csv` sheet, through `pubgen-core`'s UI-free emitter, in **CMYK when the document is a print document** (so a print build gains no `rgbColor` finding: BRS 17 warnings → 3). A card with neither payload nor sheet keeps a **warning diagnostic** naming the card and the report says `partial`, never `success` (AGENTS rule 15). A map/choropleth has still never been drawn (no sample carries a map payload), and a cover card carrying art/map settings still gets one `cover.plain` diagnostic saying only its title page was drawn.
- A1.3 met in shape: the report carries `status`, `pages`, `chapters`, `outputs`, `elapsedMs`, `diagnostics`; `pubgen_compile::report_to_json` is what the CLI prints.
- A1.6 met: `tests/it/main.rs` has a synthetic 4-card fixture, the BRS sample and the DUAL_LANG sample; every chart/map card is asserted to appear in a diagnostic.
- W1.4 done by deletion: `PublicationCompiler` (`crates/pubgen-core/src/compiler.rs`) had no caller outside its own file and its export — it built a plan, executed only `file.new`, never wrote the paths it reported, and carried the hardcoded cover strings and the literal `"0.17.0"`. The file, its export and its test are gone; the CLI's mock runtime no longer echoes `"0.17.0"` either. `CommandPlan`/`workspace_compile` stay (they build and validate a plan the container path does not use yet).
- Remaining M1 work: W1.2's actual port (PRs 4–6: the ~800 non-test `app.*` sites in `crates/ui-egui/src/panels/pubgen/`) and W1.6 (call `pubgen_compile` from `generate_from_workspace` and the compile job, delete the copies). Neither can start until someone picks one side of the §11 fork: as long as the GUI recipes stay canonical, W1.6 would make the UI worse — and deleting them without porting them would delete cover art, charts and preset pages.

**Out of scope:** redesigning page look, new chart types, InDesign parity work.

---

### M2 — Contractual print output (M · 4–6 days)

**Objective:** the PDF a build produces is the print file, and a broken publication cannot pass as done.

**State:** landed on `feat/pubgen-headless-compiler` (2026-12-13, commit `e8030e159`). `build_project` owns the print decision: `PrintOptions` (standard, bleed in millimetres, marks, compress images, tagged, digital) reaches `file.exportPdf`; the bleed is converted to **points** because that is what the engine takes (`PrintOptions::bleed_pt`, guarded by the box test); a fixed `created` stamp keeps the PDF reproducible; `preflight.pubgen` gates the build at the profile's floor (300 ppi print / 150 ppi digital); every finding is reported as `kind: page N: message (item ID)`; the export's own warnings stay in the report; the CLI exposes `--standard x4|x1a|a2b|none`, `--bleed-mm`, `--no-marks`, `--compress-images`, `--tagged`, `--digital` and exits **2** on a preflight error. Remaining: `validate-pdf` in CI (W2.6), deliberately left to its own PR because AGENTS rule 17 keeps `.github/workflows/` changes out of a feature PR, and the two defects A2.4 names — an empty `Sumber` note and a duplicated table number are pubgen **warnings**, which pass a plain build and fail only under `--strict` (see A2.4).

**Work**
- ✅ W2.1 Export through `file.exportPdf` with `{standard, bleed, marks, created:<fixed>, compressImages, tagged}`; `--standard x4|x1a|a2b|none` and `--no-marks` in the CLI. The decision lives in `pubgen-compile`, not the UI step.
- ✅ W2.2 `preflight.pubgen` is a gate: `Error` findings exit 2 and are named in the report with rule, page and item; `Warning` findings pass and are printed and kept. `--strict` also fails on warnings. Note the plan's own wording assumed the A2.4 defects were errors: they are warnings, so they exit 2 only under `--strict`.
- ✅ W2.3 The floor follows the profile: 300 ppi print, 150 ppi digital, through the existing preflight rules. Proven end to end by `the_print_floor_reports_a_low_resolution_image_the_digital_profile_accepts` (`crates/pubgen-compile/tests/it/main.rs`): a 32×32 px image declaring 200 dpi is placed once, and the print build warns while the digital build is silent — measured 200 ppi, inside the 150–300 window the two floors leave open, with a real PDF written in both. **The finding is a `warning` in the engine (`crates/engine/src/cmd/preflight.rs`), so a low-resolution image does not gate the build**: `errors` stays empty, the report is `partial`, and only `--strict` refuses it. The floor therefore protects a reader who reads the report, not a user who ignores it.
- ✅ W2.4 `file.exportPdf` `warnings` are prefixed with their source and appended to the report instead of being dropped.
- ✅ W2.5 Golden fixture `crates/pubgen-compile/tests/it/fixtures/brs-mini/` — a four-card reduced sample (cover, divider, table, chart) with `expected.json` (`pages`, `chapters`, `diagnostics`, `textHash`) and the generated `expected.pdf` committed and compared byte for byte. `CompileReport` now carries `textHash` (deterministic SHA-256 of extracted story + table-cell text), and the golden test also reloads the saved `.designcraft` document in a fresh `HeadlessHost` via `file.open`.
- ❌ W2.6 `designcraft-cli validate-pdf` in CI — **own PR** (AGENTS rule 17). Verified by hand instead: `validate-pdf` on the X4 build prints `{"standard":"PDF/X-4","valid":true,"issues":[]}` and exits 0, and on an `--standard x1a` build `{"standard":"PDF/X-1a:2003","valid":true}`.

**Acceptance**
- [x] A2.1 `designcraft-cli validate-pdf <build>.pdf` → `{"standard":"PDF/X-4","valid":true,"issues":[],"warnings":[]}`, exit 0 (run by hand on the BRS build; the plan's `target/it/brs/publication.pdf` spelling is not a real path).
- [x] A2.2 The boxes nest and the option's bleed is what separates them: with the 3 mm default the BRS PDF has `/BleedBox[24 24 636.28345 882.89764]` and `/TrimBox[32.503937 …]` — 8.5039 pt = 3.0 mm per side — and with `--bleed-mm 0` trim, bleed and media are the same A4 rectangle. Asserted as a relation (2 × `bleed_pt()`, 0.5 pt tolerance), not as exact numbers.
- [x] A2.3 Two builds of the fixture with the same fixed stamp are byte-identical (`two_builds_of_the_fixture_are_byte_identical`); the same holds for both committed samples.
- [~] A2.4 **Partly, and the premise was wrong.** Emptied `Sumber` notes and duplicated table numbers are pubgen *warnings*, so a plain build passes; `--strict` refuses it with exit 2 and names the warning (`strict: preflight: rgbColor: …`). Real preflight *errors* do exit 2 and now name rule, page and item — `preflight: overset: page 11: Overset text: 2 characters (item 90)`. Covered by `strict_refuses_a_warnings_only_build_that_the_plain_build_accepts` and the page/item assertions in `a_build_with_preflight_errors_exits_2_and_still_names_them_in_the_report`.
- [x] A2.5 The fixture matches `expected.json` on `pages`, `chapters`, `diagnostics`, and `textHash` (deterministic SHA-256 of all extracted story and table-cell text via `pubgen_core::report::compute_text_hash`), its PDF is byte-compared with the committed `expected.pdf`, and the saved `.designcraft` document reloads cleanly via `file.open` in a fresh `HeadlessHost` with the same page count.

---

### M3 — Replace heuristics with a schema (M · 4–6 days)

**Objective:** a new publication either compiles correctly or fails loudly; it never silently maps to the wrong column.

**State:** slice A landed (2026-12-13, branch `feat/pubgen-headless-compiler`): the schema and the resolver exist in `pubgen-core` and are tested, so a mapping can no longer fall back to an index. The half that `ui-egui` owns — generation honouring the mapping — is deliberately untouched: `pages/generate.rs` is one of the files the §11 fork decides, and editing it now would either be thrown away or would have to be redone.

**Work**
- W3.1 *(partial: schema + resolver landed; `CatalogCols::resolve` untouched)* Add an explicit catalog mapping to the project schema: `catalog: { kind, number, title, file, template, title_en, file_en, note }` per workbook, stored in `.pubgen` and honoured by generation. Remove the alias defaults `file=3, template=4, title_en=5, file_en=6` and sentinel `999` from `CatalogCols::resolve` (`pages/generate.rs`).
- ✅ W3.2 *(landed in `pubgen-compile`)* Cover templates resolve against `CANONICAL_TEMPLATES` by style index or canonical stem; an unrecognized `template`/`cover_style` setting emits `template.unknown` naming the card and falls back to a plain title page instead of silently picking style 0 (`unknown_cover_template_reports_template_unknown_diagnostic`).
- ✅ W3.3 *(landed)* Single implementation of note-keyword matching: `designcraft_engine::cmd::preflight_pubgen::matches_note_keyword` (L5) is now public and is the sole implementation; `pubgen_core::excel::matches_table_note_keyword` and `pubgen_core::translation_units::is_table_note_row` both delegate to it, preserving `cargo xtask layers` with no new crate.
- ✅ W3.4 *(landed as an import command, because the container cannot migrate itself)* `pubgen-cli catalog <project.pubgen> --catalog <FILE.csv> [--write] [--json]` (commit `c377cd82b`): derives the mapping with `CatalogMapping::from_headers`, fills `kind`/`number`/`title` from the header names the legacy GUI read by position, prints the mapping, and warns about every role the header row does not name. With `--write` it stores the mapping in `pubgen.json`, but only after measuring the rewrite against the original: **a rewrite that would drop entries `save_pubgen` does not model is refused** unless `--force` is passed — the BRS sample's `md/` mirror of `text/` is dropped by the writer, which the new integration test found, and the report lists what went either way. *Open:* nothing consumes the mapping yet; that is the generation half, which §11 decides.
- ✅ W3.5 *(landed)* End-to-end tests in `crates/pubgen-compile/tests/it/main.rs` prove a reordered catalog with explicit `CatalogMapping` yields identical `pages` and `textHash` (`reordered_catalog_with_explicit_mapping_yields_identical_pages_and_text_hash`), and a missing required role surfaces `catalog.missingColumn` in `CompileReport.diagnostics` and blocks PDF export (`missing_catalog_role_surfaces_catalog_missing_column_in_compile_report`).

**Acceptance**
- [x] A3.1 A test compiles with catalog columns shuffled and an explicit mapping → identical page count and text hash. *Evidence:* `reordered_catalog_with_explicit_mapping_yields_identical_pages_and_text_hash` in `crates/pubgen-compile/tests/it/main.rs`.
- [x] A3.2 Removing one role from the mapping fails with `catalog.missingColumn` naming the sheet and role (assert on the diagnostic code, not prose). *Evidence:* resolver-level tests in `crates/pubgen-core/tests/it/main.rs` plus end-to-end `missing_catalog_role_surfaces_catalog_missing_column_in_compile_report` in `crates/pubgen-compile/tests/it/main.rs` asserting `CATALOG_MISSING_COLUMN` in `CompileReport.diagnostics`, `outputs.pdf == None`, and `status == "failed"`.
- [~] A3.3 `grep`-style test (or clippy `disallowed` lint) proves no sentinel `999` or index-default catalog resolution remains in the generation path. *Progress:* all 7 `effective_col(999, ..., 999)` sites in `pages/generate.rs` and `pages/narrative.rs` have been replaced with `csv::optional_col(...) -> Option<usize>` (0 `999` sentinels remain); the 4 legacy required columns (`file=3, template=4, title_en=5, file_en=6`) stay in `effective_col` until the legacy Excel panel is retired.
- [x] A3.4 One function owns note-keyword matching; a table-driven test asserts engine preflight and the Excel path agree for the full keyword set. *Evidence:* `engine_preflight_and_excel_share_one_note_keyword_matcher` in `crates/pubgen-core/tests/it/main.rs` verifies `designcraft_engine::cmd::preflight_pubgen::matches_note_keyword` and `pubgen_core::excel::matches_table_note_keyword` across 12 positive/negative cases.
- [~] A3.5 Old projects migrate, save the explicit mapping, and compile to the same baseline. *Evidence:* `catalog_derives_the_mapping_writes_it_and_keeps_every_entry`, `catalog_write_refuses_to_drop_entries_the_writer_does_not_model` and `catalog_without_write_leaves_the_container_untouched` in `apps/pubgen-cli/tests/it/main.rs` prove the mapping is derived from the real BRS catalog (`kind <- type`, `file <- file`), written into the container, and that the run names the four required roles a monoglot catalog lacks (`template`, `title_en`, `file_en`, `note`). *Open:* "compile to the same baseline" needs the generation half.

---

### M4 — Trust loop (S–M · 3–5 days)

**Objective:** the build never reports success for a half-built publication.

**State:** partly landed (2026-12-13, branch `feat/pubgen-headless-compiler`). `cargo xtask pubgen-lints` exists and gates `cargo xtask ci` (W4.2); `crates/pubgen-compile` is at 0 `let _ =` / 0 `.unwrap_or_default()`, so its budget is zero. Every finding now carries a stable `code` and, when it is about one card, that card's id — the report is a contract a script can act on (W4.3 groundwork). Four fault-injection tests plus one end-to-end exit-code test exist. W4.1's UI half improved after `9b6d04e4d` removed 4 unused helpers and the workspace guard/save fixes removed 5 swallowed `app.run` results: `crates/ui-egui/src/panels/pubgen` is now at 361 `let _ =` / 87 `.unwrap_or_default()` (budget 362/87); the remaining sites live in the legacy Excel/manifest pipeline (`pages/generate.rs`, `compile/job.rs`, etc.), whose retirement belongs in a separate deprecation/test-cut PR per AGENTS rules 8 & 32.

**Work**
- W4.1 *(partial: `pubgen-compile` at 0/0; `ui-egui` at 362/87 under 362/87 budget)* Remove `let _ =` from the generation path (`pages/`, `compile/`, `covers/`, `toc/`, `tables/`, `pubgen-compile`): propagate or convert to a diagnostic. Target 0 unannotated; a short allow-list with a reason is acceptable for truly irrelevant calls (repaint, teardown).
- W4.2 *(landed in c74bbb9e8)* Add `cargo xtask pubgen-lints`: counts `let _ =` and `unwrap_or_default` on Result in the generation modules and fails above the allow-list. (xtask change, not a workflow change.)
- W4.3 *(landed)* Fault injection tests: missing asset, unreadable CSV, overset table, missing RTF → each produces a named diagnostic and exit 2 (or a documented warning for overset). *As built:* missing asset and missing RTF are `input.missing` (the project cannot supply its own content: the report is written, the document is saved, no PDF is handed out); an empty CSV is `card.failed` (reported, build continues); `overset` is not injectable through the executor — spaces autoflow, so overset only comes from the GUI's fixed page recipes, and it is covered by the preflight gate on the real BRS sample instead.
- W4.4 *(landed)* Report/UX parity: `compile_workspace_with_diagnostics` (`workspace/compile_modals.rs`) returns the `pubgen-compile` diagnostics alongside the summary, and `start_compile_job` logs every diagnostic with its `[code] [card] (stage) message` to `execution_log` and surfaces error/blocking diagnostics (`input.missing`, `cover.plain`, `card.failed`) in `status_message` and `CompileProgressState.error_msg`.

**Acceptance**
- [~] A4.1 `cargo xtask pubgen-lints` reports 0 violations outside the documented allow-list. *Evidence:* 0/0 for `crates/pubgen-compile` (budget zero, so its failure path is real); `crates/ui-egui/src/panels/pubgen` dropped to 362/87 (448 sites total across 63 files checked, budget 362/87) after `9b6d04e4d` and workspace `compile_modals.rs`/`panels.rs` error propagation.
- [x] A4.2 Four fault-injection tests exist; each asserts the diagnostic code and the card id, and exits non-zero. *Evidence:* `crates/pubgen-compile/tests/it/main.rs` — `a_missing_asset_is_named_and_writes_no_pdf`, `a_missing_narrative_is_named_and_writes_no_pdf`, `an_empty_table_csv_is_reported_and_the_build_continues`, `an_unsupported_chart_is_reported_by_code_and_card`; `apps/pubgen-cli/tests/it/main.rs` — `a_build_missing_its_asset_exits_2_and_writes_no_pdf` (real binary, exit 2, `outputs.pdf` null, `errors` says the export was skipped).
- [x] A4.3 A build with an unreadable asset does not write a PDF (assert the output directory is unchanged). *Evidence:* the same two tests assert `report.outputs.pdf` is `None` and count zero `.pdf` files in the export directory, while the `.designcraft` document is still written so the fault can be inspected.

---

### M5 — Reach: i18n, accessibility, multi-channel (M–L · 6–10 days)

**Objective:** the generator is usable outside one language region, by keyboard and screen reader, and ships more than PDF.

**State:** the multi-channel half landed (W5.3, W5.4), the i18n sweep is done (W5.1), the docs sweep landed (W5.5) and accessibility (W5.2) landed (its keyboard-only script is A5.2's evidence) on `feat/pubgen-headless-compiler`. The channels reuse the compiler's own chapter mapping, so they follow M1: they are honest about what the headless executor draws, not page-identical to the GUI pipeline.

**Work**
- ✅ W5.1 *(done, with a data allow-list)* Route every pubgen string through `i18n::tr` with English keys; delete ad-hoc `lang.starts_with("id")` branches. Every user-visible string in `crates/ui-egui/src/panels/pubgen/**` is now a `crate::i18n::tr(lang, "<English>")` call: 875 distinct key literals are in use and all 1119 rows of `crates/ui-egui/src/i18n/id.rs` cover them (0 keys missing, 0 duplicate keys), and the 7 `lang.starts_with("id")` branches went in `e79e6fdd3`. Literals that stay English are data or formatting, not UI text: id/salt strings, example paths and e-mail addresses, model ids, URLs, format fragments (`{:.0} pt`, `{label}: {val}mm`, `   page {pg}`), paper names (`A4 (210 x 297 mm)`) and `"Kategori"` as document content. Four widget strings used `\u{…}`/`\u{✓}` escapes that did not match their catalog rows, so they now carry the literal characters.
- ✅ W5.2 *(done)* Accessibility per `standards/accessibility.md`: role, translated name starting with the visible label, state and editability now come from `widget_info` on every pubgen control that opened without them — the Language Mode toggle (`selected`, so its state is spoken), the add-on card banner (`Add-on preview: {name}`), workbook sheet tabs (`Sheet: {name}`, selected) and the `+` sheet button, the cover-style and header/footer preview eyes (named, and the cover eye is hover-only so it is not a dead Tab stop), the e-mail link (`Role::Link`) and the compile progress bar (`{n}/{total} pages`). Keyboard: the Orchestrator's Generate button is reachable as `pubgen.compileProject` (Ctrl+Shift+B) with no manifest path — a `.pubgen` path is no longer fed to the manifest reader, and an open workspace takes the request (`compile_open_workspace`) — and the Compilation Safety Guard takes focus on its first frame, cycles its three actions with Tab/Shift+Tab/arrows, draws a focus rim and announces itself once per opening. Live region: compile start, compile finish (once, not every frame), compile failure (assertive) and guard opening go through `craft_ui_widgets::runtime::access::announce`. The keyboard-only script (A5.2) opens a package, types into a Document Settings field (12 Shift+Tabs reach **Publishing Agency**, and the typed marker is in the saved package's `metadata.json`), and compiles and publishes without a mouse.
- W5.3 *(done)* EPUB from the card model: `pubgen-cli build --epub` → `file.exportEpub` with `split: {style: "Heading 1"}`, `identifier: urn:pubgen:<stem>`, the document language from the publication metadata, and the engine's warnings surfaced. The compiler now defines `Heading 1`/`Heading 2` at `file.new`, because `toc.generate` collects only styles the document already has and the EPUB split needs the style to exist even when no narrative heading uses it. Cover *art* is not built (M1 W1.2 draws a plain title page), so the EPUB carries the same title page as the PDF.
- W5.4 *(done, narrower than written)* HTML export (`--html`) through `file.exportHtml`. The premise was wrong: the engine writes **one self-contained page** (styles inline, images embedded), not one file per chapter plus an index — see A5.4.
- ✅ W5.5 Docs: `README-PUBGEN.md` shows the one-command build (`build` plus the `--epub`/`--html` pass) and the limits table states the gaps; `docs/pubgen-guide.md` §10 now has a **`### Headless build with pubgen-cli build`** subsection — the command, every flag, the exit codes (`0`/`1`/`2` and when a `2` still writes files), the report fields and the `created`-stamp reproducibility caveat — beside the existing two-paths note; `WHATS-NEW.md` gained the "Unreleased — headless compiler" section. Remaining doc debt is not on this milestone: the guide's §10 note still describes the panel's compile path as the default, which the §11 fork decides.

**Acceptance**
- [x] A5.1 A source scan finds no hardcoded Indonesian UI string in `panels/pubgen/**` outside translation keys (allow-list only for data, e.g. BPS field names). *Evidence:* a word-list scan of the non-test bodies of every `crates/ui-egui/src/panels/pubgen/**/*.rs` (`Profil`, `Halaman`, `Ukuran`, `Terapkan`, `Simpan`, `Batal`, … 50 words) reports 0 lines that carry Indonesian text without a `tr` call. The earlier scan was case-sensitive and missed two uppercase-first leftovers, both fixed now: the compile progress bar (`format!("{}/{} halaman")` → `"{n}/{total} pages"`) and the PDF export error (`"Ekspor PDF gagal: {e}"` → `"PDF export failed: {error}"`) in `workspace/compile_modals.rs`. A case-insensitive rescan leaves only the data/format allow-list named in W5.1 above plus document *content*: `locale.rs` bilingual print strings (`Daftar Isi` …), workbook column/note defaults (`Kolom {n}`, `Sumber`), the `Tanpa sumber` sentinel, sample card text, cover text slots, slot id stems and the Indonesian/English keyword matchers in `toc/engine.rs` and `pages/generate.rs`. The `tr` keys and catalog rows match: 886 distinct `tr` key literals cover the 1128 rows of `crates/ui-egui/src/i18n/id.rs`, and `cargo test -p designcraft-ui-egui --features pubgen --lib i18n` passes 22 tests, including the duplicate-key and placeholder guards.
- [x] A5.2 The accessibility checklist in the PR covers every card panel; a keyboard-only script (control channel) opens, edits and compiles without a mouse. *Evidence:* `scripts/pubgen-keyboard-only.ps1` (the notebook script `plan/pubgen/a11y/keyboard_only.ps1`, copied byte-identical) drives the live `designcraft --control 7981` window over the control channel with keys and no pointer input — 7/7 checks on a fresh run: `ui.inspect` answers; the binary carries the generator (`pubgen.listAddons`); `ui.key Ctrl+2` brings the Orchestrator forward; `pubgen.openProject` loads the package; **12 × Shift+Tab then typing** lands a marker in Publishing Agency — proven by unpacking the saved `.pubgen` and finding it in `metadata.json`; `Ctrl+Shift+B` generates the publication (`pages 1 → 41`, the guard answered by Enter); and `pubgen.compileProject {publish: true}` with Tab+Enter on the guard writes `outputs/KECAMATAN_KARAWANG_TIMUR.pdf`. The run also proved the guard's Tab/Enter handling needed the key consumed (egui's own Tab order was moving focus back into the panel behind the modal), which the code now does.
- [x] A5.3 `--epub` output opens as a valid EPUB (mimetype first, one TOC entry per chapter card, no absolute paths) and contains the same chapter titles as the PDF. *Evidence:* DUAL_LANG build — first three members `mimetype`, `META-INF/container.xml`, `OEBPS/content.opf`; `mimetype` stored uncompressed as `application/epub+zip`; `OEBPS/nav.xhtml` has one entry per chapter card (`content5.xhtml#s9 Bab 01 Geografi`, `content6.xhtml#s13 Bab 02 Pemerintahan`, `content7.xhtml#s18 Bab 03 Kependudukan`, `content8.xhtml#s23 Bab 04 Sosial`) matching the four `chapters` titles in the same build's report; no `src`/`href` in the package is a drive-absolute or `file://` path (0 found).
- [~] A5.4 *(premise corrected)* `--html` writes one self-contained page — the engine's `file.exportHtml` has no per-chapter option — so the acceptance becomes "no external references and the chapter titles are present". *Evidence:* DUAL_LANG HTML is 89,504 bytes with zero `src`/`href` values that are not `#` fragments or `data:` URIs. One file per chapter in HTML would need a new engine command, which is out of M5's scope.

---

## 6. Traceability

| Review finding | Milestone | Acceptance |
|---|---|---|
| 1. No headless generator | M1 | A1.1, A1.2, A1.4 |
| 2. Thin print contract | M2 | A2.1–A2.5 |
| 3. Logic trapped in the UI | M1 (W1.2, W1.6) | A1.5 |
| 4. Magic-number heuristics | M3 | A3.1–A3.5 |
| 5. Silent error swallowing | M4 | A4.1–A4.3 |
| 6. i18n and accessibility debt | M5 | A5.1, A5.2 |
| 7. Distribution and marketplace trust | M5 (partial: docs, reach) + separate decision | A5.3, A5.4 |
| 8. Long-document layout gaps | not in this plan (upstream `docs/gaps.md`) | — |

---

## 7. Sequencing and PR slicing

One concern per PR; each PR lists what ran and what did not.

| # | PR | Depends on | Checks |
|---|---|---|---|
| 1 | CI job for pubgen tests (workflow-only PR) | — | CI green |
| 2 | Baseline fixture + guide honesty note | 1 | `cargo test -p pubgen-core` |
| 3 | New `pubgen-compile` crate with `CompileHost` + headless host, no logic moved yet | 2 | `cargo xtask layers`, clippy |
| 4 | Move tables + narrative page generation into the crate | 3 | IT on `brs-mini` |
| 5 | Move covers, dividers, TOC, page numbering, header/footer | 4 | A1.2 baseline |
| 6 | Move charts/maps/images | 5 | chart fixture test |
| 7 | `pubgen-cli build` + report + exit codes | 4 | A1.1, A1.3 |
| 8 | UI calls the compiler; delete duplicated code | 5, 7 | A1.5 |
| 9 | Export parameters, preflight gate, golden PDF | 7 | A2.1–A2.5 |
| 10 | Catalog mapping schema + migration | 7 | A3.1–A3.5 |
| 11 | `let _ =` cleanup + `xtask pubgen-lints` | 8 | A4.1–A4.3 |
| 12 | i18n sweep | 8 | A5.1 |
| 13 | Accessibility pass | 12 | A5.2 |
| 14 | EPUB/HTML export | 9 | A5.3, A5.4 |

Critical path: 3 → 4 → 5 → 7 → 9. PRs 10–14 can proceed in parallel with 8–9 once 7 lands.

**Landed on `feat/pubgen-headless-compiler`:** PR 1, PR 2, and a combined PR 3+7 (`5ab3e597a`) plus the removable half of PR 8 (`d3f0de6f4`, the stub compiler deleted); PR 9 (`e8030e159`, print contract and golden PDF), PR 10 (`c1f720739`, catalog schema), PR 11 (`c74bbb9e8` + `519aa3817`, lints and its written-reason opt-out), PR 12 (`f901618c9`, i18n sweep) and PR 13 (`1e05da479`, accessibility pass with `scripts/pubgen-keyboard-only.ps1` as A5.2's evidence), and PR 14's channels (`fb303d5be`, EPUB and HTML). PRs 4–6 — the actual move of the ~800-site pipeline — were replaced by a new container-driven executor, which is the fork in §11. Nothing is pushed; no PR is open.

## 8. Risks

| Risk | Impact | Mitigation |
|---|---|---|
| Moving generation breaks layout subtly | silences the whole plan | baseline fixtures from M0 decide; the move keeps behaviour and the golden test fails on drift |
| UI and headless drift into two implementations | the original bug returns | A1.5 (identical output) and deletion of the moved copies in PR 8 |
| PDF bytes not reproducible (font subset ids, timestamps) | A2.3 fails | `created` fixed; if still unstable, compare text hash + metadata and document why |
| Refactor stalls mid-way | no half-migrated state | each PR compiles and passes tests on its own; no long-lived branch |
| Windows-only CI hides portability problems | headless promise unproven | M0 adds a Linux job before M1 starts |
| Samples (6.6 MB + 9.2 MB) keep growing in git | repo bloat | decide in M0 whether to move them to a pinned corpus; separate PR |
| Scope creep toward InDesign parity | the generator never ships | non-goals below; gap work stays in upstream `docs/gaps.md` |

## 9. Non-goals

- InDesign feature parity (autoflow #165, trapping, hyphenation languages) — upstream roadmap.
- INDD round-trip measurement.
- New desktop platforms or a web build of the compiler UI.
- Marketplace monetization, signing, or payment.
- Redesigning publication templates or adding chart types.

## 10. Definition of done (every milestone)

- [ ] `cargo test -p <changed crates>` passes; new behaviour has a test that fails without it.
- [ ] `cargo clippy -p <changed crates> --all-targets -- -D warnings`, `cargo fmt --all -- --check`.
- [ ] `cargo xtask layers` (and `assets`/`parity` when affected) pass.
- [ ] Docs updated: `docs/pubgen-guide.md`, `README-PUBGEN.md`, `WHATS-NEW.md` where user-visible.
- [ ] `ROADMAP-PGS.md` entry written for the change.
- [ ] The PR states what ran and what did not.

---

## 11. Decision needed: which generator stays canonical

M1 delivered a headless compiler that works, but not the one this plan described. There are now two generators:

| | GUI pipeline (`crates/ui-egui/src/panels/pubgen/`) | `pubgen-compile` executor |
|---|---|---|
| Produces cover art, charts, maps, preset page recipes | yes | no (one warning diagnostic each) |
| BRS pages | 36 | 27 |
| DUAL_LANG pages | 55 / 54 | 41 |
| Runs without a window | no | yes |
| Call sites to re-point | ~800 non-test `app.*` sites | n/a |

Two ways forward; W1.2/W1.6 stay blocked until one is chosen.

**Path A — port the GUI pipeline (the plan as written).** Rewrite the ~800 sites against `&mut dyn CompileHost`. Output becomes page-identical (A1.2, A1.5). Cost: the plan's 8–12 days, and every ported recipe moves further from the engine's command surface, so the next UI change drifts again.

**Path B — make the executor canonical (recommended).** Close the gap from the engine side instead of the UI side:
1. Give the engine the two commands the executor is missing: a chart command that draws `ChartData` (archetype, categories, series) and a cover-art command taking the cover card's settings. Both are drawn by `ui-egui` today and are the only real reasons the headless output differs in kind.
2. Re-point the GUI at those commands, so `generate_from_workspace` and the CLI produce the same pages by construction (W1.6 becomes small).
3. Delete the duplicated recipes (PR 8) and re-baseline `baseline.json` once, with the change documented.

Path B removes review finding 3 (generation logic trapped in the UI) at the root instead of copying it, and it answers the "no chart command" limit permanently. It is more work in `crates/engine` and less in `pubgen-compile`, and it needs its own RFC-sized review because new engine commands are a public surface.

- **2026-12-14 (Path B selected & wired):** `pubgen-compile` now draws cover art via `template.page.apply` (`crates/pubgen-compile/src/cover.rs`), chart titles (`place_chart_title`), bilingual image captions (`place_image_caption`), `table_style` (`BRS6` for `bps_brs`), and sheet-backed charts with `card.settings` (`draw_sheet_for_card`). In `crates/ui-egui`, `DesignApp` implements `pubgen_compile::CompileHost` and `generate_from_workspace` (`workspace/compile_modals.rs`) now calls `pubgen_compile::execute_project` directly through `workspace_to_opened_project` (dropping 4 unused legacy helpers; `ui-egui` `pubgen-lints` dropped 372/101 → 366/85). Legacy `pages/generate.rs`, `excel/`, and `compile/job.rs` remain for the legacy Excel panel and older workspace tests that still assert legacy page counts/TOC pairing.

**Path C — ship both for one release.** Keep the GUI as the full build and document `pubgen-cli build` as "structure and text only, no charts". Cheapest, but it breaks this plan's one-metric statement, and S5/S6 with it. Only acceptable if A1.1 is relaxed to allow chart cards to be absent.

## 12. Progress log

Branch `feat/pubgen-headless-compiler`, based on `pgs-dev` `c1187afe9`. Not pushed.

| Commit | What it holds |
|---|---|
| `e97640e0b` | M0: `.github/workflows/pubgen.yml`, `crates/pubgen-core/tests/it/fixtures/baseline.json` + `tests/it/main.rs`, doc honesty notes, `future-plan.md`/`future_plan.md` merged, `ROADMAP-PGS.md` entry |
| `5ab3e597a` | M1: `crates/pubgen-compile` (host, stage, executor, build), `pubgen-cli build` + report + exit rules, re-pointed docs (18 files, +1094/−69) |
| `d3f0de6f4` | `PublicationCompiler` stub deleted (W1.4 by deletion), DUAL_LANG integration test (A1.6) |
| `cf8601d50` | this plan updated with the M0/M1 state, the §11 fork and the §12 log |
| `e8030e159` | M2: `PrintOptions` + PDF/X/bleed/marks contract in `build_project`, located preflight findings, `--strict`/exit 2 CLI flags, `brs-mini` golden fixture (`expected.json` + `expected.pdf`), CLI integration tests |
| `53d50f4fe` | M2 docs: README limits, guide §10, this plan's M2 state and the A2.4 premise correction |
| `c74bbb9e8` | M4 W4.2: `cargo xtask pubgen-lints`, a budget for swallowed results in the generation path, wired into `cargo xtask ci` |
| `c1f720739` | M3 slice A: `pubgen-core::catalog` (roles, mapping, resolver, `catalog.missingColumn`), `ProjectManifest.catalog`, seven resolver/migration tests |
| `55a3ac17b` | M4 W4.3: coded findings (`input.missing`, `card.failed`, `engine.chart`, `cover.plain`), `blocks_export()`, no PDF for an incomplete publication, four fault tests + one end-to-end CLI test |
| `0231d262f` | M3/M4 docs: plan state, README row, guide note, `ROADMAP-PGS.md` entry |
| `fb303d5be` | M5 W5.3/W5.4: `--epub`/`--html` channels, `Heading 1`/`Heading 2` defined at `file.new`, `OutputArtifacts.epub`/`.html`, two channel tests |
| `d6612a253` | plan bookkeeping only (W5.5 partial, W1.2 chart note) |
| `4c318c28f` | W1.2 charts: `chart.rs` draws a payload-backed chart card (`ChartData` → `ChartSpec`, `compute_layout` + `emit_chart`), `CompileHost::session_mut()`, codes `input.missing`/`engine.chart`/`card.failed` |
| `911e3489c` | W1.2 charts: sheet-backed chart cards drawn through `parse_chart_spec`/`extract_chart_data`; BRS diagnostics 1 → 0 |
| `c4c1d5da4` | M2/M3 docs: the resolution-floor proof, the severity fact, the W3.3/W3.4/A3.5 premise corrections |
| `f21197d4e` | W5.5: the guide gains its headless build subsection |
| `c377cd82b` | M3 W3.4: `pubgen-cli catalog` imports the mapping from the catalog CSV, refuses a lossy rewrite without `--force`, three integration tests |
| `91378a881` | M2 proof: `the_print_floor_reports_a_low_resolution_image_the_digital_profile_accepts` — a 200 dpi image warns under the print floor and not under `--digital`, both builds write their PDF |
| `ef3d61ec2` | W1.2 charts in CMYK: `ensure_swatch` creates a CMYK swatch in a print document (`to_cmyk`), unit + integration test; BRS warnings 17 → 3, `validate-pdf` clean |
| `519aa3817` | M4 W4.2: `pubgen-lints` lets a line opt out with a written reason (`// pubgen-lints: allow`) instead of raising a budget |
| `cc0e70d89` | docs: the catalog import, the lossy container rewrite it found, and the lints exception |
| `a5020be50` | W1.2 maps: `stage_geojson` points a payload's `map_geojson_id` at the staged copy, so a map card draws from the GeoJSON the project carries; no map data ships in the repository |
| `9b6d04e4d` | Path B (§11) + W1.6 workspace wiring: `pubgen-compile` cover art via `template.page.apply` (`cover.rs`), `draw_sheet_for_card`/`extract_direct_data`, `place_chart_title`, `place_image_caption`, `table_style` (`BRS6`), `DesignApp: CompileHost`, `generate_from_workspace` → `pubgen_compile::execute_project`, `brs-mini/expected.pdf` re-baselined |
| `e79e6fdd3` | W4.4 UI diagnostic parity (`compile_workspace_with_diagnostics` + coded `execution_log`/`status_message`), multi-series `chart_series_2_*`/`chart_series_3_*` in `pubgen-compile`, W5.1 removal of all 7 `lang.starts_with("id")` branches in `workspace/home.rs` |
| `614761a23` | M3 W3.3/A3.4 single note-keyword matcher (`designcraft_engine::cmd::preflight_pubgen::matches_note_keyword` + 12-case test) and A3.3 removal of all 7 `effective_col(999, ..., 999)` sentinels via `csv::optional_col` |
| `b4ee9d52b` | A1.5 GUI/headless parity test (`gui_workspace_and_headless_compiler_produce_matching_pages_and_stories`), W4.4 coded diagnostic test, and W5.1 `compile_modals.rs` English `i18n::tr` keys |
| `a26106e4b` | W5.1 `workspace/panels.rs` English `i18n::tr` keys and W5.2 `widget_info` labels on profile cards, recent-document rows, and translation progress button |
| `f19fb13cb` | W5.1 `workspace/card_modal.rs` English `i18n::tr` keys and W5.2 `widget_info` label on icon-only Close button |
| `ff9013f97` | M2 W2.5/A2.5: deterministic `CompileReport.textHash` (`compute_text_hash`), `brs-mini/expected.json` `textHash`, and `.designcraft` reload verification via `file.open` |
| `f901618c9` | M5 W5.1/A5.1: every pubgen panel string through English `i18n::tr` keys (875 keys), the seven `lang.starts_with("id")` branches gone, id catalog rows for each new key, and the data/format allow-list written down |
| `1e05da479` | M5 W5.2/A5.2: `widget_info` on the controls that opened bare (Language Mode toggle, add-on banner, sheet tabs and `+` sheet, preview eyes, e-mail link, progress bar); keyboard Generate (`pubgen.compileProject` with no manifest path → `compile_open_workspace`); the guard takes focus, cycles its actions with Tab/Shift+Tab/arrows (consuming those keys), draws a focus rim and announces once per opening; live-region compile start/finish/failure; the W5.1 rescan fix (`{n}/{total} pages`, `PDF export failed: {error}`) and the keyboard-only script `scripts/pubgen-keyboard-only.ps1` |

Verified on that branch (2026-12-14, latest run after `9b6d04e4d` Path B): `cargo xtask layers` OK (28 crates, `designcraft-ui-egui` L6 ← `pubgen-compile`); `cargo xtask pubgen-lints` OK (63 files, 451 sites: `pubgen-compile` 0/0, `ui-egui` 366/85); `cargo clippy -p pubgen-compile -p pubgen-core -p pubgen-cli --all-targets -- -D warnings` clean; `cargo test -p pubgen-compile` 2 unit + 23 integration pass (including re-baselined `brs-mini/expected.pdf`); `cargo test -p pubgen-cli` 8 + 3 + 9 integration pass; `cargo test -p pubgen-core` 164 unit + 8/10 integration pass (2 baseline tests fail only because gitignored `plan/pubgen/samples/brs/output.designcraft` is absent in this checkout); `cargo test -p designcraft-ui-egui --features pubgen --lib test_generate_from_workspace_` 4/4 pass. Earlier runs on that branch (2026-12-13, latest run after the M5 channels): `cargo test -p pubgen-core` 163 lib + 10 integration pass; `cargo test -p pubgen-compile` 2 + 16 integration pass; `cargo test -p pubgen-cli` 8 + 3 + 5 integration pass; `cargo clippy -p pubgen-core -p pubgen-compile -p pubgen-cli --all-targets -- -D warnings` clean; `cargo fmt -p pubgen-compile -p pubgen-cli` clean; `cargo xtask layers` OK, 28 crates; `cargo xtask pubgen-lints` 61 files, 473 sites, no tree over budget (ui-egui 372/101, pubgen-compile 0/0). Run by hand on the DUAL_LANG sample: EPUB member order and `nav.xhtml` entries per chapter card, no absolute paths, HTML with zero external references. Earlier in the same day: `cargo test -p pubgen-core` 163 lib + 3 integration pass; `cargo test -p pubgen-compile` 2 + 10 integration pass (golden fixture, reproducibility, PDF/X-4, boxes, digital floor, samples); `cargo test -p pubgen-cli` 8 + 3 + 4 integration pass (exit codes, `--strict`, unknown option); `cargo clippy -p pubgen-core -p pubgen-compile -p pubgen-cli --all-targets -- -D warnings` clean; `cargo fmt` clean for the two new/changed crates; `cargo xtask layers` OK, 28 crates, `pubgen-compile L6 <- doc, engine, pubgen-core, pdf (dev)`. Run by hand: `designcraft-cli validate-pdf` on the X4 and X1a builds, and three BRS builds comparing boxes and sizes. Not run: the CI workflows (no push), any Linux build, an EPUB reader that opens the file end to end (only the container, the nav and the paths were checked by hand), and, until `91378a881`, no run had made the 150 ppi digital floor bite (now proven by a built-in 200 dpi PNG; measured `effective 200 ppi (< 300)` on print, silent on digital). Re-run 2026-12-14 after the CMYK chart change: `cargo test -p pubgen-core` 164 lib + 10 integration, `cargo test -p pubgen-compile` 2 + 21 integration, `cargo test -p pubgen-cli` 8 + 3 + 5, clippy clean for the three crates, `cargo test -p pubgen-compile --test it` 22 integration; `cargo xtask layers` OK (28 crates); `cargo fmt --all -- --check` still fails on **8 pre-existing drifted files** (21 sites: `crates/engine/src/cmd/header_footer.rs`, `crates/pubgen-core/src/{addons_market,container,translation_units}.rs`, `crates/ui-egui/src/panels/pubgen/{addons.rs,covers/render.rs,workspace/{card_modal,compile_modals,home}.rs}`), none touched by this branch, so `cargo xtask ci` stops at its first step; `designcraft-cli validate-pdf` on the CMYK BRS PDF returns `valid: true` with no issues and no warnings. Re-run again 2026-12-14 after the map staging: `cargo test -p pubgen-compile` 2 + 23 integration, `cargo clippy -p pubgen-compile -p pubgen-core -p pubgen-cli --all-targets -- -D warnings` clean, `cargo xtask layers` OK 28 crates, `cargo xtask pubgen-lints` 62 files / 473 sites with pubgen-compile at 0/0; the DUAL_LANG sample still builds 41 pages, 4 chapters and the same two diagnostics. Measured while doing it: `assets/pubgen/maps/` is gitignored and empty (`*.geojson` is ignored too), so `list_stock_map_charts()` is empty and the emitter's own map test skips itself (`skipping: no embedded GeoJSON maps`); a stock map id therefore cannot resolve in this checkout, and the only way a map card draws is a GeoJSON the container carries.

Verified on this branch (2026-12-15, after `1e05da479`): `cargo clippy -p designcraft-ui-egui --features pubgen --all-targets -- -D warnings` clean; `cargo test -p designcraft-ui-egui --features pubgen --lib i18n` 22 pass (1 ignored); `cargo test -p designcraft-ui-egui --features pubgen pubgen` 526 pass / 8 fail, and the same 8-9 tests fail on stashed HEAD (517/9), so they pre-date this work; `scripts/pubgen-keyboard-only.ps1` 7/7 on a fresh `designcraft --control 7981` (Ctrl+2, package open, 12x Shift+Tab + typing into Publishing Agency proven in the saved package's `metadata.json`, Ctrl+Shift+B pages 1 -> 41, publish writing `outputs/KECAMATAN_KARAWANG_TIMUR.pdf`). `cargo fmt` was not run in this checkout: rustfmt duplicated file bodies on this machine, so formatting follows the surrounding style by hand. Nothing is pushed.