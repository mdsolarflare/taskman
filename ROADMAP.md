# Roadmap

- [x] Handle Task Completion
- ~~[x] Deno 2 Migration (from pnpm/nodejs)~~ - **reversed 2026-10-11:**
  migrated back to pnpm/Node (branch `migrate-to-pnpm`); Deno is fully
  removed from the repo (manifests, tasks, tests, e2e, CI, docs). Kept for
  history per house rule. We went from Deno to Deno 2 to I guess just pnpm.
- [x] Navigation Pane
  - [x] Implement Navigation Pane
  - [x] Show Child Nesting in Navigation Pane
- [ ] Improve Local Storage Model
  - [x] Implement verifiable auto-save on local storage
  - [ ] Test thoroughly on chromium-base, firefox, and safari
- [ ] Investigate cloud-backed up storage
- [x] YAML Repair Tool
- [x] Tech Debt Review
  - [x] Pass one - dead code cleanup (Rust exports, wasm bridge, types, CSS)
  - [ ] Pass two - App.tsx split (deferred)
  - [x] Pass three - initiate a thorough re-review of tech debt
- [x] Merge bottom and top menu bar to the top
- [x] Improve Default View
- [x] Remove NPM Dependency
- [x] Add Frontend Tests
- [x] Improve dev experience around linting
- [x] Fact Check: Graph Algo
- [x] Fact Check: node_modules decomm not possible
- [ ] Manually re-review all tests for quality and purpose, smh
- [x] New experience is broken, no graph is loaded. Need to start with one node.
- [x] Navigation pane isn't working when not at 100% zoom
- [x] Make Taskman installable as a PWA
  - [x] Icon set: rasterized PNGs (192/512/maskable + apple-touch) from favicon.svg, committed
  - [x] `manifest.webmanifest` with relative `start_url`/`scope` (works under the `/taskman/` Pages subpath)
  - [x] Zero-dependency service worker: build-time revision map (SHA-256 via crypto.subtle), precache app shell, cache-first with runtime fill
  - [x] SW registration + install/update UX (menu entry, update toast)
  - [x] Standalone polish: `viewport-fit=cover` + safe-area insets, meta theme-color synced to active theme
  - [x] README: PWA/install docs
  - [x] E2E: CDP-driven install/offline tests in `frontend/e2e/` (boot, localStorage, SW precache, offline reload)


## build a yaml repair tool - may be delusional or non-issue

give an example of how you can use a model to parse the schema and do repairs.

## Technical Debt - Cleanup Pass (Principle Audit Findings)

The project lives well to its principles (lean dependencies, offline-first,
static deployable). This pass cleaned organizational debt, not architectural
bloat. No TODO/FIXME markers, no stray console statements, minimal Rust deps
(4), dual linting intact.

**Items:**

- ~~**Review all `console.*` diagnostics calls (23 across `useAutoSave.ts` +
  `main.tsx`)**~~ - **Resolved (2026-10-11):** the chatty per-CRUD
  `scheduleSave` traces in `useAutoSave.ts` are now gated behind one debug
  flag (`?debug=autosave` URL param or
  `localStorage.taskman_autosave_debug = "1"`); failure-path warns (write
  failures, permission denials, IndexedDB unreadable, handle-restore miss
  with the origin that was checked) stay always-on, and the mount-time
  diagnostics group now logs the structured `diagnosis` (cause +
  remediation) from the new unit-tested `deriveAutoSaveDiagnosis` pure
  function. The one deliberate `console.warn` in `main.tsx` (SW
  registration failure) remains always-on by design.

- **Split `App.tsx` (~~`~1108 lines`~~ — updated 2026-12-23: 1,592 lines on `main`)** - Handles 6+ concerns: state management
  (10 separate `useState` calls), file I/O (`loadYaml`, open/new/save/load-sample),
  workspace persistence (debounced localStorage + mount restore), node CRUD
  (edit/add/delete handlers), menu UI (~260 lines of inline dropdown JSX), and
  header bar composition. Already extracted: `useTheme` and `useAutoSave` hooks.
  **Recommended extraction order:**
  1. `useWorkspace` hook - consolidates file I/O, persistence, debounced save,
     mount restore (~200 lines of logic)
  2. `useNodeOperations` hook - edit/add/delete handlers + `saveGraphAndUpdate`
     (~100 lines)
  3. `TopBar` component - entire header bar with menu dropdown (~430 lines of
     inline JSX/styles)
  4. `AboutModal` component - standalone help modal (~75 lines)
  Target: reduce App.tsx to ~400–500 lines. _(deferred)_

- **Inline style duplication** - Hover toggle pattern and modal backdrop pattern
  repeat across ~5 components. Known trade-off of zero-CSS design; shared
## Security Hardening - Unresolved ?Low? Risk Items (SecOps Audit Findings)

- ~~[ ] **Replace `unwrap()` with `.expect()` in Rust graph code** (`ichor/src/graph/mod.rs` lines 192, 245, 358, 360, 374)~~ - **Resolved/Stale (verified 2026-12-23):** production code in `ichor/src/graph.rs` (moved from `ichor/src/graph/mod.rs` in PR #122) contains zero `.unwrap()` calls; only unit tests inside `mod tests` use `.unwrap()`. _(Original note retained for history: bare `.unwrap()` calls in WASM propagate with panic traces; `strip = true` mitigates symbol exposure.)_

- [x] **Add `robots.txt`** (`frontend/public/`) — DONE (2026-09-26): added with `User-agent: *` / `Allow: /` — the site is intentionally indexable; the file exists to make that explicit rather than to block crawlers.

- ~~**Add `ichor/pkg/` to `.gitignore`**~~ - **Resolved (2026-09-26):** `ichor/pkg/` is now in the root `.gitignore`. (The audit claim that it was "NOT gitignored" was itself stale - wasm-pack auto-generates a self-ignoring `ichor/pkg/.gitignore` on every build - but that file is transient, so the root-level rule is the durable fix.)

- ~~**Document WASM build as deploy prerequisite**~~ — **Stale (verified 2026-09-18):** the claim "CI now builds WASM but doesn't deploy" is wrong — `.github/workflows/static.yml` builds WASM, vendors it, and deploys `frontend/public/` to Pages. Residual kernel: *manual* deploys to other static hosts still require `wasm-pack build` + `pnpm task vendor-wasm` first, or the app ships without its brain and fails silently. Worth one line in the README "Other Static Hosts" section. _(Resolved 2026-12-23: README "Other Static Hosts" now includes `wasm-pack build --release ichor --target web`.)_

## README Inaccuracies (found during PWA study, 2026-09-18 - resolved 2026-09-26)

- ~~Project Structure section shows `Sample.yaml` and `DATA_MODEL.md` at repo root; both actually live at `frontend/public/sample.yaml` and `docs/DATA_MODEL.md`. The root copy of `Sample.yaml` doesn't exist.~~ - **Fixed (2026-09-26):** README Project Structure block now shows the real layout, and the `DATA_MODEL.md` link points to `./docs/DATA_MODEL.md`.
- ~~`frontend/src/assets/hero.png`, `frontend/src/assets/react.svg`, and `frontend/public/icons.svg` (SVG sprite with bluesky/github symbols) are unreferenced by any source file (verified by grep across src/docs/html/css/md) - dead assets, safe to delete per the "verify with grep before deleting" rule.~~ - **Resolved (2026-09-26):** re-verified unreferenced by grep (the GitHub icon in `App.tsx` is inline SVG, not the sprite), all three deleted along with the now-empty `src/assets/` directory.

## Documentation Drift (from docs/ review, 2026-09-18)

- `docs/REINGOLD-TILFORD.md` is background reading, **not** a spec for the current layout engine. Describes the academic version (contours, threaded pointers, two-pass with `shift`/`change` bookkeeping). The actual TS implementation uses a bounding-box heuristic - justified by the constraint that X=depth means nodes in different columns can't overlap. The June bugfix doc (`records-pain/layout-y-axis-spacing.md`) is the authoritative reference. One-line pointer clarification would prevent future agent confusion.

- The test-coverage inventory (`docs/records-pain/test-coverage-inventory.md`) ~~accurately tracks 89 tests across 4 files~~ - **Updated (2026-12-23):** refreshed to **126 unit tests** (65 `ichor`, 7 `native`, 54 frontend) + **14 E2E tests** (`frontend/e2e/e2e.test.ts`). Its "Coverage Gaps" section remains the reference for what is NOT tested (React component rendering, `useAutoSave` hook lifecycle). **PWA implication (resolved 2026-09-25):** the SW/install surface now HAS automated coverage via CDP-driven headless Chrome/Edge E2E tests.

## Dependency Decisions

- **`serde_yaml = "=0.9.34"` (`ichor/Cargo.toml`, noted 2026-12-21 for #116):** Upstream `serde_yaml` is archived/deprecated (`v0.9.34+deprecated`). Decision: keep the exact pin unchanged during the DAG-invariant remediation so we do not mix a parser swap into invariant fixes. Re-evaluate in a dedicated follow-up PR (comparing a maintained fork vs. a constrained parser for Taskman's flat `TaskDocument` schema, per `AGENTS.md`).
