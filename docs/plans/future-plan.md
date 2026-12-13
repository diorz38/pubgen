# Future Plan: PubGen's Direction — Independence and Standalone Evolution

**Merged 2026-12-13** from two notes that had drifted apart: `future-plan.md` ("PubGen
Independence from Upstream DesignCraft", dated 2026-12-08) and `future_plan.md` ("PubGen
Standalone Evolution & Long-Term Future Plan", horizon 2028-06-09). They asked one question at two
horizons; this file is the single answer.

- **Status:** Strategic. Nothing in the code depends on it yet.
- **Detailed specifications:** [archives/2028-06-09-future_plan.md](archives/2028-06-09-future_plan.md) (strategic blueprint and spin-off rationale) and [archives/2028-09-26-future_plan_standalone_pubgen.md](archives/2028-09-26-future_plan_standalone_pubgen.md) (engineering contract).
- **What is being executed now:** [2026-12-13-publication-generator-roadmap.md](2026-12-13-publication-generator-roadmap.md) — milestones M0–M5 are the work that makes every claim below reachable.

---

## 1. The question

`pgs` / `pubgen-studio` exposes a focused set of DesignCraft features to users. Can it be made
fully independent of upstream `storytold/designcraft` now, or should it wait?

## 2. Current coupling

Even though `pubgen-studio` only surfaces a targeted workflow (Orchestrator plus
publication-specific panels), it depends on almost the entire DesignCraft core stack underneath:

- **Core engine and layout (`crates/pubgen-core/Cargo.toml`):** depends on
  `designcraft-engine`, `designcraft-doc`, `designcraft-compose`, `designcraft-render`,
  `designcraft-geom`, `designcraft-color`, `designcraft-pdf` and `designcraft-textimport`.
- **Command and UI layer (`apps/pubgen-studio/src/app.rs`, `crates/ui-egui/src/panels/pubgen/`):**
  wraps `designcraft_ui_egui::DesignApp` directly and drives document state through `app.run(...)`
  commands (`file.new`, `layout.documentSetup`, `layout.headerFooter.*`, `layout.section`,
  `layout.pages.delete`, and the rest).
- **CLI and translation (`apps/pubgen-cli/Cargo.toml`):** depends on `pubgen-core` and
  `designcraft-translate`.

This repository is already a fork (`origin` = `diorz38/pubgen.git`, `upstream` =
`storytold/designcraft.git`), so "independent" means cutting the merge relationship, not forking
the code for the first time.

## 3. Two meanings of "independent"

### Option A — replace DesignCraft's engine, renderer and PDF crates: not recommended

Rewriting `designcraft-doc`, `designcraft-compose`, `designcraft-render`, `designcraft-pdf` and the
canvas/table/page UI means rebuilding a desktop publishing engine from scratch. The publishing core
is worth keeping (HarfBuzz shaping, fast line breaking and hyphenation, native vector PDF/X-4,
Excel matrix parsing, grounded AI narrative synthesis); the manual design tools around it are not.

### Option B — cut ties with upstream and strip unused crates: wait, then do it gradually

**Why waiting is better today:**

1. **Free engine and PDF fixes.** Upstream `designcraft` and `craft-libs` are still actively
   fixing `compose` (GREP, text and table layout), `craft-pdf`, `render` and the `craft-ui`
   shell/windowing. Cutting off `upstream` today means losing those fixes or cherry-picking them
   by hand forever.
2. **Low sync cost.** While `pgs` features stay mostly isolated, periodic merges from
   `upstream/main` keep the base healthy.

**When it makes sense to go fully independent:** once `pgs` has every layout, PDF and composition
capability it needs *and* upstream changes cause more merge conflicts than value. Independence is
then straightforward:

1. Stop merging `upstream/main`.
2. Remove unused apps and crates from the workspace (`apps/designcraft-web`, `crates/idml`,
   `crates/epub`, `crates/pptx`, `crates/simentor`, …) to shrink compile time and the maintenance
   surface.
3. Optionally vendor or pin a custom `craft-libs` fork if custom patches are needed there.

## 4. Recommended middle ground (do now)

Prepare for independence without giving up upstream updates:

1. **Minimise edits to core `designcraft-*` files** outside the `pubgen` modules, so
   `upstream/main` merges stay clean.
2. **Consider moving `crates/ui-egui/src/panels/pubgen/`** into `apps/pubgen-studio` or a
   dedicated `crates/pubgen-ui` crate, if merge conflicts in `crates/ui-egui` become noisy.
3. **Keep `crates/pubgen-core/src/compiler.rs` talking to `designcraft_engine::Session` through a
   narrow interface**, so `pubgen-core` does not leak internal DesignCraft types. Milestone M1 of
   the roadmap (`CompileHost`) is exactly this, and it is also what makes a headless build
   possible at all.

## 5. The 2028 horizon: PubGen Standalone

**Target horizon 2028-06-09.** When PubGen reaches functional maturity, it separates into an
independent, hyper-focused automated publishing engine — **PubGen Standalone** (or **PubCraft**).
Five pillars:

1. **Strip the manual design tools.** Remove roughly 70% of the InDesign baggage: pen/pencil and
   scissors tools, bezier editors, EPUB reflowable converters, complex interactive dialogs.
2. **Retain the publishing core.** HarfBuzz shaping, fast line breaking and hyphenation, native
   vector PDF/X-4, Excel matrix parsing, grounded AI narrative synthesis.
3. **Ultra-light footprint.** Binary under 15–20 MB, cold start under 50 ms, minimal RAM.
4. **Three operational forms.**
   - **PubGen Studio** — zero-clutter desktop interface for statistical officers and non-designers.
   - **PubGen CLI** — headless server runner (Docker) for overnight batch publishing of all 514
     regional publications without a GUI.
   - **PubGen Web Portal** — in-browser client-side compilation through Rust WebAssembly.
5. **Universal multi-domain profiles.** First-class profiles for BPS statistical publications,
   corporate annual reports, academic monographs and technical product catalogs.

## 6. What the near-term roadmap contributes

| Pillar | What M0–M5 does about it |
|---|---|
| Headless CLI form | M1 gives `pubgen-cli build` a real headless path instead of spawning the GUI over TCP; until then "headless" means "no window to watch", not "no GUI binary". |
| Strip the manual tools | M3 replaces the positional column heuristics with a schema, so the publication contract stops depending on UI-shaped defaults. |
| Retain the publishing core | M2 puts the print contract (bleed, marks, PDF/X standard, reproducible `created`) behind the export the engine already supports. |
| Ultra-light footprint | Not started; it is a consequence of Option B, not of any single milestone. |
| Multi-domain profiles | M4/M5 extend the profile service the BRS and DDA profiles already use. |

