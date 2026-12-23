import {
  useCallback,
  useEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import GraphRenderer from "./components/GraphRenderer.tsx";
import EditNodeModal from "./components/EditNodeModal.tsx";
import { browserTimeZone } from "./hooks/useDisplayTimeZone.ts";
import DeleteNodeDialog from "./components/DeleteNodeDialog.tsx";
import type { EdgeArrowStyle, GraphNode, NavFilter } from "./types/graph.ts";
import {
  dispatch,
  getSnapshot,
  hydrateStartup,
  setEffectHandlers,
  subscribe,
} from "./glue.ts";
import ThemeModal from "./components/ThemeModal.tsx";
import NavigationPanel from "./components/NavigationPanel.tsx";
import {
  applyThemeToDom,
  type ColorMap,
  getThemeLabel,
  injectCustomStyle,
  readCurrentColors,
  removeCustomStyle,
} from "./hooks/useTheme.ts";
import { useAutoSave } from "./hooks/useAutoSave.ts";
import { usePWA } from "./hooks/usePWA.ts";
import "./themes.css";

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

const SAMPLE_URL = "./sample.yaml";

const EDGE_ARROW_OPTIONS: {
  style: EdgeArrowStyle;
  label: string;
  symbol: string;
}[] = [
  { style: "right", label: "Right", symbol: "→" },
  { style: "left", label: "Left", symbol: "←" },
  { style: "both", label: "Both", symbol: "↔" },
  { style: "none", label: "None", symbol: "—" },
];

// ---------------------------------------------------------------------------
// Component
// ---------------------------------------------------------------------------

function App() {
  const { model, layout, nav } = useSyncExternalStore(subscribe, getSnapshot);

  // Ephemeral UI-only state (not domain data).
  const [menuOpen, setMenuOpen] = useState(false);
  const [showHelp, setShowHelp] = useState(false);
  const [confirmLoadSample, setConfirmLoadSample] = useState(false);
  const [editingNodeId, setEditingNodeId] = useState<number | null>(null);
  const [isCreating, setIsCreating] = useState(false);
  const [addParentId, setAddParentId] = useState<number | undefined>(undefined);
  const [deletingNodeId, setDeletingNodeId] = useState<number | null>(null);
  const [showThemeModal, setShowThemeModal] = useState(false);
  const [navOpen, setNavOpen] = useState(true);
  const [centerRequest, setCenterRequest] = useState<{
    nodeId: number;
    nonce: number;
  } | null>(null);
  const centerNonceRef = useRef(0);
  const [centerResetKey, setCenterResetKey] = useState(0);
  const menuContainerRef = useRef<HTMLDivElement>(null);

  const pwa = usePWA();
  const autoSave = useAutoSave();
  const autoSaveRef = useRef(autoSave);
  useEffect(() => {
    autoSaveRef.current = autoSave;
  }, [autoSave]);

  const activeTheme = model.theme.active;
  const activeThemeLabel = getThemeLabel(activeTheme);
  const hasCustomTheme = model.theme.custom_colors != null;
  const displayTimeZone = model.display_time_zone ?? browserTimeZone();
  const displayTimeZoneIsCustom = model.display_time_zone != null;

  const [themeColors, setThemeColors] = useState<ColorMap>(readCurrentColors);

  // Apply ichor's theme state to the DOM whenever it changes.
  useEffect(() => {
    if (activeTheme === "custom" && model.theme.custom_colors) {
      injectCustomStyle(model.theme.custom_colors);
      applyThemeToDom("custom");
    } else {
      removeCustomStyle();
      applyThemeToDom(activeTheme === "custom" ? "banana-crisis" : activeTheme);
    }
    const timer = setTimeout(() => {
      setThemeColors(readCurrentColors());
    }, 0);
    return () => clearTimeout(timer);
  }, [activeTheme, model.theme.custom_colors]);

  // Register effect handlers once, then hydrate from storage / legacy keys / sample.
  useEffect(() => {
    setEffectHandlers({
      loadSample: () => {
        fetch(SAMPLE_URL)
          .then((res) => {
            if (!res.ok) throw new Error(`HTTP ${res.status}`);
            return res.text();
          })
          .then((yaml) => {
            setCenterResetKey((k) => k + 1);
            dispatch({ type: "load_yaml", yaml, is_sample: true });
          })
          .catch((err) => {
            dispatch({
              type: "load_sample_failed",
              message: err instanceof Error ? err.message : "Unknown error",
            });
          });
      },
      openFileDialog: () => {
        void (async () => {
          let result;
          try {
            result = await autoSaveRef.current.openFile();
          } catch (err) {
            dispatch({
              type: "file_save_failed",
              message:
                err instanceof Error ? err.message : "Failed to open file",
            });
            return;
          }

          if (result.status === "opened") {
            setCenterResetKey((k) => k + 1);
            dispatch({
              type: "load_yaml",
              yaml: result.text,
              file_name: result.fileName,
              is_sample: false,
            });
            return;
          }

          if (result.status === "cancelled") {
            return;
          }

          // Fallback: legacy file input (no auto-save handle tracking).
          const input = document.createElement("input");
          input.type = "file";
          input.accept = ".yaml,.yml";
          input.onchange = async (e: Event) => {
            const file = (e.target as HTMLInputElement).files?.[0];
            if (!file) return;
            try {
              const fallbackText = await file.text();
              await autoSaveRef.current.clearHandle();
              dispatch({ type: "file_handle_cleared" });
              setCenterResetKey((k) => k + 1);
              dispatch({
                type: "load_yaml",
                yaml: fallbackText,
                file_name: file.name,
                is_sample: false,
              });
            } catch (err) {
              dispatch({
                type: "file_save_failed",
                message:
                  err instanceof Error ? err.message : "Failed to read file",
              });
            }
          };
          input.click();
        })();
      },
      saveFileDialog: (yaml: string) => {
        void autoSaveRef.current.saveAs(yaml).catch((err) => {
          dispatch({
            type: "file_save_failed",
            message: err instanceof Error ? err.message : "Failed to save file",
          });
        });
      },
      writeFile: (yaml: string) => {
        autoSaveRef.current.scheduleSave(yaml);
      },
      clearFileHandle: () => {
        void autoSaveRef.current.clearHandle();
      },
    });

    hydrateStartup();

    const timer = setInterval(() => {
      dispatch({ type: "set_now", epoch_ms: Date.now() });
    }, 60_000);
    return () => clearInterval(timer);
  }, []);

  // Keep ichor's file_name synced when FS Access API acquires a handle.
  useEffect(() => {
    if (autoSave.fileName && autoSave.fileName !== model.file_name) {
      dispatch({
        type: "file_handle_associated",
        file_name: autoSave.fileName,
      });
    }
  }, [autoSave.fileName, model.file_name]);

  // Keep <meta name="theme-color"> synced to the active theme.
  useEffect(() => {
    const bg = themeColors["--bg-secondary"];
    if (!bg) return;
    let meta = document.querySelector<HTMLMetaElement>(
      'meta[name="theme-color"]',
    );
    if (!meta) {
      meta = document.createElement("meta");
      meta.name = "theme-color";
      document.head.appendChild(meta);
    }
    meta.content = bg;
  }, [themeColors]);

  // Dismiss sandwich menu on outside click or Escape.
  useEffect(() => {
    if (!menuOpen) return;
    const onPointerDown = (e: MouseEvent) => {
      const target = e.target;
      if (
        target instanceof Node &&
        !menuContainerRef.current?.contains(target)
      ) {
        setMenuOpen(false);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setMenuOpen(false);
    };
    globalThis.addEventListener("mousedown", onPointerDown);
    globalThis.addEventListener("keydown", onKeyDown);
    return () => {
      globalThis.removeEventListener("mousedown", onPointerDown);
      globalThis.removeEventListener("keydown", onKeyDown);
    };
  }, [menuOpen]);

  // Derived color map for inline-styled components.
  const c = themeColors;

  // Selection from navigation panel (select + center with fresh nonce)
  const handleNavNodeSelect = useCallback((nodeId: number) => {
    dispatch({ type: "select_node", id: nodeId });
    centerNonceRef.current += 1;
    setCenterRequest({ nodeId, nonce: centerNonceRef.current });
  }, []);

  // Selection from graph view
  const handleGraphNodeSelect = useCallback((nodeId: number | null) => {
    dispatch({ type: "select_node", id: nodeId ?? undefined });
  }, []);

  const handleNodeToggle = useCallback((nodeId: number, collapsed: boolean) => {
    dispatch({ type: "toggle_collapse", id: nodeId, collapsed });
  }, []);

  const handleNavFilterChange = useCallback((filter: NavFilter) => {
    dispatch({ type: "set_nav_filter", filter });
  }, []);

  const handleFileOpen = () => {
    setMenuOpen(false);
    dispatch({ type: "request_open_file" });
  };

  const handleFileNew = () => {
    setMenuOpen(false);
    setCenterResetKey((k) => k + 1);
    dispatch({ type: "new_workspace" });
  };

  const handleLoadSample = () => {
    setMenuOpen(false);
    if (autoSave.fileName || model.file_name) {
      setConfirmLoadSample(true);
      return;
    }
    dispatch({ type: "request_load_sample" });
  };

  const handleConfirmLoadSample = () => {
    setConfirmLoadSample(false);
    dispatch({ type: "request_load_sample" });
  };

  useEffect(() => {
    if (!confirmLoadSample) return;
    const handler = (e: KeyboardEvent) => {
      if (e.key === "Escape") setConfirmLoadSample(false);
    };
    globalThis.addEventListener("keydown", handler);
    return () => globalThis.removeEventListener("keydown", handler);
  }, [confirmLoadSample]);

  useEffect(() => {
    if (!showHelp) return;
    const handler = (e: KeyboardEvent) => {
      if (e.key === "Escape") setShowHelp(false);
    };
    globalThis.addEventListener("keydown", handler);
    return () => globalThis.removeEventListener("keydown", handler);
  }, [showHelp]);

  const handleFileSaveAs = () => {
    setMenuOpen(false);
    dispatch({ type: "request_save_as" });
  };

  const handleDismissHelp = () => {
    setShowHelp(false);
  };

  const handleNodeEdit = useCallback((nodeId: number) => {
    setEditingNodeId(nodeId);
  }, []);

  const handleNodeAdd = useCallback((parentId: number = -1) => {
    setIsCreating(true);
    setAddParentId(parentId === -1 ? undefined : parentId);
    setEditingNodeId(0);
  }, []);

  const handleNodeSave = useCallback(
    (updated: GraphNode) => {
      const nodeInput = {
        name: updated.name,
        details: updated.details,
        deadline: updated.deadline,
        important: updated.important,
        done: updated.done,
        subtask_ids: updated.subtask_ids,
      };
      if (isCreating) {
        dispatch({
          type: "add_node",
          parent_id: addParentId,
          node: nodeInput,
        });
      } else {
        dispatch({ type: "update_node", id: updated.id, node: nodeInput });
      }
      setEditingNodeId(null);
      setIsCreating(false);
      setAddParentId(undefined);
    },
    [isCreating, addParentId],
  );

  const handleNodeCancelEdit = useCallback(() => {
    setEditingNodeId(null);
    setIsCreating(false);
    setAddParentId(undefined);
  }, []);

  const handleNodeDeleteRequest = useCallback((nodeId: number) => {
    setDeletingNodeId(nodeId);
  }, []);

  const handleNodeDeleteConfirm = useCallback(() => {
    if (deletingNodeId !== null) {
      dispatch({ type: "delete_node", id: deletingNodeId });
    }
    setDeletingNodeId(null);
  }, [deletingNodeId]);

  const handleNodeDeleteCancel = useCallback(() => {
    setDeletingNodeId(null);
  }, []);

  // -----------------------------------------------------------------------
  // Render
  // -----------------------------------------------------------------------

  const state = {
    graph: model.graph,
    loading: model.loading,
    error: model.error ?? null,
  };
  const selectedNodeId = model.selected_node_id ?? null;
  const anyModalOpen =
    menuOpen ||
    showHelp ||
    confirmLoadSample ||
    editingNodeId !== null ||
    deletingNodeId !== null ||
    showThemeModal;

  /* MenuItem style - uses theme colors */
  const menuItemStyle: React.CSSProperties = {
    display: "flex",
    alignItems: "center",
    width: "100%",
    padding: "7px 12px",
    fontSize: 13,
    fontFamily: "system-ui, -apple-system, sans-serif",
    color: c["--text-primary"],
    background: "transparent",
    border: "none",
    textAlign: "left",
    cursor: "pointer",
    borderRadius: 0,
    transition: "background 0.1s",
  };

  return (
    <div
      style={{
        display: "flex",
        flexDirection: "column",
        height: "100svh",
        width: "100vw",
        overflow: "hidden",
        background: c["--bg-primary"],
        fontFamily: "system-ui, -apple-system, sans-serif",
      }}
    >
      {/* ─── Top Bar (Sandwich Menu) ─── */}
      <header
        style={{
          height: "calc(48px + env(safe-area-inset-top))",
          display: "flex",
          alignItems: "center",
          padding: "env(safe-area-inset-top) 12px 0",
          background: c["--bg-secondary"],
          borderBottom: `1px solid ${c["--border-color"]}`,
          zIndex: 50,
          flexShrink: 0,
          gap: 8,
        }}
      >
        {/* Sandwich menu button */}
        <div ref={menuContainerRef} style={{ position: "relative" }}>
          <button
            type="button"
            onClick={() => setMenuOpen((o) => !o)}
            title="Menu"
            style={{
              width: 32,
              height: 32,
              display: "flex",
              alignItems: "center",
              justifyContent: "center",
              background: menuOpen ? c["--bg-primary"] : "transparent",
              border: "none",
              borderRadius: 6,
              cursor: "pointer",
              fontSize: 18,
              color: c["--text-primary"],
              transition: "background 0.15s",
            }}
            onMouseEnter={(e) => {
              if (!menuOpen) {
                e.currentTarget.style.background = c["--bg-primary"];
              }
            }}
            onMouseLeave={(e) => {
              if (!menuOpen) {
                e.currentTarget.style.background = "transparent";
              }
            }}
          >
            <svg
              width="18"
              height="18"
              viewBox="0 0 18 18"
              fill="none"
              stroke="currentColor"
              strokeWidth="1.5"
              strokeLinecap="round"
            >
              <line x1="3" y1="5" x2="15" y2="5" />
              <line x1="3" y1="9" x2="15" y2="9" />
              <line x1="3" y1="13" x2="15" y2="13" />
            </svg>
          </button>

          {/* Dropdown menu */}
          {menuOpen && (
            <div
              style={{
                position: "absolute",
                top: "calc(100% + 4px)",
                left: 0,
                zIndex: 100,
                minWidth: 200,
                background: c["--bg-secondary"],
                border: `1px solid ${c["--border-color"]}`,
                borderRadius: 8,
                boxShadow: "0 8px 24px rgba(0,0,0,0.12)",
                overflow: "hidden",
              }}
            >
              <div
                style={{
                  padding: "8px 0",
                  borderBottom: `1px solid ${c["--border-color"]}`,
                }}
              >
                <div
                  style={{
                    padding: "4px 12px 6px",
                    fontSize: 11,
                    fontWeight: 600,
                    color: c["--text-secondary"],
                    textTransform: "uppercase",
                    letterSpacing: 0.5,
                  }}
                >
                  File
                </div>
                <button
                  type="button"
                  onClick={handleFileNew}
                  style={menuItemStyle}
                  onMouseEnter={(e) =>
                    (e.currentTarget.style.background = c["--bg-primary"])
                  }
                  onMouseLeave={(e) =>
                    (e.currentTarget.style.background = "transparent")
                  }
                >
                  <span
                    style={{
                      marginRight: 10,
                      opacity: 0.6,
                    }}
                  >
                    📄
                  </span>
                  New
                </button>
                <button
                  type="button"
                  onClick={handleFileOpen}
                  style={menuItemStyle}
                  onMouseEnter={(e) =>
                    (e.currentTarget.style.background = c["--bg-primary"])
                  }
                  onMouseLeave={(e) =>
                    (e.currentTarget.style.background = "transparent")
                  }
                >
                  <span
                    style={{
                      marginRight: 10,
                      opacity: 0.6,
                    }}
                  >
                    📂
                  </span>
                  Open
                </button>
                <button
                  type="button"
                  onClick={handleFileSaveAs}
                  style={menuItemStyle}
                  onMouseEnter={(e) =>
                    (e.currentTarget.style.background = c["--bg-primary"])
                  }
                  onMouseLeave={(e) =>
                    (e.currentTarget.style.background = "transparent")
                  }
                >
                  <span
                    style={{
                      marginRight: 10,
                      opacity: 0.6,
                    }}
                  >
                    💾
                  </span>
                  Save As…
                </button>
              </div>
              <div
                style={{
                  padding: "8px 0",
                  borderBottom: `1px solid ${c["--border-color"]}`,
                }}
              >
                <div
                  style={{
                    padding: "4px 12px 6px",
                    fontSize: 11,
                    fontWeight: 600,
                    color: c["--text-secondary"],
                    textTransform: "uppercase",
                    letterSpacing: 0.5,
                  }}
                >
                  Theme
                </div>
                <button
                  type="button"
                  onClick={() => {
                    setMenuOpen(false);
                    setShowThemeModal(true);
                  }}
                  style={menuItemStyle}
                  onMouseEnter={(e) =>
                    (e.currentTarget.style.background = c["--bg-primary"])
                  }
                  onMouseLeave={(e) =>
                    (e.currentTarget.style.background = "transparent")
                  }
                >
                  <span
                    style={{
                      marginRight: 10,
                      opacity: 0.6,
                    }}
                  >
                    🎨
                  </span>
                  {activeThemeLabel}
                </button>
              </div>
              <div
                style={{
                  padding: "8px 0",
                  borderBottom: `1px solid ${c["--border-color"]}`,
                }}
              >
                <div
                  style={{
                    padding: "4px 12px 6px",
                    fontSize: 11,
                    fontWeight: 600,
                    color: c["--text-secondary"],
                    textTransform: "uppercase",
                    letterSpacing: 0.5,
                  }}
                >
                  Edge Arrows
                </div>
                {EDGE_ARROW_OPTIONS.map(({ style, label, symbol }) => {
                  const active = model.edge_arrow_style === style;
                  return (
                    <button
                      key={style}
                      type="button"
                      aria-pressed={active}
                      onClick={() => {
                        dispatch({ type: "set_edge_arrow_style", style });
                        setMenuOpen(false);
                      }}
                      style={{
                        ...menuItemStyle,
                        justifyContent: "space-between",
                        fontWeight: active ? 600 : 400,
                        color: active ? c["--accent"] : c["--text-primary"],
                      }}
                      onMouseEnter={(e) =>
                        (e.currentTarget.style.background = c["--bg-primary"])
                      }
                      onMouseLeave={(e) =>
                        (e.currentTarget.style.background = "transparent")
                      }
                    >
                      <span>
                        <span
                          style={{
                            display: "inline-block",
                            width: 18,
                            marginRight: 8,
                            opacity: active ? 1 : 0.6,
                          }}
                        >
                          {symbol}
                        </span>
                        {label}
                      </span>
                      {active && <span aria-hidden="true">✓</span>}
                    </button>
                  );
                })}
              </div>
              <div style={{ padding: "8px 0" }}>
                <div
                  style={{
                    padding: "4px 12px 6px",
                    fontSize: 11,
                    fontWeight: 600,
                    color: c["--text-secondary"],
                    textTransform: "uppercase",
                    letterSpacing: 0.5,
                  }}
                >
                  Help
                </div>
                <button
                  type="button"
                  onClick={() => {
                    setMenuOpen(false);
                    setShowHelp(true);
                  }}
                  style={menuItemStyle}
                  onMouseEnter={(e) =>
                    (e.currentTarget.style.background = c["--bg-primary"])
                  }
                  onMouseLeave={(e) =>
                    (e.currentTarget.style.background = "transparent")
                  }
                >
                  <span
                    style={{
                      marginRight: 10,
                      opacity: 0.6,
                    }}
                  >
                    ❓
                  </span>
                  About
                </button>
                <button
                  type="button"
                  onClick={handleLoadSample}
                  style={menuItemStyle}
                  onMouseEnter={(e) =>
                    (e.currentTarget.style.background = c["--bg-primary"])
                  }
                  onMouseLeave={(e) =>
                    (e.currentTarget.style.background = "transparent")
                  }
                >
                  <span
                    style={{
                      marginRight: 10,
                      opacity: 0.6,
                    }}
                  >
                    📋
                  </span>
                  Load Sample
                </button>
                {pwa.canInstall && (
                  <button
                    type="button"
                    onClick={() => {
                      setMenuOpen(false);
                      pwa.promptInstall();
                    }}
                    style={menuItemStyle}
                    onMouseEnter={(e) =>
                      (e.currentTarget.style.background = c["--bg-primary"])
                    }
                    onMouseLeave={(e) =>
                      (e.currentTarget.style.background = "transparent")
                    }
                  >
                    <span
                      style={{
                        marginRight: 10,
                        opacity: 0.6,
                      }}
                    >
                      📥
                    </span>
                    Install Taskman…
                  </button>
                )}
              </div>
            </div>
          )}
        </div>

        {/* App title */}
        <span
          style={{
            fontSize: 15,
            fontWeight: 600,
            color: c["--text-primary"],
            letterSpacing: -0.3,
          }}
        >
          Taskman
        </span>

        <div
          style={{
            width: 1,
            height: 20,
            background: c["--border-color"],
            margin: "0 4px",
          }}
        />

        {/* File name + node status (left-aligned, fills space) */}
        <span
          style={{
            fontSize: 12,
            color: c["--text-secondary"],
            flex: 1,
            whiteSpace: "nowrap",
            overflow: "hidden",
            textOverflow: "ellipsis",
          }}
        >
          {state.loading ? (
            "Loading…"
          ) : state.graph ? (
            autoSave.fileName ? (
              `${autoSave.fileName} - ${state.graph.nodes.length} nodes`
            ) : (
              `${state.graph.nodes.length} nodes (unsaved)`
            )
          ) : state.error ? (
            <span style={{ color: c["--semantic-overdue"] }}>
              Error: {state.error}
            </span>
          ) : (
            "Ready"
          )}
        </span>

        {/* GitHub link */}
        <a
          href="https://github.com/mdsolarflare/taskman"
          target="_blank"
          rel="noopener noreferrer"
          title="View source on GitHub"
          style={{
            display: "flex",
            alignItems: "center",
            flexShrink: 0,
            color: c["--text-primary"],
            textDecoration: "none",
          }}
        >
          <svg
            width="16"
            height="16"
            viewBox="0 0 16 16"
            fill="currentColor"
            aria-hidden="true"
          >
            <path
              d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38
                0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13
                -.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87
                2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59
                .82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18
                1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44
                1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87
                3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01
                2.2 0 .21.15.46.55.38A8.013 8.013 0 0016 8c0-4.42-3.58-8-8-8z"
            />
          </svg>
        </a>

        {/* Auto-save status dot + toggle */}
        <div
          style={{
            display: "flex",
            alignItems: "center",
            gap: 4,
            flexShrink: 0,
          }}
        >
          {/* Status indicator dot */}
          <span
            title={autoSave.tooltip}
            style={{
              display: "inline-block",
              width: 8,
              height: 8,
              borderRadius: "50%",
              background:
                autoSave.saveStatus === "disabled"
                  ? c["--border-color"]
                  : autoSave.saveStatus === "unsupported" ||
                      autoSave.saveStatus === "error"
                    ? c["--semantic-overdue"]
                    : c["--text-primary"],
            }}
          />

          {/* Auto-save toggle switch */}
          <button
            type="button"
            title={autoSave.tooltip}
            onClick={() => autoSave.toggleAutoSave()}
            disabled={!autoSave.supported || !autoSave.fileName}
            style={{
              width: 32,
              height: 18,
              display: "flex",
              alignItems: "center",
              padding: "0 2px",
              background:
                autoSave.supported &&
                autoSave.autoSaveEnabled &&
                autoSave.fileName
                  ? c["--accent"]
                  : c["--border-color"],
              border: "none",
              borderRadius: 9,
              cursor:
                autoSave.supported && autoSave.fileName
                  ? "pointer"
                  : "not-allowed",
              transition: "background 0.15s",
              opacity: autoSave.supported && autoSave.fileName ? 1 : 0.4,
            }}
          >
            {/* Toggle knob */}
            <span
              style={{
                width: 14,
                height: 14,
                borderRadius: "50%",
                background: "#fff",
                transition: "transform 0.15s",
                transform: autoSave.autoSaveEnabled
                  ? "translateX(14px)"
                  : "translateX(0)",
              }}
            />
          </button>
        </div>

        {/* Nav panel toggle - right aligned */}
        <button
          type="button"
          onClick={() => setNavOpen((o) => !o)}
          title={navOpen ? "Close Navigation" : "Open Navigation"}
          style={{
            width: 32,
            height: 32,
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            background: "transparent",
            border: "none",
            borderRadius: 6,
            cursor: "pointer",
            fontSize: 16,
            color: c["--text-primary"],
            transition: "background 0.15s",
          }}
          onMouseEnter={(e) => {
            e.currentTarget.style.background = c["--bg-primary"];
          }}
          onMouseLeave={(e) => {
            e.currentTarget.style.background = "transparent";
          }}
        >
          <svg
            width="16"
            height="16"
            viewBox="0 0 16 16"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.5"
            strokeLinecap="round"
            strokeLinejoin="round"
          >
            <rect x="1" y="1" width="14" height="14" rx="2" />
            <line x1="9" y1="1" x2="9" y2="15" />
            <line x1="12" y1="5" x2="14" y2="5" />
            <line x1="12" y1="8" x2="14" y2="8" />
            <line x1="12" y1="11" x2="14" y2="11" />
          </svg>
        </button>
      </header>

      {/* Auto-save permission-pending resume banner */}
      {autoSave.permissionPending && autoSave.fileName && (
        <div
          role="status"
          style={{
            display: "flex",
            alignItems: "center",
            justifyContent: "space-between",
            gap: 12,
            padding: "6px 14px",
            background: c["--bg-secondary"],
            borderBottom: `1px solid ${c["--border-color"]}`,
            fontSize: 12,
            color: c["--text-primary"],
            flexShrink: 0,
          }}
        >
          <span>
            Auto-save paused for <strong>{autoSave.fileName}</strong> — click
            Resume to re-grant write access.
          </span>
          <div style={{ display: "flex", gap: 6, flexShrink: 0 }}>
            <button
              type="button"
              onClick={() => void autoSave.resumePermission()}
              style={{
                padding: "4px 10px",
                fontSize: 12,
                fontWeight: 500,
                background: c["--accent"],
                color: "#ffffff",
                border: "none",
                borderRadius: 4,
                cursor: "pointer",
              }}
            >
              Resume
            </button>
            <button
              type="button"
              onClick={() => {
                void autoSave.clearHandle();
                dispatch({ type: "file_handle_cleared" });
              }}
              style={{
                padding: "4px 10px",
                fontSize: 12,
                background: "transparent",
                color: c["--text-secondary"],
                border: `1px solid ${c["--border-color"]}`,
                borderRadius: 4,
                cursor: "pointer",
              }}
            >
              Disconnect
            </button>
          </div>
        </div>
      )}

      {/* ─── Main Content Area (Graph + Navigation) ─── */}
      <div
        style={{
          flex: 1,
          display: "flex",
          overflow: "hidden",
          position: "relative",
        }}
      >
        {/* Graph Canvas */}
        <main
          style={{
            flex: 1,
            position: "relative",
            overflow: "hidden",
            display: "flex",
            flexDirection: "column",
            alignItems: "center",
            justifyContent: "center",
            minWidth: 0,
          }}
        >
          {state.error && state.graph.nodes.length === 0 ? (
            // Full-screen error state only when no graph is loaded yet
            <div
              style={{
                display: "flex",
                flexDirection: "column",
                alignItems: "center",
                gap: 16,
                padding: 32,
                textAlign: "center",
                maxWidth: 500,
              }}
            >
              <div style={{ fontSize: 48 }}>⚠️</div>
              <h2
                style={{
                  fontSize: 18,
                  fontWeight: 600,
                  color: c["--text-primary"],
                }}
              >
                Something went wrong
              </h2>
              <p
                style={{
                  fontSize: 14,
                  color: c["--text-secondary"],
                  lineHeight: 1.6,
                }}
              >
                {state.error}
              </p>
              <div
                style={{
                  display: "flex",
                  gap: 8,
                  flexDirection: "column",
                  width: "100%",
                }}
              >
                <button
                  type="button"
                  onClick={handleLoadSample}
                  style={{
                    padding: "10px 20px",
                    fontSize: 14,
                    fontWeight: 500,
                    background: c["--accent"],
                    color: "#ffffff",
                    border: "none",
                    borderRadius: 6,
                    cursor: "pointer",
                    transition: "background 0.2s",
                  }}
                  onMouseEnter={(e) =>
                    (e.currentTarget.style.filter = "brightness(0.85)")
                  }
                  onMouseLeave={(e) => (e.currentTarget.style.filter = "none")}
                >
                  Try Loading Sample
                </button>
                <button
                  type="button"
                  onClick={handleFileOpen}
                  style={{
                    padding: "10px 20px",
                    fontSize: 14,
                    fontWeight: 500,
                    background: c["--bg-primary"],
                    color: c["--text-primary"],
                    border: `1px solid ${c["--border-color"]}`,
                    borderRadius: 6,
                    cursor: "pointer",
                    transition: "background 0.2s",
                  }}
                  onMouseEnter={(e) =>
                    (e.currentTarget.style.background = c["--border-color"])
                  }
                  onMouseLeave={(e) =>
                    (e.currentTarget.style.background = c["--bg-primary"])
                  }
                >
                  Open Your File
                </button>
                <button
                  type="button"
                  onClick={() => dispatch({ type: "dismiss_error" })}
                  style={{
                    padding: "10px 20px",
                    fontSize: 14,
                    fontWeight: 500,
                    background: "transparent",
                    color: c["--text-secondary"],
                    border: `1px solid ${c["--border-color"]}`,
                    borderRadius: 6,
                    cursor: "pointer",
                  }}
                >
                  Dismiss
                </button>
              </div>
            </div>
          ) : state.graph ? (
            <>
              {state.error && (
                <div
                  role="alert"
                  style={{
                    position: "absolute",
                    top: 52,
                    left: "50%",
                    transform: "translateX(-50%)",
                    zIndex: 40,
                    display: "flex",
                    alignItems: "center",
                    gap: 12,
                    maxWidth: "min(600px, calc(100% - 32px))",
                    padding: "8px 12px",
                    background: c["--bg-secondary"],
                    border: `1px solid ${c["--semantic-overdue"]}`,
                    borderRadius: 8,
                    boxShadow: "0 6px 20px rgba(0,0,0,0.16)",
                    fontSize: 13,
                    color: c["--text-primary"],
                  }}
                >
                  <span style={{ color: c["--semantic-overdue"] }}>⚠️</span>
                  <span style={{ flex: 1 }}>{state.error}</span>
                  <button
                    type="button"
                    onClick={() => dispatch({ type: "dismiss_error" })}
                    aria-label="Dismiss error"
                    style={{
                      padding: "4px 10px",
                      fontSize: 12,
                      background: "transparent",
                      color: c["--text-secondary"],
                      border: `1px solid ${c["--border-color"]}`,
                      borderRadius: 4,
                      cursor: "pointer",
                      flexShrink: 0,
                    }}
                  >
                    Dismiss
                  </button>
                </div>
              )}
              <GraphRenderer
                graph={state.graph}
                layout={layout}
                onNodeToggle={handleNodeToggle}
                onNodeEdit={handleNodeEdit}
                onDeleteNode={handleNodeDeleteRequest}
                onAddNode={handleNodeAdd}
                selectedNodeId={selectedNodeId}
                onNodeSelect={handleGraphNodeSelect}
                centerRequest={centerRequest}
                centerResetKey={centerResetKey}
                shortcutsEnabled={!anyModalOpen}
                displayTimeZone={displayTimeZone}
                edgeArrowStyle={model.edge_arrow_style}
              />
            </>
          ) : (
            // Briefly shown during initial load before sample/workspace restores
            <div
              style={{
                display: "flex",
                alignItems: "center",
                justifyContent: "center",
                color: c["--text-secondary"],
                fontSize: 13,
              }}
            >
              Loading...
            </div>
          )}

          {/* Loading overlay */}
          {state.loading && (
            <div
              style={{
                position: "absolute",
                inset: 0,
                display: "flex",
                alignItems: "center",
                justifyContent: "center",
                background: c["--backdrop"],
                zIndex: 30,
              }}
            >
              <div
                style={{
                  display: "flex",
                  flexDirection: "column",
                  alignItems: "center",
                  gap: 12,
                }}
              >
                <div
                  style={{
                    width: 32,
                    height: 32,
                    border: `3px solid ${c["--border-color"]}`,
                    borderTopColor: c["--accent"],
                    borderRadius: "50%",
                    animation: "spin 0.8s linear infinite",
                  }}
                />
                <span
                  style={{
                    fontSize: 13,
                    color: c["--text-secondary"],
                  }}
                >
                  Parsing YAML…
                </span>
              </div>
            </div>
          )}
        </main>

        {/* Right Navigation Panel */}
        {state.graph && (
          <NavigationPanel
            graph={state.graph}
            navEntries={nav}
            navFilter={model.nav_filter}
            onNavFilterChange={handleNavFilterChange}
            selectedNodeId={selectedNodeId}
            onNodeSelect={handleNavNodeSelect}
            isOpen={navOpen}
            colors={c}
          />
        )}
      </div>

      {/* ─── About / Help Modal ─── */}
      {showHelp && (
        <div
          style={{
            position: "fixed",
            inset: 0,
            zIndex: 200,
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            background: c["--backdrop"],
          }}
          onClick={handleDismissHelp}
        >
          <div
            style={{
              background: c["--bg-secondary"],
              borderRadius: 12,
              padding: "28px 32px",
              maxWidth: 420,
              width: "90%",
              boxShadow: "0 12px 40px rgba(0,0,0,0.2)",
            }}
            onClick={(e) => e.stopPropagation()}
          >
            <h2
              style={{
                margin: "0 0 8px",
                fontSize: 20,
                fontWeight: 600,
                color: c["--text-primary"],
              }}
            >
              About Taskman
            </h2>
            <p
              style={{
                margin: "0 0 16px",
                fontSize: 14,
                lineHeight: 1.6,
                color: c["--text-secondary"],
              }}
            >
              A local-first task graph engine built with Rust/WASM. Data is
              parsed by the Rust layer and rendered as an interactive graph in
              your browser.
            </p>
            <div
              style={{
                display: "flex",
                gap: 8,
                justifyContent: "flex-end",
              }}
            >
              <button
                type="button"
                onClick={handleDismissHelp}
                style={{
                  padding: "8px 20px",
                  fontSize: 13,
                  fontWeight: 500,
                  background: c["--accent"],
                  color: "#ffffff",
                  border: "none",
                  borderRadius: 6,
                  cursor: "pointer",
                }}
              >
                Got it
              </button>
            </div>
          </div>
        </div>
      )}

      {/* ─── Load Sample Confirmation Modal ─── */}
      {confirmLoadSample && (
        <div
          style={{
            position: "fixed",
            inset: 0,
            zIndex: 200,
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            background: c["--backdrop"],
          }}
          onClick={() => setConfirmLoadSample(false)}
        >
          <div
            style={{
              background: c["--bg-secondary"],
              borderRadius: 12,
              padding: "28px 32px",
              maxWidth: 420,
              width: "90%",
              boxShadow: "0 12px 40px rgba(0,0,0,0.2)",
            }}
            onClick={(e) => e.stopPropagation()}
          >
            <h2
              style={{
                margin: "0 0 8px",
                fontSize: 20,
                fontWeight: 600,
                color: c["--text-primary"],
              }}
            >
              Load sample graph?
            </h2>
            <p
              style={{
                margin: "0 0 20px",
                fontSize: 14,
                lineHeight: 1.6,
                color: c["--text-secondary"],
              }}
            >
              Loading the sample will replace your current view and disconnect{" "}
              <strong>
                {autoSave.fileName ?? model.file_name ?? "the linked file"}
              </strong>{" "}
              from auto-save. Your file on disk will not be modified.
            </p>
            <div
              style={{
                display: "flex",
                gap: 8,
                justifyContent: "flex-end",
              }}
            >
              <button
                type="button"
                onClick={() => setConfirmLoadSample(false)}
                style={{
                  padding: "8px 16px",
                  fontSize: 13,
                  fontWeight: 500,
                  background: "transparent",
                  color: c["--text-primary"],
                  border: `1px solid ${c["--border-color"]}`,
                  borderRadius: 6,
                  cursor: "pointer",
                }}
              >
                Cancel
              </button>
              <button
                type="button"
                onClick={handleConfirmLoadSample}
                style={{
                  padding: "8px 20px",
                  fontSize: 13,
                  fontWeight: 500,
                  background: c["--accent"],
                  color: "#ffffff",
                  border: "none",
                  borderRadius: 6,
                  cursor: "pointer",
                }}
              >
                Load Sample
              </button>
            </div>
          </div>
        </div>
      )}

      {/* ─── Edit/Create Node Modal ─── */}
      {editingNodeId !== null && state.graph && (
        <EditNodeModal
          node={
            isCreating
              ? {
                  id: 0,
                  name: "",
                  details: "",
                  deadline: "",
                  important: false,
                  subtask_ids: [],
                }
              : (state.graph.nodes.find(
                  (n: GraphNode) => n.id === editingNodeId,
                ) ?? state.graph.nodes[0])
          }
          allNodes={state.graph.nodes}
          onSave={handleNodeSave}
          onCancel={handleNodeCancelEdit}
          isCreate={isCreating}
          displayTimeZone={displayTimeZone}
          displayTimeZoneIsCustom={displayTimeZoneIsCustom}
          onDisplayTimeZoneChange={(tz) =>
            dispatch({
              type: "set_display_time_zone",
              time_zone: tz ?? undefined,
            })
          }
        />
      )}

      {/* ─── Delete Node Dialog ─── */}
      {deletingNodeId !== null && state.graph && (
        <DeleteNodeDialog
          nodeName={
            state.graph.nodes.find((n: GraphNode) => n.id === deletingNodeId)
              ?.name ?? ""
          }
          hasChildren={
            (state.graph.nodes.find((n: GraphNode) => n.id === deletingNodeId)
              ?.subtask_ids?.length ?? 0) > 0
          }
          parentCount={
            state.graph.nodes.find((n: GraphNode) => n.id === deletingNodeId)
              ?.parent_ids?.length ?? 0
          }
          isRoot={state.graph.root_ids.includes(deletingNodeId)}
          onConfirm={handleNodeDeleteConfirm}
          onCancel={handleNodeDeleteCancel}
        />
      )}

      {/* ─── Theme Modal ─── */}
      <ThemeModal
        isOpen={showThemeModal}
        onClose={() => setShowThemeModal(false)}
        onSaveCustom={(colors) =>
          dispatch({ type: "save_custom_theme", colors })
        }
        onSwitchTheme={(id) => dispatch({ type: "switch_theme", id })}
        activeTheme={activeTheme}
        hasCustom={hasCustomTheme}
        readCurrentColors={readCurrentColors}
      />

      {/* ─── PWA update toast ─── */}
      {pwa.waitingToReload && (
        <div
          style={{
            position: "fixed",
            bottom: 20,
            left: "50%",
            transform: "translateX(-50%)",
            zIndex: 300,
            display: "flex",
            alignItems: "center",
            gap: 12,
            padding: "10px 14px 10px 18px",
            background: c["--bg-secondary"],
            border: `1px solid ${c["--border-color"]}`,
            borderRadius: 10,
            boxShadow: "0 8px 24px rgba(0,0,0,0.18)",
            fontSize: 13,
            color: c["--text-primary"],
            fontFamily: "system-ui, -apple-system, sans-serif",
          }}
        >
          <span>A new version is ready.</span>
          <button
            type="button"
            onClick={pwa.applyUpdate}
            style={{
              padding: "6px 14px",
              fontSize: 13,
              fontWeight: 500,
              background: c["--accent"],
              color: "#ffffff",
              border: "none",
              borderRadius: 6,
              cursor: "pointer",
            }}
          >
            Reload
          </button>
        </div>
      )}

      {/* Spinner animation */}
      <style>
        {`
        @keyframes spin {
          to { transform: rotate(360deg); }
        }
      `}
      </style>
    </div>
  );
}

export default App;
