# Future Plan: PubGen Independence from Upstream DesignCraft

**Date:** 2026-12-08  
**Question:** Since `pubgen` (`pgs` / `pubgen-studio`) only exposes a focused set of DesignCraft features to users, can we make it fully independent now, or should we wait?

## Current Coupling Assessment

Even though `pubgen-studio` only surfaces a targeted workflow (Orchestrator + publication-specific panels), it depends on almost the entire DesignCraft core stack under the hood:

- **Core engine & layout (`crates/pubgen-core/Cargo.toml`):** depends on `designcraft-engine`, `designcraft-doc`, `designcraft-compose`, `designcraft-render`, `designcraft-geom`, `designcraft-color`, `designcraft-pdf`, and `designcraft-textimport`.
- **Command & UI layer (`apps/pubgen-studio/src/app.rs`, `crates/ui-egui/src/panels/pubgen/`):** wraps `designcraft_ui_egui::DesignApp` directly and drives document state through `app.run(...)` commands (`file.new`, `layout.documentSetup`, `layout.headerFooter.*`, `layout.section`, `layout.pages.delete`, etc.).
- **CLI & translation (`apps/pubgen-cli/Cargo.toml`):** depends on `pubgen-core` and `designcraft-translate`.

## Two Meanings of "Independent"

### Option A: Replace DesignCraft's engine/renderer/PDF crates (Not Recommended)
Rewriting or replacing `designcraft-doc`, `designcraft-compose`, `designcraft-render`, `designcraft-pdf`, and the canvas/table/page UI would mean rebuilding a desktop publishing engine from scratch. This is not practical.

### Option B: Cut ties with `upstream` (`storytold/designcraft`) and strip unused crates (Wait, then do gradually)
This repository is already a fork (`origin` = `diorz38/pubgen.git`, `upstream` = `storytold/designcraft.git`).

**Why waiting is better right now:**
1. **Free engine & PDF fixes:** Upstream `designcraft` and `craft-libs` are still actively fixing `compose` (e.g. GREP/text/table layout), `craft-pdf`, `render`, and `craft-ui` shell/windowing issues. Cutting off `upstream` today means losing those fixes or having to cherry-pick them manually.
2. **Low sync cost for now:** As long as `pgs` features stay mostly isolated, periodic merges from `upstream/main` keep the base healthy.

**When it makes sense to go fully independent:**
- Once `pgs` has all the layout, PDF, and composition capabilities it needs and upstream changes cause more merge conflicts than value.
- At that point, independence is straightforward:
  1. Stop merging `upstream/main`.
  2. Remove unused apps and crates from the workspace (`apps/designcraft-web`, `crates/idml`, `crates/epub`, `crates/pptx`, `crates/simentor`, etc.) to shrink compile times and maintenance surface.
  3. Optionally vendor or pin a custom fork of `craft-libs` if custom patches are needed there.

## Recommended Middle Ground (Do Now)

Prepare for future independence without giving up upstream updates today:

1. **Minimize edits to core `designcraft-*` files** outside `pubgen` modules so `upstream/main` merges stay clean.
2. **Consider moving `crates/ui-egui/src/panels/pubgen/`** out into `apps/pubgen-studio` (or a dedicated `crates/pubgen-ui` crate) if merge conflicts in `crates/ui-egui` become noisy.
3. **Keep `crates/pubgen-core/src/compiler.rs`** talking to `designcraft_engine::Session` through a narrow interface so `pubgen-core` does not leak internal DesignCraft types unnecessarily.
