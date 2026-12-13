# Pubgen: Publication Orchestrator & Compiler Architecture

**Pubgen** is the canonical automated publication pipeline built on top of the native **DesignCraft** page-layout engine. It transforms raw statistical datasets (BPS BRS, BPS DDA, corporate annual reports, academic monographs) into production-ready layouts and PDFs.

The codebase provides two primary interaction models. They reach the same layout engine.
`pubgen-cli build` compiles a `.pubgen` container in-process through `crates/pubgen-compile`, with no
GUI binary at all; the older manifest path (`pubgen-cli compile`) still drives the desktop app over a
control port, so there "headless" means *no window to watch* (see [Current limits](#current-limits)).
1. **Interactive Dual-Mode GUI (`pgs` / `apps/pubgen-studio`)**: A unified application featuring the **Publication Orchestrator** workspace, the **Add-ons & Market** browser, and the full **DesignCraft Layout** canvas.
2. **Scripted Compilation Pipeline (`pubgen-cli` & `pubgen-export`)**: Scriptable CLI tools for CI/CD, batch processing and server-side compilation. They drive the same generation code the panel uses, by spawning a `pubgen`-enabled `designcraft` binary and speaking its control protocol over TCP.

```
                      ┌────────────────────────────────────────────────────────┐
                      │         pgs  (Dual-Mode Publication Studio)            │
                      │  [ 📊 Orchestrator ] [ 🧩 Add-ons ] [ 🎨 Layout Mode ] │
                      └──────────────────────────┬─────────────────────────────┘
                                                 │
                 ┌───────────────────────────────┴───────────────────────────────┐
                 ▼                                                               ▼
      MODE 1 — Interactive Studio                                     MODE 2 — Headless CLI
        (Dual Workspace in pgs)                                     (pubgen-cli & pubgen-export)
                 │                                                               │
  ┌──────────────┴──────────────┐                                                │
  │ 📊 ORCHESTRATOR WORKSPACE   │                                                │
  │ • Center: Live Preview,     │                                                │
  │   Page Cards, QA, Log       │                                                │
  │ • Right Dock (InDesign Look)│                                 pubgen-export project.pubgen
  │   - Tab 1: Sumber & Konten  │                                        │
  │   - Tab 2: Profil & Eksekusi│                                        ▼
  │   - Tab 3: Terjemahan       │                                 pubgen_project.json (v1/v2/v3)
  │   - Collapse/Expand Icons   │                                        │
  └──────────────┬──────────────┘                                        ▼
                 │ [🚀 Generate / Compile]                        pubgen-cli compile
                 ▼                                                (spawns engine, calls
  ┌─────────────────────────────┐                                  pubgen.compileProject)
  │ 🎨 DESIGNCRAFT LAYOUT MODE  │                                        │
  │ Full native InDesign parity:│                                        ▼
  │ canvas, dock, rulers, tools │                                 out.designcraft + PDF
  └──────────────┬──────────────┘                          (same generation code as the panel)
                 │ [File › Export]
                 ▼
          out.designcraft + PDF
```

---

## The Applications & Binaries

| Binary / Crate | Role | Primary Workflow |
|---|---|---|
| **`pgs`** (`apps/pubgen-studio`) | **Unified Dual-Mode GUI** | Interactive publication ingestion, card sequencing, metadata editing, translation review, Add-ons & Market management, live QA, and direct switching to the native DesignCraft canvas. |
| **`pubgen-cli`** (`apps/pubgen-cli`) | **Headless Compiler CLI** | Automation driver that probes and spawns `designcraft` with the `pubgen` feature on an ephemeral port to compile manifests. |
| **`pubgen-export`** (`apps/pubgen-cli`) | **Manifest Exporter** | Converts `.pubgen` container files and Excel workbooks into normalized `pubgen_project.json` manifests. |
| **`designcraft`** (`apps/designcraft --features pubgen`) | **Core Layout Engine** | Adobe InDesign-class layout engine exposing native `pubgen` commands and UI dialogs (covers, charts, tables, TOC, per-page headers/footers). |
| **`designcraft-cli`** (`apps/designcraft-cli`) | **Engine Script Runner** | Headless runner for executing raw engine scripts and command streams. |

---

## Orchestrator Workspace Architecture

The **Orchestrator Workspace** inside `pgs` follows an ergonomic, high-density layout designed for efficient publication assembly:

```
┌───────────────────────────────────────────────────┬────────────────────────────────┐
│  Center Panel: Eksekusi & Verifikasi              │ Right Dock: InDesign Parity    │
│  (Wide primary workspace, responsive flex)        │ (Width: 320 pt / Collapsed: 38)│
├───────────────────────────────────────────────────┼──┬─────────────────────────────┤
│ • Header/Footer Live Configuration & Geometry     │» │ Tab 1: Sumber & Konten      │
│ • QA Preflight Audit Status & Diagnostics         │  │ Tab 2: Profil & Eksekusi    │
│ • Tab Strip:                                      │  │ Tab 3: Terjemahan           │
│   - [Struktur Halaman]: Page layout cards         ├──┴─────────────────────────────┤
│   - [Visual Live Preview]: Real-time page proof   │ [Tab 1 Active]                 │
│   - [Log Eksekusi]: Real-time compilation stream  │ • Pohon Konten (CSV / MD tree) │
│                                                   │ • Import buttons (Word/Excel)  │
│                                                   │ • Publication Metadata Editor  │
│                                                   │ [Tab 2 Active]                 │
│                                                   │ • Publication Profile (BRS/DDA)│
│                                                   │ • ⚡ Generate & 🚀 Publish      │
│                                                   │ • Layout Engine Status         │
│                                                   │ • Slot Character Budget Meter  │
│                                                   │ [Tab 3 Active]                 │
│                                                   │ • Translation Review & TM      │
│                                                   │ • Bilingual EN/ID controls     │
└───────────────────────────────────────────────────┴────────────────────────────────┘
```

### 1. Primary Center Canvas ("Eksekusi & Verifikasi")
* **Responsive Breadth:** Expands across all available width between the left edge and the right dock (`center_w = (total_width - right_w).max(300.0)`).
* **Workspace Tabs:**
  * **Struktur Halaman:** Card sequence representing publication spreads and sections (covers, narrative blocks, charts, tables) with drag-and-drop or modal editing.
  * **Visual Live Preview:** Live layout rendering with instant pagination verification.
  * **Log Eksekusi:** Detailed step-by-step diagnostic logging of compilation, slot resolution, and asset ingestion.

### 2. InDesign-Parity Right Dock
Implements Adobe InDesign / DesignCraft native docking principles ([`crates/ui-egui/src/panels/pubgen/workspace/home.rs`](crates/ui-egui/src/panels/pubgen/workspace/home.rs)):
* **Tab 1: "Sumber & Konten" (`OrchestratorRightTab::SumberKonten`):**
  * Hierarchical content tree tracking all imported CSV tables and Markdown narratives.
  * Ingestion action triggers (`+ Impor Sumber`, `📊 Impor Excel`, `🎨 Impor Meta`).
  * Live publication metadata form (Title, Subtitle, Release No., Date, Agency).
* **Tab 2: "Profil & Eksekusi" (`OrchestratorRightTab::ProfilEksekusi`):**
  * Publication Profile switcher (`BPS Berita Resmi Statistik (BRS)` vs `BPS Daerah Dalam Angka (DDA)`).
  * Page geometry specifications (Margins: T:20.2 B:20.0 L:19.0 R:15.0 mm).
  * Action buttons:
    * **`⚡ Generate` (Cyan `#0E7490`):** Compiles layout pages into native `.designcraft`.
    * **`🚀 Generate & Publish` (Emerald `#166534`):** Compiles and exports directly to ready-to-release PDF.
  * **Engine Integration Status:** Displays live engine connectivity (`● Terintegrasi (DesignCraft Native OK)`).
  * **Slot Terdeteksi:** Character budget meter comparing text against frame limits (`● OK` / `● Over` with live character counts).
* **Tab 3: "Terjemahan" (`OrchestratorRightTab::Terjemahan`):**
  * Bilingual translation review and Translation Memory (TM) workflow for ID/EN publications.
  * Preserves heading paragraph styles (`Heading 1`, `Heading 2`) across translated RTF round-trips so bilingual Daftar Isi (TOC) entries pair Indonesian and English cleanly.
* **Collapse to Icons & Expand:**
  * **Expanded Mode:** Full 320 pt dock with tab strip (`tab_height = 27 pt`), active tab accent indicators (`t.accent`), and collapse button (`»`).
  * **Collapsed Mode:** Collapses into a 38 pt vertical strip (`ICON_WIDTH`) showing the expand button (`«`) and vertical icon buttons for Tab 1, Tab 2, and Tab 3. Clicking any icon immediately switches to that tab and expands the dock.

---

## Add-ons & Market (`.pgsaddon`)

`pgs` supports modular extension packages (`.pgsaddon`) for maps, covers, templates, themes, glossaries, AI presets, and publication profiles ([`crates/pubgen-core/src/addons_market.rs`](crates/pubgen-core/src/addons_market.rs), [`crates/ui-egui/src/panels/pubgen/addons.rs`](crates/ui-egui/src/panels/pubgen/addons.rs)):

* **Built-in & External Packages:** Combine bundled add-ons with locally installed `.pgsaddon` archives.
* **Online Market Registry:** Reads a static HTTPS catalog (default: `https://diorz38.github.io/pgs-addons-market/registry.json`), caches it locally for offline browsing, and verifies downloads with HTTPS validation, size limits, and SHA-256 checksums.
* **Rich Discovery UI:**
  * **Category Chips & Dropdown:** Clickable category chips with item counts kept in sync with an explicit `Category:` dropdown (`Maps`, `Covers`, `Templates`, `Themes`, `Glossary`, `AI Presets`, `Profiles`).
  * **Filtering & Sorting:** Filter by Access and Status, sort catalog results, and retry cleanly on network errors with registry URL tooltip.
  * **Thumbnails & Preview Popup:** Lazy-loaded card banner thumbnails with styled category fallbacks; clicking a card opens a compact **Preview & Details** popup window with full-size preview images, metadata, changelog, and action buttons.
  * **Updates Available Banner:** Detects newer versions of installed add-ons and offers a queued **Update All** action.
  * **Install or Download Locally:** Each free Market card (and preview popup) provides both **Install** (direct install into the local add-ons directory) and **Download (`.pgsaddon`)** (save the verified package locally via a save dialog).

---

## Project Container (`.pubgen` v3), Bilingual TOC & Per-Page Headers/Footers

* **v3 `.pubgen` Container:** Stores structured `narratives/` and `fragments/` alongside native style definitions. On open, `heal_stylesheetless_rtfs_from_fragments` restores missing RTF stylesheets so `Heading 1`/`Heading 2`/`Heading 3` styles remain intact during editing, translation, and TOC generation.
* **Cover Title Sanitization:** UI labels such as `Cover Release:` / `Sampul Rilis:` are stripped from generated cover titles and translation units so they never leak into rendered covers.
* **Per-Page Header/Footer Isolation:** Each scoped header/footer override (`This Page Only`, `This Page Forward`, `All Pages`) receives its own parent spread so adjacent pages with different configurations do not clobber each other. Applying with an empty page scope returns an explicit error instead of reporting false success.

---

## Dual-Mode Switching & Safety Guard

`pgs` allows bidirectional toggling between modes via the top bar pills:
* **Switch to DesignCraft Layout:** Inspect and manually edit the compiled pages on the high-fidelity vector canvas.
* **Re-compilation Safety Guard:** If manual layout edits were made in DesignCraft mode, clicking "Generate" or "Compile" in Orchestrator mode triggers a 3-way guard dialog:
  1. *Overwrite Layout*: Recompile and discard manual changes.
  2. *Preserve Custom Layout*: Keep existing canvas modifications.
  3. *Save As New Revision*: Branch into a separate `.designcraft` file.

---

## Headless CLI Workflows (pubgen-cli)

For headless build environments and automated data pipelines:

```sh
# 1. Export container to manifest (if starting from a .pubgen project)
pubgen-export "C:/Projects/NTP/BRS_NTO.pubgen" --workbook "C:/Projects/NTP/ntp202610.xlsx"

# 2. Compile a .pubgen container with no designcraft binary
pubgen-cli build "C:/Projects/NTP/BRS_NTO.pubgen" --out dist --json
# → dist/<stem>.designcraft, dist/<stem>.pdf and a JSON report on stdout

# 3. The reader channels, in the same pass
pubgen-cli build "C:/Projects/NTP/BRS_NTO.pubgen" --out dist --epub --html
# → adds dist/<stem>.epub (split on Heading 1, one entry per chapter card)
#   and dist/<stem>.html (the engine writes one self-contained page)

# 4. Import the catalog mapping once (the catalog CSV lives beside the container, not in it)
pubgen-cli catalog "C:/Projects/NTP/BRS_NTO.pubgen" --catalog "C:/Projects/NTP/ntp202610_catalog.csv" --write
# → prints the mapping (role <- header), stores it in the manifest, warns about the roles the
#   headers do not name, and refuses to rewrite a container it would strip (--force accepts the loss)

# 5. Compile a publication manifest (deprecated; needs a running designcraft binary)
pubgen-cli compile "C:/Projects/NTP/pubgen_project.json"
```

`build` exits non-zero when the publication preflight reports an error (`--allow-preflight-errors`
overrides), prints every card the engine cannot draw headlessly as a diagnostic, and marks the report
`partial` rather than `success` when it could not draw one.

### Candidate Probing
`pubgen-cli` locates `designcraft` automatically by testing candidate binaries in order:
1. `PUBGEN_DESIGNCRAFT_EXE` environment variable
2. Sibling directory binary (`./designcraft.exe`)
3. Cargo dev target directories (`target/debug/`, `target/release/`)
4. Staged assets directory (`assets/designcraft-pubgen/`)
5. System `PATH`

The driver probes candidate binaries with `--control` and inspects `engine.commands` for `pubgen.compileProject`. If an engine build lacks the pubgen feature, `pubgen-cli` cleanly skips it and continues to the next candidate. Ports never clash because `pubgen-cli` binds an ephemeral free port per invocation.

---

## Current limits

What the pipeline does **not** do yet, stated plainly so nothing downstream assumes it:

| Limit | Detail | Tracked by |
|---|---|---|
| Two generation paths | `pubgen-cli build` compiles through `crates/pubgen-compile` with no GUI binary; the panel still runs the older pipeline in `crates/ui-egui/src/panels/pubgen/` (`generate_from_workspace` and the `&mut DesignApp` helpers). Until M1 W1.6 deletes those copies, the two paths can differ page for page. | Roadmap M1 W1.6 |
| Headless output is not yet page-identical | The headless path lays out cover, divider, narrative, table, image and TOC cards through engine commands; it reaches 27 pages on the committed BRS sample where the GUI pipeline reaches 36, because cover art and the preset page recipes are still in the UI crate (charts are drawn; see the row below). | Roadmap M1 W1.2 |
| Charts are drawn, and a print document gets them in CMYK | A `chart` card is drawn as native vector frames through `pubgen-core`'s UI-free emitter (`compute_layout` + `emit_chart`), taking the container's `charts/<card>.json` payload first and otherwise parsing the card's `csv` sheet. A card with neither (the committed DUAL_LANG map card `M03_02`) still reports one warning diagnostic with its id and why, and the report is `partial` — never silent. A hex chart colour becomes a CMYK swatch when the document's intent is print, so drawing a chart adds no `preflight: rgbColor` warning and no PDF/X-4 RGB page finding to a print export (BRS went from 17 warnings to 3); an RGB document keeps the hex swatch. The publication's own `HF Primary-0072bc` header swatch is still RGB and still reported. A `map_chart` card draws only from a GeoJSON the project itself carries (`assets/<name>.geojson` in the container, which the compiler stages for the emitter): no map data ships in this repository (`assets/pubgen/maps/` is gitignored, the add-ons market installs those packs), so a payload naming a stock map id is reported as `engine.chart` instead of being drawn in silence. | Roadmap M1 W1.2 |
| The legacy plan has no executor | `CommandPlan` carries `CreateCover`, `CreateDivider`, `InsertStory`, `InsertTable`, `InsertChart`, `GenerateToc`, `ApplyHeaderFooter` and `ExportPdf`, but nothing executes one: `execute_project` drives the engine from the container instead. The stub `PublicationCompiler` that used to build a plan and execute only `file.new` — while reporting hardcoded cover strings and version `0.17.0` — was deleted. | Roadmap M1 W1.3 |
| Catalog columns are still read by position | The explicit mapping exists in the schema (`catalog` in `pubgen.json`: role → header text, never an index, so it survives a reordered sheet) and `pubgen-cli catalog <project> --catalog <csv> --write` imports one from the catalog CSV that ships **beside** a container, refusing to rewrite a container it would strip (the writer models `text/`, not the legacy `md/` mirror, and always adds a translation memory; `--force` accepts that loss). The UI generation path still reads columns 0-6, so nothing consumes the mapping yet. | Roadmap M3 |
| A finding has a code, and an incomplete build has no PDF | Every entry in the report's `diagnostics` carries a stable `code` (`input.missing`, `card.failed`, `engine.chart`, `cover.plain`, `preflight.error`, …) and the card id when it is about one card. A code starting `input.` means the project could not supply its own content (a missing asset, an absent narrative): the report and the `.designcraft` are still written so the fault can be inspected, the PDF is not, and the CLI exits 2. `cargo xtask pubgen-lints` counts `let _ =` and `.unwrap_or_default()` in the generation path and fails when a tree grows past its budget. | Roadmap M4 W4.2/W4.3 |
| The print contract is CLI-only | `pubgen-cli build` passes the PDF/X standard, bleed, marks, image compression, tagging and a fixed `created` stamp into `file.exportPdf`, gates on `preflight.pubgen` at the profile's resolution floor, reports every finding with its rule, page and item, exits 2 on a preflight error and lists the export's own warnings in the report. The panel's export step still passes a path only. An image under the profile's floor (300 ppi print, 150 ppi digital) is a preflight *warning*, so it does not stop the build — `--strict` is what refuses a build with warnings. | Roadmap M2 |
| The golden fixture covers two pages | `crates/pubgen-compile/tests/it/fixtures/brs-mini/` is a four-card reduced sample (cover, divider, table, chart) whose `expected.json` and `expected.pdf` are committed and compared byte for byte. The full BRS and DUAL_LANG samples are checked on report shape, not on bytes, and `designcraft-cli validate-pdf` is not yet part of CI. | Roadmap M2 W2.5, W2.6 |
| The reader channels follow the headless executor | `--epub` and `--html` are written by the same pass as the PDF, so they carry the same content: a plain title page instead of cover art, charts only where the card has data, no preset page recipes. The EPUB splits on `Heading 1`, which the compiler now defines in every document because the TOC and the split both need the style to exist. `--html` is one self-contained page — the engine's `file.exportHtml` has no per-chapter option — so it is not a per-chapter site. Neither channel is written for a publication with an `input.` finding, and the report lists every channel it wrote. | Roadmap M5 W5.3/W5.4 |
| Stock map assets are not in the repository | `assets/pubgen/maps` is empty, so choropleth and cover maps resolve only from disk next to the executable; every build prints `no GeoJSON stock maps found`. | Roadmap M0 note |


---

## Shipping Layout (Portable Distribution)

```
PubgenStudio/
├── pgs.exe                 Unified dual-mode GUI application
├── designcraft.exe         Pubgen-enabled core engine (serves CLI & studio)
├── designcraft-cli.exe     Stock engine script runner
├── pubgen-cli.exe          Headless compiler driver
└── pubgen-export.exe       Project container to manifest exporter
```

---

## Manifest Contract (`pubgen_project.json`)

* **Version 1 (`"version": 1`)**: Standard manifest defining publication profile by ID (`bps_dda`, `bps_brs`, `academic_monograph`, `corporate_annual`), metadata, document geometry, chapter list, and TOC config.
* **Version 2 (`"version": 2`)**: Extensible manifest including `profileData`, `generateSettings`, and round-trip `pagePlan` overrides.
* **Container v3 (`.pubgen`)**: Embeds structured `narratives/` and `fragments/` with native style preservation and automatic stylesheet healing on load.

---

## Version History

- **v0.22.0-pgs.0.10.7** — Richer **Add-ons & Market** page with lazy-loaded card thumbnails and category fallbacks, popup **Preview & Details** window, category chips synced with an explicit `Category:` dropdown, Status/Sort filters, `Updates Available` banner with `Update All` queue, and local **Download (`.pgsaddon`)** alongside **Install**.
- **v0.22.0-pgs.0.10.6** — Per-page header/footer isolation (independent parent spreads per scope, `resolve_card_doc_page`, explicit error on empty scope); bilingual Daftar Isi (TOC) fix preserving `Heading 1`/`Heading 2` across RTF export, translation, and `.pubgen` container open; cover UI prefix sanitization (`Cover Release:` / `Sampul Rilis:`); Orchestrator UI lag fixes (avoided per-frame deep clones, cached CSV preview grids, add-on map lists, and style thumbnails).
- **v0.22.0-pgs.0.10.0–0.10.5** — Introduced `.pgsaddon` add-ons architecture, per-card header/footer overrides during `Generate Publication`, and updated bilingual publication workflows.
- **pubgen.0.8.6+** — Unified `pubgen-studio` application with dual-mode shell (`Orchestrator` ↔ `DesignCraft`), wide center canvas, and InDesign-parity Right Panel Dock (tabbed "Sumber & Konten" / "Profil & Eksekusi", collapse to icons & expand).
- **pubgen.0.8.6** — Double approach formalized: `apps/pubgen-cli` crate (`pubgen-cli`, `pubgen-export`), candidate probing for portable distribution.
- **pubgen.0.8.5** — Manifest version 2 recipe (`profileData`, `generateSettings`, `pagePlan` write-back) in the panel compiler; v1 manifests compile with full backward compatibility.
