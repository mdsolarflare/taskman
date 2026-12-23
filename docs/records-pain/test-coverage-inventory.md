# Test Coverage Inventory

Generated: 2026-06-04 | Updated: 2026-12-23 (refreshed on `main` @ `10f727a` after Deno→pnpm migration, PR #122 `ichor` Elm migration, and Batches 1–4)

## Summary

| Module | File | Count | What it covers |
|--------|------|-------|----------------|
| **ichor Graph** | `ichor/src/graph.rs` | 29 tests | DAG invariants, CRUD, cycle/blank-name/overflow guards, adjacency/root sorting, JSON/YAML roundtrip |
| **ichor Layout** | `ichor/src/layout.rs` | 17 tests | Reingold-Tilford left-to-right layout, diamond/shared-child handling, collapse hiding, variable height, node width clamping |
| **ichor Nav** | `ichor/src/nav.rs` | 5 tests | Nav tree building/filtering, deadline classification, ISO parsing, civil date math, offset formatting |
| **ichor Update** | `ichor/src/update.rs` | 11 tests | Elm state transitions, persistence/write effects, hydrate/error handling, theme invariants, `#41` root remap, `EdgeArrowStyle` |
| **ichor WASM** | `ichor/src/wasm.rs` | 3 tests | JSON boundary (`handle_json`), malformed input/event handling |
| **Native GPUI** | `native/src/` (`effects.rs`, `views/canvas.rs`) | 7 tests | IANA DST deadline formatting, scroll zoom, pan drag gating, arrowhead geometry & tangent fallback |
| **dateMath** | `frontend/src/components/__tests__/dateMath.test.ts` | 28 tests | `datetime-local` parsing/formatting, month grid padding/leap days, IANA/DST wall-instant conversion, digit clamping |
| **useAutoSave Helpers** | `frontend/src/hooks/__tests__/useAutoSave.test.ts` | 13 tests | Pure helpers in `autoSaveHelpers.ts`: `deriveBaseStatus()` (8) and `deriveAutoSaveDiagnosis()` (5) |
| **useTheme Logic** | `frontend/src/hooks/__tests__/useTheme.test.ts` | 13 tests | Theme configuration constants, data integrity, `getThemeLabel` pure function, cycling order |
| **Browser E2E** | `frontend/e2e/e2e.test.ts` | 14 tests | Static server security, WASM boot, sample persistence, SW precache/offline, themes, date/time/TZ pickers, modals/Escape/shortcuts, edge arrow styles |

**Total: 126 unit tests** (65 `ichor`, 7 `native`, 54 frontend) + **14 E2E tests** (via `node --test`).

> **Note (2026-12-23):** The per-test tables immediately below for `ichor/src/graph/mod.rs` (47 tests) and `frontend/src/engine/__tests__/layout.test.ts` (21 tests) are retained as the 2026-06-05 historical snapshot. PR #122 consolidated those modules into `ichor/src/{graph,layout,nav,update,wasm}.rs` and removed the TypeScript layout engine.

---

## Rust Graph Logic (`ichor/src/graph/mod.rs` — historical 2026-06-05 snapshot) - 47 Tests

### Delete (8 tests)

| # | Test Name | What it verifies |
|---|-----------|-----------------|
| 1 | `test_delete_non_root_node_basic` | Deleting a middle node in a chain (A→B→C) remaps children to parents. Verifies adjacency, parent_ids, and root status after deletion. |
| 2 | `test_delete_root_node_rejected` | Deleting a root node returns an error with "Cannot delete root node" message. |
| 3 | `test_delete_nonexistent_node` | Deleting a non-existent ID (999) returns an error containing "not found". |
| 4 | `test_delete_remapping_children_to_all_parents` | DAG diamond pattern: deleting C (shared by A and B) remaps D to both A and B. Verifies no duplicate parent references. |
| 5 | `test_delete_node_with_multiple_parents` | Complex DAG where a deleted node's children already have other parents - verifies deduplication of parent/subtask references. |
| 6 | `test_delete_leaf_node` | Deleting a leaf removes it from the graph and cleans up the parent's subtask_ids and adjacency lists. |
| 7 | `test_delete_middle_of_deep_chain` | Deleting C in chain A→B→C→D→E remaps D to B, preserving the chain structure. |
| 8 | `test_delete_updates_adjacency_correctly` | Deleting a node with multiple children (A→B→{C,D}) remaps both children to A and fully removes B from adjacency/reverse_adjacency maps. |

### Create / Add Node (9 tests) - +3 new, 6 enhanced

| # | Test Name | What it verifies |
|---|-----------|-----------------|
| 9 | `test_create_first_node_in_empty_graph` | Adding the first node to an empty graph gives id=1, marks it as root, no parents. **Also asserts `collapsed == Some(false)`.** |
| 10 | `test_create_child_node` | Adding a child under an existing parent auto-increments ID, updates parent's subtask_ids and child's parent_ids bidirectionally. **Also verifies adjacency HashMap, reverse_adjacency, and collapsed default.** |
| 11 | `test_create_node_with_full_fields` | Creating a root node with all optional fields (details, deadline, important) preserves them correctly. **Also asserts `done == None` when not provided.** |
| 12 | `test_create_node_fails_with_invalid_parent` | Adding under non-existent parent ID returns an error mentioning the bad ID; graph is unchanged. |
| 13 | `test_create_node_auto_id_skips_existing_ids` | Auto-ID uses max+1 (not gap-filling). With IDs {1, 3}, new node gets 4. |
| 14 | `test_create_node_with_subtask_ids` | Creating a node with explicit subtask_ids updates reverse_adjacency for the children. **Also verifies the new node's own adjacency entry.** |
| 15 | `test_create_node_with_done_field` *(new)* | Creates nodes with `done=true`, `done=false`, and `done=None` - verifies all three states persist correctly on create. |
| 16 | `test_create_multiple_roots` *(new)* | Adds two root nodes via `add_node` and verifies both are in `root_ids` with no parents. |
| 17 | `test_create_with_nonexistent_subtask_ids` *(new)* | Documents that `add_node` does NOT validate subtask targets - it blindly updates reverse_adjacency even for non-existent IDs (intentional for YAML out-of-order node creation). |

### Read (6 tests)

| # | Test Name | What it verifies |
|---|-----------|-----------------|
| 18 | `test_read_get_node_existing` | `get_node()` returns correct node by ID. |
| 19 | `test_read_get_node_missing` | `get_node()` returns None for non-existent ID. |
| 20 | `test_read_get_children` | `get_children()` returns all children of a parent node. |
| 21 | `test_read_get_children_leaf` | `get_children()` on a leaf returns empty list. |
| 22 | `test_read_get_parents` | `get_parents()` returns both parents for a shared child in a DAG. |
| 23 | `test_read_get_parents_root` | `get_parents()` on a root returns empty list. |

### Update (3 tests) - +1 new, 2 enhanced

| # | Test Name | What it verifies |
|---|-----------|-----------------|
| 24 | `test_update_node_fields` | Direct mutation of **all scalar fields** (name, details, deadline, important, done, collapsed) via `get_node_mut()` persists correctly. *(was: name, details, important only)* |
| 25 | `test_update_node_add_subtask_field` | Mutating subtask_ids field is writable. **Asserts adjacency is NOT auto-updated** (was: comment-only). |
| 26 | `test_update_mutation_then_delete_uses_stale_adjacency` *(new)* | Raw-mutate a node's `subtask_ids`, then delete another child - confirms `delete_node` operates on adjacency maps, not mutated fields. Documents the dangerous interaction between raw mutation and graph operations. |

### Serialization / Roundtrip (3 tests)

| # | Test Name | What it verifies |
|---|-----------|-----------------|
| 27 | `test_read_json_roundtrip` | Graph → JSON → Graph preserves node count and names. |
| 28 | `test_yaml_roundtrip_preserves_node_data` | YAML → Graph → YAML roundtrip preserves all fields (name, details, deadline, important, subtask_ids). |
| 29 | `test_done_field_roundtrip` | The `done` field parses correctly (true/false/None) and survives a full YAML roundtrip. |

### GraphBuilder Conversion (4 tests) - new section

Direct unit tests for `GraphBuilder::nodes_from_yaml()` conversion logic:

| # | Test Name | What it verifies |
|---|-----------|-----------------|
| 30 | `test_nodes_from_yaml_empty_subtask_vec_becomes_none` | YAML Node with `subtask_ids: []` → GraphNode has `subtask_ids: None` (not `Some(vec![])`) |
| 31 | `test_nodes_from_yaml_non_empty_subtask_preserved` | `subtask_ids: [2, 3]` → `Some(vec![2, 3])` |
| 32 | `test_nodes_from_yaml_collapsed_always_defaults_to_false` | Regardless of input, GraphNode gets `collapsed: Some(false)` |
| 33 | `test_nodes_from_yaml_all_fields_mapped` | Full Node with every field (id, name, details, deadline, important, done) maps to matching GraphNode fields; parent_ids is always None from YAML |

### YAML Parsing Edge Cases - Error Handling (5 tests) - new section

| # | Test Name | What it verifies |
|---|-----------|-----------------|
| 34 | `test_yaml_parse_empty_string_fails` | `""` → parse error (not panic, not empty graph) |
| 35 | `test_yaml_parse_missing_nodes_key_fails` | `{garbage: true}` → parse error - `nodes:` key is required |
| 36 | `test_yaml_parse_malformed_fails` | Bad indentation / unclosed structures → parse error with descriptive message |
| 37 | `test_yaml_parse_empty_nodes_list_succeeds` | `nodes: []` → valid empty graph (0 nodes, 0 roots) - valid "new project" state |
| 38 | `test_yaml_parse_node_missing_name_fails` | Node without `name` field → parse error (required by struct) |

### YAML Parsing Edge Cases - Data Integrity (3 tests)

| # | Test Name | What it verifies |
|---|-----------|-----------------|
| 39 | `test_yaml_parse_duplicate_node_ids` | Two nodes with same `id` - serde allows this; both in parsed list (dedup is graph layer's job, not parser's) |
| 40 | `test_yaml_parse_subtask_refs_nonexistent_node` | Node references subtask ID that doesn't exist - parses fine (validation belongs to graph layer) |
| 41 | `test_yaml_parse_large_subtask_list` | Node with 100 subtask_ids - no truncation or overflow |

### Delete + Create Sequencing (3 tests) - new section

Compound operations that verify graph integrity after delete followed by create:

| # | Test Name | What it verifies |
|---|-----------|-----------------|
| 42 | `test_delete_child_then_add_replacement` *(new)* | Delete child B from parent A, then add replacement D under A. Verifies no ghost references to B in adjacency or subtask_ids; C and D both present. |
| 43 | `test_delete_and_create_in_diamond` *(new)* | Diamond DAG (Root→{A,B}→D): delete A, verify D remapped to Root via reverse_adjacency, then add E under D. Confirms adjacency stays consistent through compound ops. |
| 44 | `test_add_node_after_delete_preserves_root_ids` *(new)* | Delete only child of a root → root_ids unchanged → add new child → root_ids still `[1]`. Verifies bidirectional links (parent→child, child→parent) are correct after the sequence. |
| 45 | `test_delete_with_concurrent_field_mutations` *(new)* | Raw-mutate A's subtask_ids to include a phantom D(4), then delete B(2). Confirms adjacency operates on maps not mutated fields - phantom D never appears in adjacency, deleted B is cleaned from both adjacency and the raw-mutated field. Documents that stale mutations are NOT self-healing (phantom D persists in the field but not in graph structure). |

---

## Layout Engine (`frontend/src/engine/__tests__/layout.test.ts` — historical 2026-06-05 snapshot) - 21 Tests

| # | Test Name | What it verifies |
|---|-----------|-----------------|
| 1 | `single leaf node` | Single root with no children positions at (0, 0). |
| 2 | `root with two children` | Root centered between two children on Y-axis; children share same X depth; child B is below child A. |
| 3 | `multiple roots` | Three independent roots all at depth 0, stacked vertically with spacing. |
| 4 | `back-edge handling` | Cyclic reference (A→B and B→A) doesn't crash layout; both nodes positioned correctly. |
| 5 | `collapsed hides children` | Collapsed parent only renders itself in the layout - children are excluded from node count. |
| 6 | `undefined collapsed defaults to hidden` | When `collapsed` is undefined (default), children are treated as hidden. |
| 7 | `getLayoutBounds - basic` | Bounding box calculation returns positive width/height with valid min/max bounds. |
| 8 | `getLayoutBounds - empty` | Empty layout returns all-zero bounds. |
| 9 | `edge collection` | Layout edges match expanded parent→child relationships (2 edges for root with 2 children). |
| 10 | `variable node height` | Nodes with details+deadline are taller than simple nodes. |
| 11 | `setConfig` | Custom horizontalSpacing config is respected in computed layout. |
| 12 | `clearCache` | Clearing cache and recomputing produces valid results. |
| 13 | `deep nesting` | 4-level deep chain positions at correct depth multiples (280, 560, 840). |
| 14 | `shift propagation to grandchildren` | When a sibling shifts to avoid overlap, its children also shift. Verifies grandchild Y positions and parent centering. |
| 15 | `no same-depth overlaps (many siblings)` | Exhaustive pairwise check: no two nodes at the same depth overlap on Y-axis across a complex multi-parent tree. |
| 16 | `first child of many no overlap` | When a parent has many children, the first child doesn't overlap with previous sibling subtrees. Verifies vertical gap ≥ 32px. |
| 17 | `empty graph layout` *(new)* | Zero-node graph produces empty Map and zero edges without crashing. |
| 18 | `mixed collapsed/expanded subtrees` *(new)* | Root expanded → child A **collapsed** (hides grandchildren) + child B **expanded** (shows great-grandchildren). Only 5 of 7 nodes positioned; hidden children excluded from layout Map. |
| 19 | `re-computation after graph mutation` *(new)* | Same engine instance: compute layout for graph-1 → `setGraph(graph-2)` → recompute. Verifies all stale nodes and edges are fully cleared; no cross-contamination between layouts. |
| 20 | `DAG shared child (diamond)` *(new)* | Diamond pattern (Root→A,B; A→C, B→C): all 4 nodes positioned once; shared child C at correct depth-2 X position. No infinite loop or duplicate positioning. |
| 21 | `parent bounds include self height` | Tall parents (with details+deadline) correctly factor their own height into bounding box calculations to prevent sibling overlap. |

---

## dateMath Helpers (`frontend/src/components/__tests__/dateMath.test.ts`) - 28 Tests

Covers pure deadline/calendar/timezone math (no DOM or React runtime required):

- `parseDateTimeLocal` (4 tests): valid input, year boundaries, empty/malformed rejection, impossible date/time rejection.
- `formatDateTimeLocal` & roundtrip (2 tests): zero-padding and format ∘ parse identity.
- `mergeTime` (3 tests): replace time, empty time → midnight, missing date no-op.
- `daysInMonth` & `monthGridCells` (6 tests): leap/non-leap Februaries, Sunday 4-week month, leading/trailing padding, year boundaries, leap day containment.
- `instantToWall` & `wallToInstant` (8 tests): UTC, standard/DST offsets, half-hour and +14 date rollover, invalid input rejection, roundtrips, spring-forward snapping, fall-back disambiguation, post-transition mapping.
- `sanitizeDigits` (2 tests): strips non-digits, clamps range.
- `zoneOffsetMinutes` (3 tests): east-positive offsets, DST sensitivity, invalid-zone tolerance.

---

## useAutoSave Helpers (`frontend/src/hooks/__tests__/useAutoSave.test.ts`) - 13 Tests

Imports pure, React-free helpers from `frontend/src/hooks/autoSaveHelpers.ts` (split out in PR #128 so `node --test` runs without React):

### `deriveBaseStatus(supported, enabled, hasHandle)` (8 tests)

| # | Test Name | Inputs → Expected Output |
|---|-----------|------------------------|
| 1 | `unsupported when API not available` | `(false, true, true) → "unsupported"` |
| 2 | `disabled when auto-save is off` | `(true, false, true) → "disabled"` |
| 3 | `disabled when no handle tracked` | `(true, true, false) → "disabled"` |
| 4 | `idle when everything is ready` | `(true, true, true) → "idle"` |
| 5 | `unsupported takes priority over enabled=false` | `(false, false, true) → "unsupported"` |
| 6 | `unsupported takes priority over all false` | `(false, false, false) → "unsupported"` |
| 7 | `disabled when enabled=false and no handle` | `(true, false, false) → "disabled"` |
| 8 | `unsupported when enabled=true, handle=false` | `(false, true, false) → "unsupported"` |

### `deriveAutoSaveDiagnosis(isSecureContext, hasSavePicker, hasOpenPicker, isChromiumLike)` (5 tests)

| # | Test Name | What it verifies |
|---|-----------|-----------------|
| 9 | `pickers present → ok, regardless of context` | Returns `reason: "ok"`, `supported: true`, empty `remediation` when either picker exists |
| 10 | `insecure context when no pickers` | Returns `reason: "insecure-context"` with remediation mentioning secure context |
| 11 | `secure + no pickers + Chromium → flags-or-version` | Returns `reason: "flags-or-version"` with `chrome://flags` hint |
| 12 | `secure + no pickers + non-Chromium → browser-unsupported` | Returns `reason: "browser-unsupported"` with download fallback hint |
| 13 | `insecure context outranks browser family` | Reports `insecure-context` before `browser-unsupported` |

**Not tested in Node (`node --test`):** React hook lifecycle, IndexedDB persistence, File System Access API, permission flow, debounce timing, download fallback, localStorage helpers. The file includes a manual testing checklist for these.

---

## useTheme Logic (`frontend/src/hooks/__tests__/useTheme.test.ts`) - 13 Tests

Constants and pure-function logic. `getThemeLabel` was moved from the React hook to `themeConstants.ts` so it can be tested without pulling in the React runtime.

| # | Test Name | What it verifies |
|---|-----------|-----------------|
| 1 | `STORAGE_KEY_THEME is correct` | Key equals `"taskman_theme"`. |
| 2 | `STORAGE_KEY_CUSTOM is correct` | Key equals `"taskman_custom_colors"`. |
| 3 | `THEMES has 5 entries` | Exactly 5 themes defined. |
| 4 | `theme ids match expected values` | IDs are exactly: banana-crisis, manhattan-lagoon, brooding-burg, carbon-noir, monochrome-dystopia. |
| 5 | `every theme has a label` | All themes have non-empty labels. |
| 6 | `COLOR_VARIABLES has 12 entries` | Exactly 12 CSS custom properties defined. |
| 7 | `COLOR_VARIABLES starts with --` | All variable names are valid CSS custom property syntax. |
| 8 | `COLOR_LABELS covers all variables` | Every color variable has a corresponding label; counts match. |
| 9 | `specific color labels` | Spot-checks: bg-primary→"Background", text-primary→"Text", accent→"Accent", semantic-important→"Important Fill", backdrop→"Backdrop". |
| 10 | `getThemeLabel returns correct labels for all themes` *(new)* | All 5 theme IDs resolve to their expected label strings (e.g. "banana-crisis" → "Banana Crisis"). |
| 11 | `getThemeLabel returns 'Custom' for custom` *(new)* | The special `"custom"` id resolves to `"Custom"`. |
| 12 | `getThemeLabel fallback for unknown id` *(new)* | An unrecognized theme string falls back to the default label `"Banana Crisis"`. |
| 13 | `theme cycling order is deterministic` *(new)* | Full cycle: banana-crisis → manhattan-lagoon → brooding-burg → carbon-noir → monochrome-dystopia → wraps to banana-crisis. |

---

## Coverage Gaps (Updated 2026-12-23)

The following React components have zero isolated unit test coverage (several flows are exercised via browser E2E tests in `frontend/e2e/e2e.test.ts`). Unit-testing them in isolation would require JSDOM + react-testing-library under pnpm/Node:

- `GraphRenderer`
- `EditNodeModal`
- `DeleteNodeDialog`
- `NavigationPanel`
- `ThemeModal`

### No Tests At All (Other)

- **WASM bridge (`#[wasm_bindgen]`)** - `ichor/src/wasm.rs` unit-tests `handle_json` directly (3 tests), and E2E tests boot the compiled `.wasm` bundle in Chromium, but there is no standalone `wasm-bindgen-test` suite.
- **useAutoSave hook lifecycle** - pure helpers in `autoSaveHelpers.ts` are unit-tested (13 tests); actual React hook behavior (effects, debouncing, IndexedDB, permission prompts) is untested.
- **Native GPUI interactive UI** - pure helpers (`effects.rs`, `views/canvas.rs`) have 7 unit tests; window rendering and OS titlebar/mouse interactions are manually verified on Windows.

### Deferred Until Infrastructure Investment

The following areas are intentionally deferred. Each requires new tooling or test harnesses that don't exist in the project today:

| Area | What's needed | Effort |
|------|---------------|--------|
| **React components** (`GraphRenderer`, `EditNodeModal`, `DeleteNodeDialog`, `NavigationPanel`, `ThemeModal`) | JSDOM + react-testing-library under pnpm/Node. Non-trivial setup - ROADMAP says "deferred." | High |
| **WASM bridge** (`#[wasm_bindgen]` boundary) | `wasm-bindgen-test` crate + separate test harness to verify Rust→JS interop directly. | Medium-High |
| **useAutoSave hook lifecycle** | DOM mocks for IndexedDB, File System Access API, and debounce timing in Node (`node --test`). | Medium |

### Partial Coverage

- **useTheme hook lifecycle** - `getThemeLabel` and constants are tested; the actual React hook (`data-theme` DOM updates, custom CSS injection) is exercised in E2E tests rather than isolated JSDOM unit tests.

### Now Covered (was previously a gap)

- ~~**Integration / E2E flows**~~ - **Resolved (2026-12-23):** `frontend/e2e/e2e.test.ts` runs **14 CDP-driven browser tests** covering static server security (`400`/`403`/fallback), WASM boot, unmodified sample persistence, service worker precache & offline reload, custom theme editor & `color-scheme`, calendar/time/display-timezone pickers & mutual exclusion, modal/menu `Escape` dismissal, root-delete guard, shortcut gating, empty-graph grid, and edge arrow style persistence.
- ~~**YAML parsing edge cases**~~ - now 12 tests covering error handling (empty string, missing key, malformed, empty list, missing required field), data integrity (duplicate IDs, nonexistent subtask refs, large lists), and GraphBuilder conversion invariants.
- ~~**Create: done/collapsed fields**~~ - now tested on create path.
- ~~**Create: adjacency map updates**~~ - now asserted for both parent→child and new node's own adjacency entry.
- ~~**Update: all scalar fields**~~ - expanded from 3 to 6 fields (added deadline, done, collapsed).
- ~~**Update: adjacency not auto-updated**~~ - comment-only note is now an actual assertion.
- ~~**Update + delete interaction**~~ - new test documents the stale adjacency behavior when raw mutation precedes deletion.
- ~~**Layout engine edge cases**~~ - empty graph layout, mixed collapsed/expanded subtrees, re-computation after mutation, and DAG shared-child (diamond) are now covered (4 new tests).
- ~~**useTheme pure logic**~~ - `getThemeLabel` moved to `themeConstants.ts` and fully tested: all theme labels, custom label, unknown fallback, cycling order (4 new tests).
- ~~**Delete with concurrent field mutations**~~ - raw-mutate + delete interaction now covered. Documents that adjacency maps are the source of truth and stale field mutations don't corrupt graph operations.
