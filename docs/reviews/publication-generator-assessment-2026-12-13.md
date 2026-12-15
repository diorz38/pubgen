# Publication Generator Assessment — 2026-12-13

**Branch:** `pgs-dev` (`0.22.0-pgs.0.10.7`)
**Question:** is Publication Generator Studio a good *publication generator* — that is, can it turn source material into a production-ready publication repeatedly and reliably?
**Method:** static read of the generation path, engine/CLI plumbing, docs and samples; `cargo test -p pubgen-core` executed. No workspace build, no clippy run and no end-to-end PDF export were performed for this assessment (see [Evidence and limits](#evidence-and-limits)).

## Verdict

| Dimension | Rating | Note |
|---|---|---|
| Layout and composition fidelity | **Strong** | Sits on the full engine: real typesetting, threaded narrative frames, overset tables, PDF/X-4 validation, IDML in/out |
| Publication domain model | **Strong** | Cards, profiles, workbook → catalog → page pipeline; the user composes a *publication*, not a document |
| Publication-aware QA | **Strong** | Preflight checks dual-language parity, table/figure numbering, note lines, spine/bleed, ppi |
| Reproducible / automated generation | **Stub** | Generation lives in the UI; `pubgen-cli` drives the GUI over TCP; `PublicationCompiler` is dead code |
| Production print contract | **Weak** | Export passes only a path — no standard, bleed, marks or output intent; no full publication PDF in the repo |
| Multi-channel delivery | **Absent** | No EPUB/HTML wiring in pubgen; Windows x64 only |
| Extensibility | **Good** | Declarative `.pgsaddon` bundles, validated market client, layout rules as data |

**Summary.** The hard, unglamorous half is done: the engine, the publication abstraction, the domain checks and a fast test corpus. The missing half is plumbing discipline — the generator only runs inside a window, and the print file it produces is not contractual. Of the four things a great publication generator needs — layout fidelity, domain workflow, reproducible output, multi-channel delivery — PGS has the first two at a high level, the third as a stub, and the fourth not yet.

---

## Strengths

### 1. The foundation is a real composition engine, not a template filler
Underneath the pubgen layer sit ~105k lines of engine, ~36k of composition, ~13k of PDF with a PDF/X-4 validator, and IDML import/export. Output quality is therefore bounded by a real typesetter — kerned text, tables that can overset and be threaded (`execute_page_from_rtf`, `thread_overset_table` in `crates/ui-egui/src/panels/pubgen/pages/mod.rs`), per-card header/footer isolation — not by HTML boxes. Most tools in this niche substitute templates for composition; PGS does not have to.

### 2. The domain model is the product idea
`CardKind = Cover, Divider, Toc, Table, Narrative, Chart, MapChart, Image` (`crates/pubgen-core/src/workspace.rs:89`) plus `ProfileId = BpsBrs, BpsDda, GenericBook, GenericReport` (`crates/pubgen-core/src/profile.rs`) mean one card expands into templated page(s), a catalog sheet drives ordering and A02 metadata, and page numbering/headers/footers are per-card rather than per-document. That is the correct abstraction for a generator and the main reason the app is faster than InDesign for its target output.

### 3. Preflight is the moat
`crates/engine/src/cmd/preflight_pubgen.rs` (809 lines) plus `crates/ui-egui/src/panels/pubgen/audit.rs` (281 lines) check:

- empty Sumber/Catatan note lines;
- Tabel/Grafik/Gambar numbering sequences;
- **dual-language parity** between *file* and *file_en* sources;
- figure parity;
- print-only spine/bleed guards;
- image resolution at 150 ppi (digital) versus 300 ppi (print).

Clicking a row selects the offending card and jumps to its page, and false positives can be tagged `ignored`. Bilingual-parity checking is not available in InDesign, Affinity or any generic layout product; for institutional statistics publishing it is worth more than any typographic feature.

### 4. Extensibility without recompiling
`.pgsaddon` bundles carry profiles, cover/page templates, thumbnails, GeoJSON maps, themes, glossaries and AI presets. `crates/pubgen-core/src/addons.rs` validates Zip Slip, entry counts, sizes, reserved built-in IDs and refuses credential fields; `crates/pubgen-core/src/addons_market.rs` fetches `https://diorz38.github.io/pgs-addons-market/registry.json` over HTTPS, verifies SHA-256 and keeps an offline cache. Layout rules themselves are declarative (`slots`, `header_footer`, `blank_before_markers`) — the system can grow by content rather than by patch.

### 5. The core is testable and tested
`cargo test -p pubgen-core` → **164 passed, 0 failed in 0.75 s** (run 2026-12-13). ~705 `#[test]` functions exist across pubgen-core, the pubgen UI panels and the pubgen apps, with two real committed fixtures: `plan/pubgen/samples/DUAL_LANG/KCDA_KARTIM_2026_translated.pubgen` (9.16 MB, 103 ZIP entries, 52 KB `pubgen.json`, 195 KB `workbook.json`) and `plan/pubgen/samples/brs/Perkembangan Nilai Tukar Petani.pubgen` (6.63 MB). Fast, deterministic, fixture-backed — a sound base for a compiler.

### 6. Local-first, with AI as an accelerator
Everything runs offline. Translation memory, glossary fix-up and cover generation are conveniences layered on top (`translation_memory.json` inside the `.pubgen` ZIP), not dependencies. Determinism and data residency matter for the government and university buyers this app targets.

---

## Weaknesses

| # | Finding | Severity |
|---|---|---|
| 1 | No headless generator; `pubgen-cli` spawns the GUI | **Critical** |
| 2 | Export does not define a print contract | **High** |
| 3 | Generation logic trapped in a 231k-line UI crate | **High** |
| 4 | Correctness-critical heuristics with magic numbers | **High** |
| 5 | Silent error swallowing (460 `let _ =` in pubgen panels) | **High** |
| 6 | i18n and accessibility debt | Medium |
| 7 | Single-platform distribution; marketplace trust | Medium |
| 8 | Inherited long-document layout gaps | Medium |

### 1. There is no headless generator — the critical gap
`apps/pubgen-cli/src/runtime.rs` does not link the generator. `CliDesignCraftRuntime::spawn` launches the GUI `designcraft`/`pgs` binary, picks a free localhost port and speaks JSON lines over TCP, requiring the `pubgen.compileProject` capability; `--dry-run` substitutes `MockDesignCraftRuntime`. Meanwhile `crates/pubgen-core/src/compiler.rs` — the only place `PublicationCompiler` exists — is 153–181 lines hardcoding `"Publikasi Statistik"`, `"01/2026"` and `"Badan Pusat Statistik"`, referenced by itself and a `lib.rs` re-export only.

Consequences: no CI builds, no batch regeneration when source data changes, no server-side rendering, no reproducible builds, and no way to test end-to-end output without a display. A generator whose generator needs a window is a demo of a product.

### 2. The output contract is too thin for print
`crates/ui-egui/src/panels/pubgen/compile/job.rs:423-427` maps `CompileStep::ExportPdf` to `app.run("file.exportPdf", {"path": path})` and nothing else — no PDF standard, no bleed, no printer marks, no output intent — even though the engine supports all of it. There is no PDF/X-3 path and no `.joboptions` equivalent (upstream `docs/gaps.md` lists both), no EPUB or HTML wiring inside pubgen, and **no committed end-to-end publication PDF**: `outputs/` holds cover and shape demos only (`karawang_timur_*.pdf`, `corporate_cover_demo.pdf`, `custom_shapes_showcase.pdf`). The end-to-end quality claim is therefore unverified by the repository's own artefacts.

### 3. The logic lives in the UI, at scale
64 pubgen panel files, 58,002 lines, inside `crates/ui-egui` (231,028 lines / 288 files). The real generation behaviour is in `pages/generate.rs`, `pages/mod.rs` and `compile/job.rs`; `pubgen-core` is comparatively small (14,556 lines / 38 files). The `pubgen` feature (`crates/ui-egui/Cargo.toml:78`) is not enabled by `apps/designcraft-web`, so the WASM portability the stack was chosen for is closed off for this product. This is the same UI/domain coupling the 2026-12-11 audit raised (finding 5); it has not been addressed.

### 4. Correctness-critical parts are heuristics
- Catalog columns are inferred by alias lists with magic default indices `file=3, template=4, title_en=5, file_en=6` and sentinel `999` (`CatalogCols::resolve`, `crates/ui-egui/src/panels/pubgen/pages/generate.rs`); template aliases are rewritten by hardcoded rules (`resolve_template_path_spec`).
- Story styles are repaired heuristically on open (`heal_stylesheetless_rtfs_from_fragments`) because RTF is being used as a style carrier.
- `matches_note_keyword` is duplicated in `preflight_pubgen.rs` and `panels/pubgen/excel.rs` with a comment (lines 20–21) instructing developers to keep the copies in sync.

These are the failure modes that make a generator untrustworthy: a new publication silently maps to the wrong column and produces a confidently wrong book, with no schema to reject it.

### 5. Errors are swallowed
460 `let _ =` discards exist in the pubgen panels. The 2026-12-11 audit already flagged specific instances (`workbook.rs:687-703`, `:1061-1066`, `:873`). This contradicts the repository's own rule that partial or placeholder behaviour must not be presented as success, and it is precisely how a generator reports "done" on a half-built PDF.

### 6. i18n and accessibility debt
Only 16 of 64 pubgen panel files call `i18n::tr`; the rest hardcode Indonesian (for example `workspace/compile_modals.rs:171` "Terjemahan selesai: …"), and `home.rs:650` branches on `if lang.starts_with("id")`. Seven files reference `widget_info`/`accesskit`, against 64 panel files, so most of the publication UI is invisible to screen readers and keyboard users. Together these narrow the addressable market to one language region and exclude accessibility procurement requirements.

### 7. Distribution and marketplace trust
Releases are Windows x64 only (portable zip plus Microsoft Store MSIX), while the stack is portable. The add-on registry is a GitHub Pages site under a personal account (`diorz38.github.io`) with SHA-256 verification but no signing — acceptable while the catalogue is free, fragile the moment an add-on is paid for. The monetization document in `docs/plans/` remains a plan.

### 8. Inherited long-document layout gaps
From upstream `docs/gaps.md`: primary-text-frame autoflow (#165) still missing, composition never benchmarked against InDesign, limited hyphenation languages, book-wide TOC/index weaknesses, printing and trapping gaps. These matter most exactly where a generator is used — a 150-page report rather than a 15-page one.

---

## Recommended sequence

The order matters more than the individual items.

**P0 — make the compiler the product**
1. Move generation out of `panels/pubgen` into `pubgen-core` and make `PublicationCompiler` real, so `pubgen build proj.pubgen --profile bps_dda --out dist/` works with no window.
2. Make `pubgen-cli` link that compiler directly; keep the GUI-driving mode only as an optional live-preview path.
3. Add one golden test that compiles the committed 100-page sample headlessly and diffs page count, PDF metadata and extracted text.

**P1 — make the print file contractual**
4. Export PDF/X-4 by default with output intent, bleed and marks; enforce the ppi rule instead of warning about it.
5. Commit a generated full-publication PDF under `outputs/` (or a test fixture) so the quality claim is reproducible.
6. Replace the catalog/column heuristics with an explicit, versioned schema stored in the `.pubgen` project — no magic indices, no sentinel `999`, no alias guessing.

**P2 — close the trust loop and widen reach**
7. Turn preflight into a build gate: a compile fails on its errors, and the generation path carries no `let _ =`.
8. Route all user-facing pubgen strings through `i18n::tr` with English keys, and give the card panels real accessibility metadata.
9. Derive EPUB/HTML from the same card model (one card → one or more reflowable chapters) before considering another platform front end.

---

## Evidence and limits

**Verified in this review**

- `cargo test -p pubgen-core` → 164 passed, 0 failed, 0.75 s (2026-12-13, Windows x64, Rust 1.95).
- Line and file counts for `crates/ui-egui`, `crates/ui-egui/src/panels/pubgen`, `crates/pubgen-core` and the apps.
- Sample `.pubgen` archive contents (`pubgen.json`, `workbook.json` sizes and entry counts).
- Presence/absence of publication PDFs in `outputs/`; absence of the `pubgen` feature in `apps/designcraft-web`.

**Not run for this review**

- `cargo build --workspace`, `cargo clippy`, `cargo fmt --check`, `cargo xtask layers|assets|wasm|parity` — the quality-gate status in `code-quality-audit-2026-12-11.md` is the most recent measurement available.
- Any end-to-end compile of a `.pubgen` project to PDF, because the shipped path is GUI-only.
- Visual inspection of generated pages beyond the committed cover PDFs.

**Known related documents**

- `docs/reviews/code-quality-audit-2026-12-11.md` — lint, asset and coupling findings; this assessment reuses its coupling and error-swallowing findings rather than re-deriving them.
- `docs/gaps.md` — upstream InDesign parity ranking.
- `docs/pubgen-guide.md` — user-facing guide, which documents the Publication Compiler as desktop-only.
- `docs/plans/2026-12-12-pgs-addons-monetization.md` — marketplace intent.
