/**
 * Web Glue Module — total JS surface area against `ichor`'s WASM backend.
 *
 * Holds a single replace-only snapshot (`{ model, layout, nav }`) returned by
 * `ichor::wasm::handle()`. The web frontend never mutates `model` directly; it
 * only dispatches `AppEvent` values and executes returned `AppEffect` requests.
 */

import init, { handle as rustHandle } from "../public/dist/ichor.js";
import {
  COLOR_VARIABLES,
  STORAGE_KEY_CUSTOM,
  STORAGE_KEY_THEME,
  THEMES,
  type ColorMap,
  type ThemeId,
} from "./hooks/themeConstants.ts";
import type {
  ActiveTheme,
  AppEffect,
  AppEvent,
  HandleResponse,
  LayoutResult,
  Model,
  NavEntry,
} from "./types/graph.ts";

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

export const MODEL_STORAGE_KEY = "taskman_model";
const LEGACY_WORKSPACE_KEY = "taskman_workspace";
const LEGACY_DISPLAY_TZ_KEY = "taskman_display_tz";

// ---------------------------------------------------------------------------
// Snapshot Store (replace-only)
// ---------------------------------------------------------------------------

export interface GlueSnapshot {
  model: Model;
  layout: LayoutResult;
  nav: NavEntry[];
}

const EMPTY_SNAPSHOT: GlueSnapshot = {
  model: {
    version: 1,
    graph: {
      nodes: [],
      adjacency: {},
      reverse_adjacency: {},
      root_ids: [],
    },
    dirty: false,
    loading: true,
    nav_filter: { search: "", important: false, deadline: false, done: false },
    theme: { active: "banana-crisis" },
    edge_arrow_style: "right",
  },
  layout: {
    nodes: {},
    edges: [],
    bounds: { min_x: 0, min_y: 0, max_x: 0, max_y: 0, width: 0, height: 0 },
  },
  nav: [],
};

let snapshot: GlueSnapshot = EMPTY_SNAPSHOT;
const listeners = new Set<() => void>();
let initialized = false;

export interface EffectHandlers {
  loadSample: () => void;
  openFileDialog: () => void;
  saveFileDialog: (yaml: string) => void;
  writeFile: (yaml: string) => void;
  clearFileHandle: () => void;
}

let effectHandlers: EffectHandlers = {
  loadSample: () => {},
  openFileDialog: () => {},
  saveFileDialog: () => {},
  writeFile: () => {},
  clearFileHandle: () => {},
};

export function setEffectHandlers(handlers: EffectHandlers): void {
  effectHandlers = handlers;
}

export function getSnapshot(): GlueSnapshot {
  return snapshot;
}

export function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

function notify(): void {
  for (const listener of listeners) {
    listener();
  }
}

// ---------------------------------------------------------------------------
// WASM Initialization (CSP-safe: avoids instantiateStreaming)
// ---------------------------------------------------------------------------

export async function initWasm(): Promise<void> {
  if (initialized) return;

  const wasmUrl = new URL("ichor_bg.wasm", import.meta.url);
  const res = await fetch(wasmUrl);
  if (!res.ok) {
    throw new Error(
      `Failed to fetch WASM module (${res.status} ${res.statusText})`,
    );
  }
  const bytes = await res.arrayBuffer();
  const module = await WebAssembly.compile(bytes);
  await init({ module });
  initialized = true;
}

// ---------------------------------------------------------------------------
// Validation & Dispatch
// ---------------------------------------------------------------------------

function isHandleResponse(val: unknown): val is HandleResponse {
  return (
    val !== null &&
    typeof val === "object" &&
    "model" in val &&
    "effects" in val &&
    Array.isArray((val as HandleResponse).effects) &&
    "layout" in val &&
    "nav" in val &&
    Array.isArray((val as HandleResponse).nav)
  );
}

function executeEffect(effect: AppEffect): void {
  switch (effect.type) {
    case "persist":
      try {
        localStorage.setItem(MODEL_STORAGE_KEY, effect.json);
      } catch {
        // Quota exceeded or storage unavailable — keep in-memory state working.
      }
      break;
    case "load_sample":
      effectHandlers.loadSample();
      break;
    case "open_file_dialog":
      effectHandlers.openFileDialog();
      break;
    case "save_file_dialog":
      effectHandlers.saveFileDialog(effect.yaml);
      break;
    case "write_file":
      effectHandlers.writeFile(effect.yaml);
      break;
    case "clear_file_handle":
      effectHandlers.clearFileHandle();
      break;
  }
}

/**
 * Send one `AppEvent` to `ichor`'s `handle()` entry point, atomically replace
 * the snapshot, notify React subscribers, and execute requested effects.
 */
export function dispatch(event: AppEvent): void {
  if (!initialized) {
    console.warn("[glue] dispatch called before initWasm() completed:", event);
    return;
  }

  let parsed: unknown;
  try {
    const raw = rustHandle(
      JSON.stringify(snapshot.model),
      JSON.stringify(event),
    );
    parsed = JSON.parse(raw);
  } catch (err) {
    const message =
      err instanceof Error ? err.message : "Unexpected WASM bridge error";
    console.error("[glue] handle() failed:", err);
    snapshot = {
      ...snapshot,
      model: { ...snapshot.model, loading: false, error: message },
    };
    notify();
    return;
  }

  if (!isHandleResponse(parsed)) {
    console.error("[glue] Malformed handle() response:", parsed);
    snapshot = {
      ...snapshot,
      model: {
        ...snapshot.model,
        loading: false,
        error: "Unexpected response from ichor WASM backend.",
      },
    };
    notify();
    return;
  }

  snapshot = {
    model: parsed.model,
    layout: parsed.layout,
    nav: parsed.nav,
  };
  notify();

  for (const effect of parsed.effects) {
    executeEffect(effect);
  }
}

// ---------------------------------------------------------------------------
// Startup Hydration & Deprecated Legacy localStorage Migration
// ---------------------------------------------------------------------------

function readLegacyCustomColors(): ColorMap | null {
  try {
    const raw = localStorage.getItem(STORAGE_KEY_CUSTOM);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as Record<string, unknown>;
    if (
      parsed &&
      typeof parsed === "object" &&
      COLOR_VARIABLES.every((v) => typeof parsed[v] === "string")
    ) {
      return parsed as unknown as ColorMap;
    }
  } catch {
    /* ignore corrupted legacy value */
  }
  return null;
}

/**
 * @deprecated Temporary one-time migration from legacy per-key localStorage
 * entries (`taskman_workspace`, `taskman_theme`, `taskman_custom_colors`,
 * `taskman_display_tz`) into the unified versioned `taskman_model` payload.
 * This migration glue will be deprecated and removed in a future release.
 */
export function migrateLegacyLocalStorage(): boolean {
  let workspace: string | null;
  let themeRaw: string | null;
  let displayTz: string | null;

  try {
    workspace = localStorage.getItem(LEGACY_WORKSPACE_KEY);
    themeRaw = localStorage.getItem(STORAGE_KEY_THEME);
    displayTz = localStorage.getItem(LEGACY_DISPLAY_TZ_KEY);
  } catch {
    return false;
  }

  const customColors = readLegacyCustomColors();
  const hasLegacyData = Boolean(
    workspace || themeRaw || customColors || displayTz,
  );
  if (!hasLegacyData) {
    return false;
  }

  console.warn(
    "[taskman][deprecated] Migrating legacy localStorage keys into " +
      `${MODEL_STORAGE_KEY}. This glue migration function will be removed ` +
      "in a future release.",
  );

  if (customColors) {
    dispatch({ type: "save_custom_theme", colors: customColors });
  }
  if (themeRaw) {
    const known = THEMES.find((t) => t.id === themeRaw);
    if (known) {
      dispatch({ type: "switch_theme", id: known.id as ThemeId });
    } else if (themeRaw === "custom" && customColors) {
      dispatch({ type: "switch_theme", id: "custom" as ActiveTheme });
    }
  }
  if (displayTz && displayTz.trim()) {
    dispatch({ type: "set_display_time_zone", time_zone: displayTz });
  }

  if (workspace) {
    dispatch({ type: "load_yaml", yaml: workspace, is_sample: false });
  } else {
    dispatch({ type: "hydrate_empty" });
  }

  return true;
}

/**
 * Hydrate `snapshot` from `taskman_model`, fall back to the deprecated legacy
 * migration if present, or request the bundled sample on first visit.
 */
export function hydrateStartup(): void {
  dispatch({ type: "set_now", epoch_ms: Date.now() });

  let saved: string | null;
  try {
    saved = localStorage.getItem(MODEL_STORAGE_KEY);
  } catch {
    saved = null;
  }

  if (saved) {
    dispatch({ type: "hydrate", json: saved });
    return;
  }

  if (migrateLegacyLocalStorage()) {
    return;
  }

  dispatch({ type: "hydrate_empty" });
}
