<p align="center">
  <img src="assets/app-icon/pgs_logo.jpg" alt="Publication Generator Studio logo" width="320">
</p>

<h1 align="center">Publication Generator Studio (PGS)</h1>

<p align="center">
  <b>Automated publication generation on top of the open-source DesignCraft layout engine.</b>
</p>

<p align="center">
  Turn statistical datasets and Excel workbooks into finished publications — covers, chapters,
  tables, vector charts, bilingual pages, a table of contents and print-ready PDF — and refine
  any generated page by hand on a real desktop-publishing canvas.
</p>

<p align="center">
  <img alt="Written in Rust" src="https://img.shields.io/badge/written%20in-Rust-4d7a0a?style=flat-square&logo=rust&logoColor=white">
  <img alt="Windows x64 portable" src="https://img.shields.io/badge/platform-Windows%20x64%20portable-7bb51c?style=flat-square">
  <img alt="License: MIT OR Apache-2.0" src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-4d7a0a?style=flat-square">
  <img alt="Built on DesignCraft" src="https://img.shields.io/badge/engine-DesignCraft-7bb51c?style=flat-square">
</p>

<p align="center">
  <a href="https://github.com/diorz38/pubgen/releases/latest"><b>Download the latest release</b></a> ·
  <a href="DESIGNCRAFT_README.md">DesignCraft README</a> ·
  <a href="README-PUBGEN.md">Architecture</a> ·
  <a href="docs/pubgen-guide.md">User guide</a>
</p>

<br>

> [!NOTE]
> This repository is the **PubGen** fork of DesignCraft. PGS is the publication generator built on
> that fork; the layout application it runs on is documented separately in
> **[DESIGNCRAFT_README.md](DESIGNCRAFT_README.md)**.

## What PGS is

PGS (Publication Generator Studio) is a desktop application for producing long, structured
publications — BPS statistical releases such as *Berita Resmi Statistik* (BRS) and
*Daerah Dalam Angka* (DDA), corporate annual reports and academic monographs — without laying
out every page by hand.

It reads the source material (Excel workbooks, CSV tables, Markdown narratives), applies a
publication profile for routing, naming, geometry and table styles, and builds the document:

- **Covers** — front, inside and back covers from a chosen style, with the publication's own
  title, agency, release number and imagery.
- **Pages and chapters** — chapter dividers, review chapters, front matter, sequential or
  bilingual spreads, headers, footers, folios and running sections.
- **Tables** — publishing-standard booktabs-style tables with multi-level headers, official
  column numbering and highlighted Total rows.
- **Vector charts** — nine chart archetypes from bars and lines to population pyramids,
  gauges and GeoJSON choropleth maps, generated as editable vector objects.
- **Table of contents** — inserted and rebuilt from the compiled pages.
- **Bilingual output** — Indonesian/English spreads, with optional AI translation and an
  editable glossary that keeps official statistical terms consistent.
- **Quality audit** — preflight for truncated table cells, missing sources, skipped table
  numbers, bilingual mismatches, image DPI and print concerns such as spine and bleed.
- **One publication file** — everything lives in a `.pubgen` container, which also stores the
  compiled layout so a project reopens exactly where it was left.

## How it works

PGS is a dual-mode application. One window switches between two workspaces that share the same
engine and document:

```
        ┌──────────────────────────── pgs.exe ────────────────────────────┐
        │  [ Orchestrator ]  ⇄  [ DesignCraft Layout ]                    │
        └───────────────┬─────────────────────────────┬───────────────────┘
                        │                             │
        sources ──► Orchestrator                  Layout canvas
        (Excel/CSV/Markdown)                      (manual refinement)
                        │                             │
                        └─────────► .pubgen + PDF ◄───┘
```

1. **Orchestrator mode** — the project workspace. Import sources, arrange the page cards,
   edit publication metadata, pick a profile (BRS, DDA, corporate annual, academic monograph),
   run the QA preflight and watch the live preview and compile log. **Generate** compiles the
   pages into a DesignCraft document; **Generate & Publish** also exports the release PDF.
2. **DesignCraft Layout mode** — the full page-layout canvas for manual work: typography,
   text wrap, tables, swatches, master pages and PDF export. Everything the generator produced
   is a normal, editable DesignCraft document.
3. **Recompile guard** — if the layout was edited by hand, running Generate again asks whether
   to overwrite the layout, keep the manual changes, or save a new revision instead of losing
   work silently.

The same pipeline runs headlessly for batch and CI use:

```sh
pgs-export project.pubgen --workbook sources.xlsx   # .pubgen → pubgen_project.json manifest
pgs-cli compile pubgen_project.json                 # manifest → .designcraft + PDF
```

`pgs-cli` locates a suitable `designcraft`/PGS engine automatically (environment variable,
sibling executable, Cargo target directories, staged assets, then `PATH`) and drives it on an
ephemeral port, so a stock engine build is skipped rather than failing the run. The manifest
format (`pubgen_project.json`, versions 1 and 2) and the full architecture are described in
[README-PUBGEN.md](README-PUBGEN.md).

## Connection to DesignCraft

PGS is not a separate layout program: it is a publication-generation layer over
**[DesignCraft](DESIGNCRAFT_README.md)**, the open-source InDesign-class page layout engine in
this repository.

- **One engine.** Every generated page is a DesignCraft document, composed by the same
  Knuth–Plass paragraph composer, table engine, vector renderer and PDF/X-4 exporter described
  in the DesignCraft README. Generated and hand-made pages behave identically.
- **Two front ends, one app.** The `pgs` binary embeds the DesignCraft UI and adds the
  Orchestrator workspace; the engine crates underneath are the same ones the stock DesignCraft
  app runs.
- **Same automation surface.** Generated documents remain drivable through DesignCraft's JSON
  control channel and MCP server, so scripts and agents can inspect or adjust them.
- **Version pairing.** PGS releases are tagged `v<DesignCraft>-pgs.<PGS>`, for example
  `v0.19.0-pgs.0.9.1`, keeping the upstream engine version visible in every release.

To use the plain layout application instead of the generator, see
[DESIGNCRAFT_README.md](DESIGNCRAFT_README.md). The fork also tracks upstream DesignCraft, so
layout, typography and export improvements arrive in PGS as the engine is synchronized.

## Download and run

The latest build is the Windows x64 portable release:

**[PGS v0.22.0-pgs.0.9.9 — Windows x64 Portable](https://github.com/diorz38/pubgen/releases/tag/v0.22.0-pgs.0.9.9)**
([latest release page](https://github.com/diorz38/pubgen/releases/latest))

Or install/upgrade via WinGet (once published to `microsoft/winget-pkgs`):

```powershell
winget install Diorz38.PubGenStudio
winget upgrade Diorz38.PubGenStudio
```

Download the portable `.zip`, extract it anywhere and run `pgs.exe`. The archive is
self-contained: preferences, logs and crash recovery stay in a `DesignCraftData` folder beside
the executable (`portable.txt`), so nothing is installed and nothing is written to `%APPDATA%`.
Double-clicking a `.pubgen` file opens it in PGS; a `.designcraft` file opens directly in layout
mode.

| Binary | Role |
|---|---|
| `pgs.exe` | Publication Generator Studio — dual-mode Orchestrator and DesignCraft layout app |
| `pgs-cli.exe` | Headless publication compiler (`pgs-cli compile manifest.json`) |
| `pgs-export.exe` | `.pubgen` container / Excel workbook to manifest exporter |
| `designcraft-cli.exe` | Engine script runner for raw command streams |

Build from source (Rust 1.95 or newer):

```sh
cargo run --release -p pgs                                  # the studio, Orchestrator mode
cargo run --release -p pgs -- project.pubgen                # open an existing publication
cargo build --release -p pubgen-cli                         # pgs-cli and pgs-export
cargo xtask ci                                              # fmt, clippy, tests, assets, layering, wasm
```

## Releasing & WinGet Publishing

### 1. Build, package, and publish a GitHub Release (Windows x64 Portable)

1. Bump `[workspace.package] version` in `Cargo.toml` (e.g., `0.22.0-pgs.0.9.9`), refresh `Cargo.lock`, commit, and push:
   ```powershell
   cargo update -w
   git add Cargo.toml Cargo.lock
   git commit -m "chore(release): bump version to <ver>"
   git push origin pgs-0.9.X
   ```
2. Build and package the self-contained portable archive:
   ```powershell
   powershell -ExecutionPolicy Bypass -File packaging/windows/package.ps1 -Arch x64 -PortableOnly
   ```
   Output: `dist\release\designcraft-<ver>-windows-x64-portable.zip`. Compute its SHA-256 hash:
   ```powershell
   (Get-FileHash "dist\release\designcraft-<ver>-windows-x64-portable.zip" -Algorithm SHA256).Hash
   ```
3. Create the GitHub Release and upload the `.zip`:
   ```powershell
   gh release create v<ver> "dist\release\designcraft-<ver>-windows-x64-portable.zip" --target pgs-0.9.X --title "PubGen Studio v<ver>" --generate-notes
   ```

### 2. Submit or update the WinGet manifest (`Diorz38.PubGenStudio`)

> [!NOTE]
> The portable `.zip` bundles `.ttf` fonts alongside `.exe` binaries (`assets\fonts\...`, `samples\...`). `wingetcreate new` flags archives containing both as mixed font/non-font installers. Use the 3-file YAML manifest below (which registers only `pgs.exe`) or select only `pgs.exe` when prompted.

**For subsequent releases (once `Diorz38.PubGenStudio` is in `microsoft/winget-pkgs`):**

```powershell
wingetcreate update Diorz38.PubGenStudio -v <ver> -u "https://github.com/diorz38/pubgen/releases/download/v<ver>/designcraft-<ver>-windows-x64-portable.zip" -s
```

**Manual 3-file manifest generation, local validation, and submission:**

```powershell
$ver = "<ver>"
$url = "https://github.com/diorz38/pubgen/releases/download/v$ver/designcraft-$ver-windows-x64-portable.zip"
$zip = "$env:TEMP\pgs-$ver.zip"
$dir = "D:\winget-pgs"

if (-not (Test-Path $zip)) { Invoke-WebRequest -Uri $url -OutFile $zip }
$sha = (Get-FileHash $zip -Algorithm SHA256).Hash

New-Item -ItemType Directory -Force -Path $dir | Out-Null

@"
# yaml-language-server: `$schema=https://aka.ms/winget-manifest.version.1.9.0.schema.json
PackageIdentifier: Diorz38.PubGenStudio
PackageVersion: $ver
DefaultLocale: en-US
ManifestType: version
ManifestVersion: 1.9.0
"@ | Set-Content -Encoding utf8 "$dir\Diorz38.PubGenStudio.yaml"

@"
# yaml-language-server: `$schema=https://aka.ms/winget-manifest.installer.1.9.0.schema.json
PackageIdentifier: Diorz38.PubGenStudio
PackageVersion: $ver
InstallerType: zip
NestedInstallerType: portable
NestedInstallerFiles:
  - RelativeFilePath: pgs.exe
    PortableCommandAlias: pgs
Installers:
  - Architecture: x64
    InstallerUrl: $url
    InstallerSha256: $sha
ManifestType: installer
ManifestVersion: 1.9.0
"@ | Set-Content -Encoding utf8 "$dir\Diorz38.PubGenStudio.installer.yaml"

@"
# yaml-language-server: `$schema=https://aka.ms/winget-manifest.defaultLocale.1.9.0.schema.json
PackageIdentifier: Diorz38.PubGenStudio
PackageVersion: $ver
PackageLocale: en-US
Publisher: diorz38
PackageName: PubGen Studio
License: MIT
ShortDescription: Publication Orchestrator & Layout Studio
ManifestType: defaultLocale
ManifestVersion: 1.9.0
"@ | Set-Content -Encoding utf8 "$dir\Diorz38.PubGenStudio.locale.en-US.yaml"

winget validate --manifest $dir
if ($LASTEXITCODE -eq 0) {
  wingetcreate submit $dir
}
```

**Testing the manifest locally & signing the Microsoft CLA:**
- If `winget install --manifest D:\winget-pgs` reports `Archive scan detected malware` on a large local archive, enable the override once in an Administrator PowerShell and re-run with `--ignore-local-archive-malware-scan`:
  ```powershell
  winget settings --enable LocalArchiveMalwareScanOverride
  winget install --manifest D:\winget-pgs --ignore-local-archive-malware-scan
  ```
- On your first PR to `microsoft/winget-pkgs`, comment `@microsoft-github-policy-service agree` on the PR if prompted by the CLA bot, then wait for automated validation checks (`07`–`10`) and moderator approval.

## Documentation

| Document | Contents |
|---|---|
| [DESIGNCRAFT_README.md](DESIGNCRAFT_README.md) | The DesignCraft layout application this generator is built on: canvas, typography, import/export, architecture, downloads. |
| [docs/pubgen-guide.md](docs/pubgen-guide.md) | Comprehensive user guide to the publication generator: covers, Excel ingestion, tables, charts, TOC, compiler, audit, profiles, AI translation. |
| [README-PUBGEN.md](README-PUBGEN.md) | Architecture of the orchestrator, dual-mode studio, headless CLI and manifest contract. |
| [docs/ai-translation.md](docs/ai-translation.md) | Optional Indonesian → English translation: providers, glossary, review workflow. |
| [docs/control-protocol.md](docs/control-protocol.md) · [docs/mcp.md](docs/mcp.md) | Driving a running app over JSON and MCP. |
| [ROADMAP.md](ROADMAP.md) | Progress log, recent PGS changes and current state. |

## License and credits

PGS and the DesignCraft engine are dual-licensed under [MIT](LICENSE-MIT) or
[Apache-2.0](LICENSE-APACHE), at your option. Required notices are in [NOTICE](NOTICE).
Bundled assets keep their own open licenses, listed in [ASSETS.md](ASSETS.md).

DesignCraft is made by the [ArtCraft](https://getartcraft.com/) team and community; PGS is
developed for statistical publication workflows at BPS. The ArtCraft name, wordmark and logos in
[`docs/brand/`](docs/brand/) are trademarks of the ArtCraft Team and are not covered by this
license; forks and modified versions must remove them (see
[`docs/brand/LICENSE-brand.txt`](docs/brand/LICENSE-brand.txt)).
