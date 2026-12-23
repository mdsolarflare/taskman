/**
 * Shared TypeScript mirror of `ichor`'s domain model, event, effect, layout,
 * and navigation contracts.
 *
 * `ichor` (Rust/WASM) is the authoritative owner of state transitions; these
 * types exist solely to type-check `glue.ts` and the React view layer.
 */

import type { ColorMap, ThemeId } from "../hooks/themeConstants.ts";

// ---------------------------------------------------------------------------
// Graph & Node Types
// ---------------------------------------------------------------------------

/** A node in the task graph (mirrors `ichor::GraphNode`). */
export interface GraphNode {
  id: number;
  name: string;
  details?: string;
  deadline?: string;
  important?: boolean;
  done?: boolean;
  subtask_ids?: number[];
  parent_ids?: number[];
  /** Collapsed state; defaults to `false` (expanded). */
  collapsed?: boolean;
}

/** Editable node fields accepted by `add_node` and `update_node` events. */
export interface NodeInput {
  name: string;
  details?: string;
  deadline?: string;
  important?: boolean;
  done?: boolean;
  subtask_ids?: number[];
}

/** Directed acyclic graph of task nodes (mirrors `ichor::Graph`). */
export interface Graph {
  nodes: GraphNode[];
  adjacency: Record<string, number[]>;
  reverse_adjacency: Record<string, number[]>;
  root_ids: number[];
}

// ---------------------------------------------------------------------------
// Layout & Navigation Types (derived by ichor)
// ---------------------------------------------------------------------------

export interface LayoutNode {
  id: number;
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface LayoutEdge {
  from: number;
  to: number;
}

export interface LayoutBounds {
  min_x: number;
  min_y: number;
  max_x: number;
  max_y: number;
  width: number;
  height: number;
}

export interface LayoutResult {
  nodes: Record<string, LayoutNode>;
  edges: LayoutEdge[];
  bounds: LayoutBounds;
}

export type DeadlineStatus = "overdue" | "near" | "ok";

export interface NavFilter {
  search: string;
  important: boolean;
  deadline: boolean;
  /** When true, hides completed (`done == true`) nodes. */
  done: boolean;
}

export interface NavEntry {
  id: number;
  depth: number;
  deadline_status: DeadlineStatus;
}

// ---------------------------------------------------------------------------
// Theme & Model State (mirrors ichor::Model)
// ---------------------------------------------------------------------------

export type ActiveTheme = ThemeId | "custom";

export interface ThemeState {
  active: ActiveTheme;
  custom_colors?: ColorMap;
}

export type EdgeArrowStyle = "none" | "right" | "left" | "both";

export interface Model {
  version: number;
  graph: Graph;
  file_name?: string;
  dirty: boolean;
  loading: boolean;
  selected_node_id?: number;
  nav_filter: NavFilter;
  theme: ThemeState;
  edge_arrow_style: EdgeArrowStyle;
  display_time_zone?: string;
  now_epoch_ms?: number;
  error?: string;
}

// ---------------------------------------------------------------------------
// Event & Effect Contracts (mirrors ichor::Event / ichor::Effect)
// ---------------------------------------------------------------------------

export type AppEvent =
  | { type: "hydrate"; json: string }
  | { type: "hydrate_empty" }
  | {
      type: "load_yaml";
      yaml: string;
      file_name?: string;
      is_sample?: boolean;
    }
  | { type: "load_sample_failed"; message: string }
  | { type: "new_workspace" }
  | { type: "request_load_sample" }
  | { type: "request_open_file" }
  | { type: "request_save_as" }
  | { type: "file_handle_associated"; file_name: string }
  | { type: "file_handle_cleared" }
  | { type: "file_save_failed"; message: string }
  | { type: "add_node"; parent_id?: number; node: NodeInput }
  | { type: "update_node"; id: number; node: NodeInput }
  | { type: "delete_node"; id: number }
  | { type: "toggle_collapse"; id: number; collapsed: boolean }
  | { type: "select_node"; id?: number }
  | { type: "set_nav_filter"; filter: NavFilter }
  | { type: "switch_theme"; id: ActiveTheme }
  | { type: "save_custom_theme"; colors: ColorMap }
  | { type: "set_edge_arrow_style"; style: EdgeArrowStyle }
  | { type: "set_display_time_zone"; time_zone?: string }
  | { type: "set_now"; epoch_ms: number }
  | { type: "dismiss_error" };

export type AppEffect =
  | { type: "persist"; json: string }
  | { type: "load_sample" }
  | { type: "open_file_dialog" }
  | { type: "save_file_dialog"; yaml: string }
  | { type: "write_file"; yaml: string }
  | { type: "clear_file_handle" };

export interface HandleResponse {
  model: Model;
  effects: AppEffect[];
  layout: LayoutResult;
  nav: NavEntry[];
}
