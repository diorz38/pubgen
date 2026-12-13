# Publication Generator Roadmap — Mini Plan

**Date:** 2026-12-13
**Status:** In progress — M0 and the first M1 pass landed on `feat/pubgen-headless-compiler` (commits `e97640e0b`, `5ab3e597a`, `d3f0de6f4`); M1 W1.2/W1.3/W1.6 open, M2–M5 not started. Nothing is pushed.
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

**State:** W1.1/W1.4/W1.5 done; W1.2/W1.3 implemented as a *different* executor (see below); W1.6 open and blocked on the fork in §11. A1.3, A1.4, A1.6 met; A1.1, A1.2, A1.5 not met. `pubgen-compile` builds the BRS sample to 27 pages and DUAL_LANG to 41, against 36 and 55 in the GUI.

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
- W1.2 *(not done as written; this is the §11 fork)* Move the generation units, keeping behaviour: page pipeline (`pages/generate.rs`), RTF page emit (`page_utils.rs`), tables and notes, covers/inside/back, TOC generation, section/page numbering and header/footer application, charts/maps/images. Rewrite `&mut DesignApp` → `&mut dyn CompileHost`.
- W1.3 *(open, deviation)* Extend `PublicationOp`/`CommandPlan` until it can express a full workspace: front cover, inside cover, back cover, front matter, per-card header/footer scope, page numbering formats, table footer shading, chart data, notes; add `pubgen_compile::execute_plan(&mut dyn CompileHost, &CommandPlan)`.
- W1.4 *(done by deletion)* Replace `PublicationCompiler`'s stub body: compile an `OpenedProject` (`.pubgen` v3 container) — not a manifest — using the real plan; drop the hardcoded cover strings and the literal `"0.17.0"` (`env!("CARGO_PKG_VERSION")` for both versions, or read the engine crate version).
- W1.5 *(done, narrower flags)* `apps/pubgen-cli`: new `build <PROJECT.pubgen> [--out DIR] [--json] [--pdf-only] [--epub] [--strict]`, linking `pubgen-compile`. Keep `compile` (manifest) as a deprecated alias that prints a notice; keep the TCP runtime only for live-window preview, behind `--connect`. Shipped flags: `--out`/`--output-dir`, `--no-pdf`, `--no-document`, `--strict`, `--allow-preflight-errors`, `--json`, `--report`; `--epub`/`--pdf-only` are not wired yet (EPUB is M5 W5.3).
- W1.6 *(open)* `ui-egui`: delete the moved copies and call `pubgen_compile` from `generate_from_workspace` and the compile job, so there is one source of truth.

**Acceptance**
- [ ] A1.1 `pubgen-cli build "plan/pubgen/samples/brs/Perkembangan Nilai Tukar Petani.pubgen" --out target/it/brs --json` exits 0 **with the GUI binary renamed/absent** (test renames `pgs.exe` in a temp dir and runs the CLI).
- [ ] A1.2 The same command on the DUAL_LANG sample exits 0 and its report lists the same chapters and page count as `baseline.json` (exact equality; a mismatch is a failure, not a warning).
- [ ] A1.3 The JSON report deserializes into `pubgen_core::CompileReport` and carries `status`, `pages`, per-chapter pages, `outputs.pdf`, `elapsedMs`, and every diagnostic.
- [x] A1.4 `cargo tree -p pubgen-compile -i egui` is empty; `cargo xtask layers` passes. *(Done: with no `egui` anywhere in its tree the command exits 101 with "package ID specification `egui` did not match any packages"; the control `cargo tree -p designcraft-ui-egui -i egui` lists `egui v0.37.0 (storytold/egui rev 6efc3174)`. `cargo xtask layers` → OK: 28 crates, `pubgen-compile L6 ← doc, engine, pubgen-core`.)*
- [ ] A1.5 The UI compile produces a byte-identical PDF to the CLI compile of the same project (proves one implementation; if bytes cannot match, the test compares page count + extracted text and the difference is documented).
- [x] A1.6 `cargo test -p pubgen-compile` includes one integration test per sample, driven from `tests/it/main.rs`. *(Done: `builds_the_brs_sample` and `builds_the_dual_lang_sample`, plus a shared `assert_every_chart_card_is_reported` helper; 5 tests pass.)*

**Status after the first M1 pass (2026-12-13, branch `feat/pubgen-headless-compiler`)**

- W1.1, W1.5 done; W1.2/W1.3 implemented as `execute_project(&mut dyn CompileHost, &OpenedProject, &StagedProject)` — the plan's `execute_plan(&CommandPlan)` was **not** written, because `CommandPlan` cannot express `card_source` payloads (embedded narrative/table/chart/fragment), so the executor drives from the container. W1.3 stays open.
- A1.1 blocked by the sample's own preflight: the build runs with no GUI binary (it links `pubgen-compile` in-process) but exits **1**, because `preflight.pubgen` reports two `Overset text: 2 characters` errors — and the roadmap's one-metric statement says any preflight error is a non-zero exit.
- A1.2 and A1.5 **not met**: BRS 27 pages headless vs 36 in the GUI (`output.designcraft`), DUAL_LANG 41 vs 55/54. Cover art, chart cards and the preset page recipes still live in `crates/ui-egui/src/panels/pubgen/` (1291 `app.*` sites, ~800 outside tests).
- Chart and map cards are still not drawn — no engine command exists — so each one becomes a **warning diagnostic** naming the card; the report says `partial`, never `success` (AGENTS rule 15). A cover card carrying art/map settings likewise gets one diagnostic saying only its title page was drawn.
- A1.3 met in shape: the report carries `status`, `pages`, `chapters`, `outputs`, `elapsedMs`, `diagnostics`; `pubgen_compile::report_to_json` is what the CLI prints.
- A1.6 met: `tests/it/main.rs` has a synthetic 4-card fixture, the BRS sample and the DUAL_LANG sample; every chart/map card is asserted to appear in a diagnostic.
- W1.4 done by deletion: `PublicationCompiler` (`crates/pubgen-core/src/compiler.rs`) had no caller outside its own file and its export — it built a plan, executed only `file.new`, never wrote the paths it reported, and carried the hardcoded cover strings and the literal `"0.17.0"`. The file, its export and its test are gone; the CLI's mock runtime no longer echoes `"0.17.0"` either. `CommandPlan`/`workspace_compile` stay (they build and validate a plan the container path does not use yet).
- Remaining M1 work: W1.2's actual port (PRs 4–6: the ~800 non-test `app.*` sites in `crates/ui-egui/src/panels/pubgen/`) and W1.6 (call `pubgen_compile` from `generate_from_workspace` and the compile job, delete the copies). Neither can start until someone picks one side of the §11 fork: as long as the GUI recipes stay canonical, W1.6 would make the UI worse — and deleting them without porting them would delete cover art, charts and preset pages.

**Out of scope:** redesigning page look, new chart types, InDesign parity work.

---

### M2 — Contractual print output (M · 4–6 days)

**Objective:** the PDF a build produces is the print file, and a broken publication cannot pass as done.

**State:** partially landed inside M1's `build_project` — `file.exportPdf` already passes `standard: "x4"` and a fixed `created`, and `preflight.pubgen` already gates the build (`--strict` upgrades warnings to failure, `--allow-preflight-errors` downgrades). Still missing: `bleed`/`marks` and a `--standard` switch, the documented **exit code 2**, surfacing `file.exportPdf` `warnings`, golden fixtures, and `validate-pdf` in CI. No M2 work is claimed as done.

**Work**
- W2.1 Export through `file.exportPdf` with `{standard:"x4", bleed:true, marks:true, created:<fixed>, compressImages, tagged}`; expose `--standard x4|x1a|a2b|none` and `--no-marks`. Move the export decision into `pubgen-compile`, not the UI step.
- W2.2 Make `preflight.pubgen` a gate: run it inside the build; `Error` findings fail with exit code 2 and per-card diagnostics; `Warning` findings pass but are printed and included in the report. `--strict` also fails on warnings.
- W2.3 Enforce resolution: 300 ppi for print profiles, 150 ppi for digital, using the existing preflight rules; no new thresholds.
- W2.4 Surface `file.exportPdf` `warnings` (fonts, images) in the report instead of dropping them.
- W2.5 Golden fixtures: `crates/pubgen-compile/tests/it/fixtures/brs-mini/` (a 4–6 page reduced sample) with `expected.json` (pages, text hash, PDF metadata) and the generated `expected.pdf` committed.
- W2.6 *(planned)* `designcraft-cli validate-pdf` in CI for the produced artifact (add a thin wrapper test if invoking the CLI is awkward).

**Acceptance**
- [ ] A2.1 `designcraft-cli validate-pdf target/it/brs/publication.pdf` → `{"standard":"x4","valid":true}`.
- [ ] A2.2 The PDF has a TrimBox equal to the page size plus bleed box 3 mm larger (assert relation, not exact numbers: trim < bleed, difference ≈ configured bleed).
- [ ] A2.3 Two consecutive builds with the same inputs produce identical SHA-256.
- [ ] A2.4 A copy of the sample with an emptied `Sumber` note and a duplicated table number exits 2, and stdout/stderr name the card ids and the rule (test asserts the ids appear in the JSON report).
- [ ] A2.5 The golden fixture build matches `expected.json` on pages and text hash, and its PDF reloads in the engine without error.

---

### M3 — Replace heuristics with a schema (M · 4–6 days)

**Objective:** a new publication either compiles correctly or fails loudly; it never silently maps to the wrong column.

**State:** not started.

**Work**
- W3.1 Add an explicit catalog mapping to the project schema: `catalog: { kind, number, title, file, template, title_en, file_en, note }` per workbook, stored in `.pubgen` and honoured by generation. Remove the alias defaults `file=3, template=4, title_en=5, file_en=6` and sentinel `999` from `CatalogCols::resolve` (`pages/generate.rs`).
- W3.2 Template references by id/registry entry, not by alias rewriting (`resolve_template_path_spec`); unknown template → diagnostic.
- W3.3 Single implementation of note-keyword matching: move `matches_note_keyword` into `pubgen-core` and have both `preflight_pubgen.rs` and the Excel panel call it; delete the "keep in sync" comment.
- W3.4 Migration: when an old project (v1/v2 manifest or a v3 project without `catalog`) is opened, derive the mapping from the header aliases **once**, write it into the project, and record a migration warning. No silent guessing after that point.
- W3.5 Fuzz/property tests: a reordered catalog with explicit mapping yields identical output; a missing mapping yields `catalog.missingColumn` naming the sheet and the missing role.

**Acceptance**
- [ ] A3.1 A test compiles the BRS sample with columns shuffled and an explicit mapping → identical page count and text hash.
- [ ] A3.2 Removing one role from the mapping fails with `catalog.missingColumn` naming the sheet and role (assert on the diagnostic code, not prose).
- [ ] A3.3 `grep`-style test (or clippy `disallowed` lint) proves no sentinel `999` or index-default catalog resolution remains in the generation path.
- [ ] A3.4 One function owns note-keyword matching; a table-driven test asserts engine preflight and the Excel path agree for the full keyword set.
- [ ] A3.5 Old projects migrate on open, save the explicit mapping, and compile to the same baseline.

---

### M4 — Trust loop (S–M · 3–5 days)

**Objective:** the build never reports success for a half-built publication.

**State:** not started. M1 already keeps the rule in `pubgen-compile` (per-card faults become diagnostics; status is `partial` unless zero warnings) and `crates/pubgen-core/src/compiler.rs` — the file with most of the 460 `let _ =` sites — is deleted, but `cargo xtask pubgen-lints` and the fault-injection tests do not exist.

**Work**
- W4.1 Remove `let _ =` from the generation path (`pages/`, `compile/`, `covers/`, `toc/`, `tables/`, `pubgen-compile`): propagate or convert to a diagnostic. Target 0 unannotated; a short allow-list with a reason is acceptable for truly irrelevant calls (repaint, teardown).
- W4.2 Add `cargo xtask pubgen-lints`: counts `let _ =` and `unwrap_or_default` on Result in the generation modules and fails above the allow-list. (xtask change, not a workflow change.)
- W4.3 Fault injection tests: missing asset, unreadable CSV, overset table, missing RTF → each produces a named diagnostic and exit 2 (or a documented warning for overset).
- W4.4 Report/UX parity: the UI shows the same diagnostics the CLI prints — same codes, same card ids.

**Acceptance**
- [ ] A4.1 `cargo xtask pubgen-lints` reports 0 violations outside the documented allow-list.
- [ ] A4.2 Four fault-injection tests exist; each asserts the diagnostic code and the card id, and exits non-zero.
- [ ] A4.3 A build with an unreadable asset does not write a PDF (assert the output directory is unchanged).

---

### M5 — Reach: i18n, accessibility, multi-channel (M–L · 6–10 days)

**Objective:** the generator is usable outside one language region, by keyboard and screen reader, and ships more than PDF.

**State:** not started.

**Work**
- W5.1 Route every pubgen string through `i18n::tr` with English keys (64/64 panel files); delete ad-hoc `lang.starts_with("id")` branches.
- W5.2 Accessibility per `standards/accessibility.md`: role, translated name starting with the visible label, state, editability on every card control; focus moves with keyboard navigation; live-region announcements on step change.
- W5.3 EPUB from the card model: `pubgen-cli build --epub` → `file.exportEpub` with `split: {style: "Heading 1"}`, cover from the cover card, warnings surfaced (missing alt text, unembeddable fonts).
- W5.4 HTML export (`--html`) reusing the same chapter mapping.
- W5.5 Docs: `docs/pubgen-guide.md` gains a headless chapter; `README-PUBGEN.md` shows the one-command build; `WHATS-NEW.md` entry.

**Acceptance**
- [ ] A5.1 A source scan finds no hardcoded Indonesian UI string in `panels/pubgen/**` outside translation keys (allow-list only for data, e.g. BPS field names).
- [ ] A5.2 The accessibility checklist in the PR covers every card panel; a keyboard-only script (control channel) opens, edits and compiles without a mouse.
- [ ] A5.3 `--epub` output opens as a valid EPUB (mimetype first, one TOC entry per chapter card, no absolute paths) and contains the same chapter titles as the PDF.
- [ ] A5.4 `--html` output has one file per chapter card plus an index, no external references.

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

**Landed on `feat/pubgen-headless-compiler`:** PR 1, PR 2, and a combined PR 3+7 (`5ab3e597a`) plus the removable half of PR 8 (`d3f0de6f4`, the stub compiler deleted). PRs 4–6 — the actual move of the ~800-site pipeline — were replaced by a new container-driven executor, which is the fork in §11. Nothing is pushed; no PR is open.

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

**Path C — ship both for one release.** Keep the GUI as the full build and document `pubgen-cli build` as "structure and text only, no charts". Cheapest, but it breaks this plan's one-metric statement, and S5/S6 with it. Only acceptable if A1.1 is relaxed to allow chart cards to be absent.

## 12. Progress log

Branch `feat/pubgen-headless-compiler`, based on `pgs-dev` `c1187afe9`. Not pushed.

| Commit | What it holds |
|---|---|
| `e97640e0b` | M0: `.github/workflows/pubgen.yml`, `crates/pubgen-core/tests/it/fixtures/baseline.json` + `tests/it/main.rs`, doc honesty notes, `future-plan.md`/`future_plan.md` merged, `ROADMAP-PGS.md` entry |
| `5ab3e597a` | M1: `crates/pubgen-compile` (host, stage, executor, build), `pubgen-cli build` + report + exit rules, re-pointed docs (18 files, +1094/−69) |
| `d3f0de6f4` | `PublicationCompiler` stub deleted (W1.4 by deletion), DUAL_LANG integration test (A1.6) |

Verified on that branch (2026-12-13): `cargo test -p pubgen-core` 163 lib + 3 integration pass; `cargo test -p pubgen-compile --test it` 5 pass; `cargo clippy -p pubgen-core -p pubgen-compile -p pubgen-cli --all-targets -- -D warnings` clean; `cargo xtask layers` OK, 28 crates, `pubgen-compile L6 <- doc, engine, pubgen-core`. Not run: the CI workflows (no push), `validate-pdf` on the produced PDF, any Linux build.
