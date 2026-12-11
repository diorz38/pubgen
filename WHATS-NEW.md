# What's New

Release highlights for Publication Generator Studio (PGS), from v0.9.0 onward.

## v0.9.12 — 2026-12-11

- Updated the DesignCraft base to v0.22.0.
- Added a dedicated `ROADMAP-PGS.md`, keeping PGS roadmap history separate from upstream `ROADMAP.md`.
- Windows x64 Portable: `designcraft-0.22.0-pgs.0.9.12-windows-x64-portable.zip`.
- Microsoft Store: `pgs-0.9.12.0-windows-x64.msix`.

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
