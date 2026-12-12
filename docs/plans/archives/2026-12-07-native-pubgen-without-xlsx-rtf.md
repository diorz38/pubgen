# Comprehensive Plan: Native `.pubgen` Authoring Without `.xlsx` and `.rtf` Dependencies

## 1. Goal & Non-Goals

### Goal
Make **`.pubgen` + native in-app editors in `pgs`** the self-contained single source of truth for creating, editing, translating, and compiling publications—removing the mandatory dependency on external **`.xlsx`** workbooks and **`.rtf`** files.

Specifically:
- Users can create a new publication directly from a profile (`BRS`, `DDA`, `Corporate`, `Academic`) and author every page type (covers, front-matter, dividers, review chapters, tables, charts, maps) entirely inside `pgs`.
- Complex front-matter pages like `A02.rtf`, `A03.rtf`, and `A04.rtf` (which use centered headings `\qc`, justified body `\qj`, explicit page breaks `\page`, and embedded images/signatures `\pict`) retain **100% layout fidelity** without forcing Markdown to express things Markdown cannot represent.
- `.xlsx` and `.rtf` remain supported as **optional one-time import / export formats** for legacy BPS workflows.

### Non-Goals
- Rebuilding Microsoft Word or Excel from scratch.
- Breaking backward compatibility with existing v1/v2 `.pubgen` containers or `.xlsx` + `.rtf` manifest imports.

---

## 2. Why Markdown Alone Is Not Enough (and the Hybrid Solution)

Inspection of `plan/pubgen/samples/DUAL_LANG/rtf/` shows two fundamentally different document categories:

| Category | Sample Files | Characteristics | Native Replacement in `.pubgen` |
|---|---|---|---|
| **Custom Front-Matter & Mixed-Layout Pages** | `A02.rtf`, `A03.rtf`, `A04.rtf`, `B01.rtf`, `G00`–`G02` | Mixed alignments (`\qc`, `\qj`), explicit page breaks (`\page`), embedded images/signatures (`\pict`), custom spacing | **Native DesignCraft Story/Page Fragments** (`designcraft_doc::Story` + `Asset` inside `.pubgen`), edited in `pgs`'s own **DesignCraft Layout Mode** / **Story Editor** |
| **Uniform Review Chapters** | `R01.rtf`–`R06.rtf` | Consistent chapter header + bilingual ID/EN body columns | **Structured Narrative Blocks** (`Heading`, `Paragraph`, `BulletList`, `Bold`/`Italic` spans) in Orchestrator, directly integrated with AI Translate & `translation_units` |

Because `pgs` already embeds the full **DesignCraft** layout engine (`crates/doc`, `crates/compose`, `crates/ui-egui`), `pgs` already has native rich-text, image embedding, alignment, and WYSIWYG page editing—no lossy Markdown conversion is needed for `AXX`-style pages.

---

## 3. Target `.pubgen` Container Layout (Manifest v3)

Extend `PubgenContainer` (`crates/pubgen-core/src/container.rs`) and `pubgen_project.json` (`crates/pubgen-core/src/manifest.rs`) from v2 to v3 while keeping v1/v2 readable:

```text
project.pubgen (ZIP container)
├── pubgen_project.json          # manifestVersion: 3 (cards, profileData, generateSettings, pagePlan)
├── tables/
│   └── <card_id>.json           # Native table data + multi-level header tree + notes/sources
├── charts/
│   └── <card_id>.json           # Native chart/map series & GeoJSON/spec config
├── narratives/
│   └── <card_id>.json           # Structured rich blocks (ID + EN pairs) for RXX review chapters
├── fragments/
│   └── <card_id>.json           # Serialized DesignCraft Story/Spread fragment (for AXX/GXX/BXX)
├── assets/
│   └── <asset_id>.png|jpg|svg   # Embedded images/logos/signatures used by fragments & covers
└── layout.designcraft           # Cached compiled DesignCraft document
```

### Backward Compatibility
- **v1/v2 containers** referencing external `file` / `rtf` paths continue to open and compile as before.
- When a legacy `.xlsx` or `.rtf` is imported into a v3 project, `pgs` converts and embeds its data into `tables/`, `narratives/`, `fragments/`, and `assets/` inside `.pubgen` so external files are no longer required on disk.

---

## 4. Architecture & Implementation Phases

### Phase 1 — Native Front-Matter Fragments & Structured Review Editor (Eliminate `.rtf`)

1. **Core Schema (`crates/pubgen-core`):**
   - Add `NarrativeDoc` (structured blocks: `Heading { level, text }`, `Paragraph { spans }`, `BulletList { items }`, `PageBreak`, with `Span { text, bold, italic }`) for `RXX` chapters (`narratives/<card_id>.json`).
   - Add `FragmentRef` pointing to `fragments/<card_id>.json` storing a serialized `designcraft_doc::Story` (or spread slice) plus referenced `Asset` entries (`assets/<id>`) for `AXX`/`BXX`/`GXX` pages.
   - Add `CardSource` enum on `CardSpec` in `manifest.rs` (`ExternalFile(PathBuf)` | `EmbeddedNarrative(String)` | `EmbeddedFragment(String)`).

2. **One-Time `.rtf` → Native Importer (`crates/pubgen-core`, `crates/ui-egui`):**
   - Reuse existing `designcraft_textimport` RTF parser (`crates/textimport`) to convert `.rtf` into:
     - `fragments/<card_id>.json` + `assets/*` when importing `AXX`/`BXX`/`GXX` (preserving `\qc`, `\qj`, `\page`, `\pict`, bold/italic).
     - `narratives/<card_id>.json` when importing `RXX` chapters.
   - Add a **"Convert External Files into `.pubgen`"** action in Orchestrator for existing projects.

3. **In-App Editing (`crates/ui-egui`, `apps/pubgen-studio`):**
   - **For `RXX` Review Cards:** Add a split/stacked **Structured Narrative Editor** in the card inspector (ID on left/top, EN on right/bottom, toolbar for Heading/Bold/Italic/Bullet, live integration with `translate_stage` & `BpsGlossary`).
   - **For `AXX` / Custom Layout Cards:** Add an **"Edit Page in Layout Studio"** button on the card that opens/focuses the fragment in DesignCraft Layout Mode (WYSIWYG canvas + `StoryEditor`), and syncs edits back into `fragments/<card_id>.json` inside `.pubgen` so future recompiles preserve the exact page layout.
   - **Profile Starter Templates:** Ship default native fragments in `assets/pubgen/templates/` (e.g., *Kata Pengantar*, *Tim Penyusun*, *Daftar Isi*) for `BRS` and `DDA` profiles.

4. **Compiler Support (`crates/pubgen-core/src/compiler.rs`, `crates/ui-egui/src/panels/pubgen/pages.rs`):**
   - Teach `compiler.rs` and `pages.rs` to read `EmbeddedNarrative` and `EmbeddedFragment` directly from `PubgenContainer` before falling back to external `.rtf` paths.

---

### Phase 2 — Profile-Seeded `New Blank Project` & Card CRUD (Eliminate `.xlsx` Catalog)

1. **Workspace Project Creation (`apps/pubgen-studio`, `crates/ui-egui/src/panels/pubgen/workspace.rs`):**
   - Add **File ▸ New Blank Publication…** (or a profile picker on the Orchestrator Home screen: `BPS BRS`, `BPS DDA`, `Corporate Annual`, `Academic Monograph`, `Blank`).
   - Seed initial cards directly from the selected `PublicationProfile` (e.g., Front Cover, `A02` Kata Pengantar fragment, `A03` Tim Penyusun fragment, TOC, Chapter 1 Divider, Review, Table, Chart, Back Cover) with zero `.xlsx` input.

2. **Full Card Management in Orchestrator (`workspace.rs`):**
   - Complete **Add Card** (by type: Cover, Front Matter, Divider, Review, Table, Chart, Map, Back Cover), **Duplicate**, **Delete**, and **Drag-and-Drop Reorder** (automatically updating chapter/table numbering if auto-numbering is enabled).
   - Ensure `PubgenContainer::save` persists all card metadata, order, and embedded payloads cleanly into `pubgen_project.json`.

---

### Phase 3 — In-App Table & Chart Grid Editor (Eliminate `.xlsx` Data Sheets)

1. **Native Table Model (`crates/pubgen-core`):**
   - Define `TableData` (`tables/<card_id>.json`):
     - `header_tree`: explicit hierarchical column definitions (`ColumnNode { label_id, label_en, children: Vec<ColumnNode> }`) up to 3 levels deep.
     - `rows`: `Vec<Vec<String>>` (body + optional footer/total rows).
     - `notes`: `Vec<TableNoteItem>` (`Sumber`, `Catatan`, `Keterangan`).
     - `theme_override`: optional table color theme.
   - Compile `TableData` directly to the matrix / `HeaderGrid` expected by `tables.rs` and `translation_units.rs`—**no more manual `--` syntax required from users** (while still supporting `--` on CSV/XLSX import).

2. **Table Grid Editor UI (`crates/ui-egui/src/panels/pubgen/workspace.rs`):**
   - Interactive grid editor on Table cards: add/delete/reorder rows & columns, edit cell text, mark footer/total row, edit notes/sources.
   - **Visual Multi-Level Header Builder:** Group/ungroup adjacent columns under a parent header via UI buttons (e.g., select columns `Laki-Laki` and `Perempuan` → **Group Header** → `"Jenis Kelamin"`).
   - **Clipboard Paste (Excel/Calc/Sheets interoperability):** `Ctrl+V` into the grid parses tab-separated (`\t`) and newline-separated clipboard text directly into cells, expanding rows/columns as needed.

3. **Chart & Map Data Editor:**
   - Reuse the same grid component for Chart cards (`charts/<card_id>.json`) so series and categories can be edited or pasted directly without an `.xlsx` sheet.

---

### Phase 4 — Open Data Connectors & Legacy Import Wizard

1. **Optional Data Connectors:**
   - **CSV / TSV / JSON Import** per Table/Chart card (already partially supported via `pageFromCsv` / `tableFromCsv`).
   - **BPS WebAPI / HTTP JSON Connector (optional):** Fetch statistical tables directly by table ID/URL into `TableData`.
2. **Legacy `.xlsx` + `.rtf` Import Wizard:**
   - Keep `pubgen.importXlsx` as an **Import from Excel/RTF…** workflow that converts workbooks and RTFs into native `.pubgen` v3 assets, then detaches from external file paths.

---

## 5. Verification Plan

1. **Unit & Round-Trip Tests (`crates/pubgen-core`):**
   - `container_v3_round_trip`: save and reopen a `.pubgen` v3 container with `EmbeddedNarrative`, `EmbeddedFragment` (with image `Asset`), and `TableData` (2-level & 3-level headers), asserting byte/structural equality and zero external file reads.
   - `v1_v2_backward_compat`: verify existing v1/v2 `.pubgen` and `.xlsx`+`.rtf` fixtures (`plan/pubgen/samples/brs`, `DUAL_LANG`, `SINGLE_LANG`) continue to compile identically.
2. **Fidelity Tests (`crates/ui-egui` & `crates/pubgen-core`):**
   - `rtf_to_fragment_preserves_axx_formatting`: import `A02.rtf`, `A03.rtf`, and `A04.rtf` into native fragments and assert alignment (`Center`, `Justify`), page breaks, and embedded image assets survive compilation.
   - `table_data_group_headers_translate_bilingually`: compile a `TableData` with grouped 2-level headers through `translation_units` and `pair_cells`, verifying both parent and child headers receive English translations and merge correctly.
3. **CLI & End-to-End (`apps/pubgen-cli`, `apps/pubgen-studio`):**
   - `pgs-cli compile` on a `.pubgen` v3 project with no `.xlsx` or `.rtf` files in the directory produces a valid `.designcraft` document and PDF.
   - `cargo test -p pubgen-core`, `cargo test -p pubgen-cli`, `cargo test -p pgs`.
