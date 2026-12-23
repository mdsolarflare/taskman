import { useEffect, useMemo, useRef } from "react";
import type { Graph, NavEntry, NavFilter } from "../types/graph.ts";

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

// Indentation per tree depth level
const DEPTH_INDENT = 16;

// Base padding before any indentation
const BASE_PADDING = 12;

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

interface NavigationPanelProps {
  graph: Graph;
  navEntries: NavEntry[];
  navFilter: NavFilter;
  onNavFilterChange: (filter: NavFilter) => void;
  selectedNodeId: number | null;
  onNodeSelect: (nodeId: number) => void;
  isOpen: boolean;
  colors: Record<string, string>;
}

// ---------------------------------------------------------------------------
// Component
// ---------------------------------------------------------------------------

export default function NavigationPanel({
  graph,
  navEntries,
  navFilter,
  onNavFilterChange,
  selectedNodeId,
  onNodeSelect,
  isOpen,
  colors,
}: NavigationPanelProps) {
  const nodeRefs = useRef<Record<number, HTMLButtonElement | null>>({});
  const nodeMap = useMemo(
    () => new Map(graph.nodes.map((n) => [n.id, n])),
    [graph.nodes],
  );

  // Scroll selected item into view when selection changes
  useEffect(() => {
    if (selectedNodeId != null && nodeRefs.current[selectedNodeId]) {
      nodeRefs.current[selectedNodeId]?.scrollIntoView({
        block: "nearest",
      });
    }
  }, [selectedNodeId]);

  const searchText = navFilter.search;
  const filterImportant = navFilter.important;
  const filterDeadline = navFilter.deadline;
  const filterDone = navFilter.done;

  const setSearchText = (search: string) =>
    onNavFilterChange({ ...navFilter, search });
  const setFilterImportant = (important: boolean) =>
    onNavFilterChange({ ...navFilter, important });
  const setFilterDeadline = (deadline: boolean) =>
    onNavFilterChange({ ...navFilter, deadline });
  const setFilterDone = (done: boolean) =>
    onNavFilterChange({ ...navFilter, done });

  const c = colors;

  // Active filter count (for showing clear button)
  const hasActiveFilters =
    searchText || filterImportant || filterDeadline || filterDone;

  return (
    <aside
      style={{
        width: isOpen ? 240 : 0,
        minWidth: isOpen ? 240 : 0,
        height: "100%",
        background: c["--bg-secondary"],
        borderLeft: isOpen
          ? `1px solid ${c["--border-color"]}`
          : "1px solid transparent",
        display: "flex",
        flexDirection: "column",
        transition:
          "width 0.2s ease, min-width 0.2s ease, border-color 0.2s ease",
        overflow: "hidden",
        flexShrink: 0,
      }}
    >
      {/* Header */}
      <div
        style={{
          height: 40,
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          padding: "0 12px",
          borderBottom: `1px solid ${c["--border-color"]}`,
          flexShrink: 0,
        }}
      >
        <span
          style={{
            fontSize: 11,
            fontWeight: 600,
            color: c["--text-secondary"],
            textTransform: "uppercase",
            letterSpacing: 0.5,
            whiteSpace: "nowrap",
            opacity: isOpen ? 1 : 0,
            transition: "opacity 0.15s ease",
          }}
        >
          Tasks
        </span>
      </div>

      {/* Filters */}
      <div
        style={{
          padding: "4px 8px",
          display: "flex",
          flexDirection: "column",
          gap: 4,
          borderBottom: `1px solid ${c["--border-color"]}`,
          flexShrink: 0,
        }}
      >
        {/* Search input */}
        <div
          style={{
            position: "relative",
            display: "flex",
            alignItems: "center",
          }}
        >
          <input
            type="text"
            placeholder="Search…"
            value={searchText}
            onChange={(e) => setSearchText(e.target.value)}
            style={{
              width: "100%",
              padding: "4px 24px 4px 8px",
              fontSize: 12,
              fontFamily: "system-ui, -apple-system, sans-serif",
              color: c["--text-primary"],
              background: c["--bg-primary"],
              border: `1px solid ${c["--border-color"]}`,
              borderRadius: 4,
              outline: "none",
              boxSizing: "border-box",
            }}
          />
          {/* Clear search button */}
          {searchText && (
            <button
              type="button"
              onClick={() => setSearchText("")}
              aria-label="Clear search"
              title="Clear search"
              style={{
                position: "absolute",
                right: 4,
                top: "50%",
                transform: "translateY(-50%)",
                width: 16,
                height: 16,
                display: "flex",
                alignItems: "center",
                justifyContent: "center",
                background: "transparent",
                border: "none",
                borderRadius: 2,
                cursor: "pointer",
                fontSize: 10,
                color: c["--text-secondary"],
                lineHeight: 1,
              }}
            >
              ✕
            </button>
          )}
        </div>

        {/* Toggle buttons */}
        <div style={{ display: "flex", gap: 4 }}>
          <ToggleBtn
            active={filterImportant}
            onClick={() => setFilterImportant(!filterImportant)}
            label="!"
            title="Filter important tasks"
            colors={c}
          />
          <ToggleBtn
            active={filterDeadline}
            onClick={() => setFilterDeadline(!filterDeadline)}
            label="⏱"
            title="Filter near-deadline / overdue tasks"
            colors={c}
          />
          <ToggleBtn
            active={filterDone}
            onClick={() => setFilterDone(!filterDone)}
            label="✓"
            title="Hide completed tasks"
            colors={c}
          />
        </div>
      </div>

      {/* Node list */}
      <div
        style={{
          flex: 1,
          overflowY: "auto",
          overflowX: "hidden",
          padding: "4px 0",
        }}
      >
        {navEntries.map(({ id, depth, deadline_status: deadlineStatus }) => {
          const node = nodeMap.get(id);
          if (!node) return null;
          const isSelected = selectedNodeId === node.id;
          const baseIndent = BASE_PADDING + depth * DEPTH_INDENT;
          const borderLeftWidth = isSelected ? 3 : depth > 0 ? 1 : 0;
          const paddingLeft = Math.max(0, baseIndent - borderLeftWidth);

          return (
            <button
              key={node.id}
              type="button"
              ref={(el) => {
                nodeRefs.current[node.id] = el;
              }}
              onClick={() => onNodeSelect(node.id)}
              style={{
                display: "flex",
                alignItems: "center",
                width: "100%",
                paddingTop: 6,
                paddingBottom: 6,
                paddingLeft,
                paddingRight: BASE_PADDING,
                fontSize: 13,
                fontFamily: "system-ui, -apple-system, sans-serif",
                color: isSelected ? c["--text-primary"] : c["--text-secondary"],
                background: isSelected ? c["--bg-primary"] : "transparent",
                borderTop: "none",
                borderRight: "none",
                borderBottom: "none",
                borderLeftStyle: borderLeftWidth > 0 ? "solid" : "none",
                borderLeftWidth,
                borderLeftColor: isSelected
                  ? c["--accent"]
                  : depth > 0
                    ? c["--border-color"]
                    : "transparent",
                textAlign: "left",
                cursor: "pointer",
                borderRadius: 0,
                transition: "background 0.1s, color 0.1s",
                whiteSpace: "nowrap",
                overflow: "hidden",
                textOverflow: "ellipsis",
                boxSizing: "border-box",
              }}
              onMouseEnter={(e) => {
                if (!isSelected) {
                  e.currentTarget.style.background = c["--bg-primary"];
                }
              }}
              onMouseLeave={(e) => {
                if (!isSelected) {
                  e.currentTarget.style.background = "transparent";
                }
              }}
            >
              {/* Deadline indicator dot */}
              {deadlineStatus !== "ok" && (
                <span
                  style={{
                    display: "inline-block",
                    width: 6,
                    height: 6,
                    borderRadius: "50%",
                    marginRight: 4,
                    flexShrink: 0,
                    background: c["--semantic-overdue"],
                    opacity: deadlineStatus === "overdue" ? 1 : 0.5,
                  }}
                />
              )}

              {/* Important indicator */}
              {node.important && (
                <span
                  style={{
                    fontSize: 11,
                    fontWeight: 700,
                    marginRight: 2,
                    flexShrink: 0,
                    color: c["--semantic-overdue"],
                  }}
                >
                  !
                </span>
              )}

              {/* Node name */}
              <span
                style={{
                  overflow: "hidden",
                  textOverflow: "ellipsis",
                  textDecoration: node.done ? "line-through" : "none",
                  opacity: node.done ? 0.5 : 1,
                }}
              >
                {node.name}
              </span>
            </button>
          );
        })}
      </div>

      {/* Footer with count */}
      <div
        style={{
          height: 24,
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          padding: "0 12px",
          borderTop: `1px solid ${c["--border-color"]}`,
          flexShrink: 0,
        }}
      >
        <span
          style={{
            fontSize: 10,
            color: c["--text-secondary"],
            opacity: hasActiveFilters ? 1 : 0.6,
          }}
        >
          {navEntries.length} / {graph.nodes.length} tasks
        </span>
      </div>
    </aside>
  );
}

// ---------------------------------------------------------------------------
// Sub-components
// ---------------------------------------------------------------------------

function ToggleBtn({
  active,
  onClick,
  label,
  title,
  colors,
}: {
  active: boolean;
  onClick: () => void;
  label: string;
  title: string;
  colors: Record<string, string>;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      title={title}
      style={{
        padding: "3px 6px",
        fontSize: 11,
        fontFamily: "system-ui, -apple-system, sans-serif",
        fontWeight: active ? 700 : 500,
        color: active ? colors["--accent"] : colors["--text-secondary"],
        background: active ? colors["--bg-primary"] : "transparent",
        border: `1px solid ${
          active ? colors["--accent"] : colors["--border-color"]
        }`,
        borderRadius: 3,
        cursor: "pointer",
        transition: "all 0.1s",
        lineHeight: 1,
      }}
      onMouseEnter={(e) => {
        if (!active) {
          e.currentTarget.style.background = colors["--bg-primary"];
        }
      }}
      onMouseLeave={(e) => {
        if (!active) {
          e.currentTarget.style.background = "transparent";
        }
      }}
    >
      {label}
    </button>
  );
}
