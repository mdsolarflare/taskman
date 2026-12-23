//! Pure domain model types for Taskman.
//!
//! Plain data structs shared by native and web frontends. All mutation happens
//! through [`crate::update`].

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Current persisted [`Model`] schema version.
///
/// Bumping this constant requires adding a migration step in [`crate::update`].
pub const MODEL_VERSION: u32 = 1;

fn default_version() -> u32 {
    MODEL_VERSION
}

/// A node in the task graph with all its properties.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphNode {
    pub id: i64,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deadline: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub important: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub done: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtask_ids: Option<Vec<i64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_ids: Option<Vec<i64>>,
    /// Whether this node's subtasks are collapsed in the UI. Defaults to `false` (expanded).
    #[serde(default)]
    pub collapsed: bool,
}

/// Editable fields supplied when adding or updating a node.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeInput {
    pub name: String,
    #[serde(default)]
    pub details: Option<String>,
    #[serde(default)]
    pub deadline: Option<String>,
    #[serde(default)]
    pub important: Option<bool>,
    #[serde(default)]
    pub done: Option<bool>,
    #[serde(default)]
    pub subtask_ids: Option<Vec<i64>>,
}

/// A directed acyclic graph of task nodes.
///
/// Uses `BTreeMap` rather than `HashMap` so serialization and traversal order
/// are deterministic across runs and targets.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Graph {
    /// All nodes in the graph.
    pub nodes: Vec<GraphNode>,
    /// Adjacency list: parent_id -> ordered list of child_ids.
    pub adjacency: BTreeMap<i64, Vec<i64>>,
    /// Reverse adjacency: child_id -> ordered list of parent_ids.
    pub reverse_adjacency: BTreeMap<i64, Vec<i64>>,
    /// Sorted list of root node IDs (nodes with no parents).
    pub root_ids: Vec<i64>,
}

/// Navigation panel filter settings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NavFilter {
    #[serde(default)]
    pub search: String,
    #[serde(default)]
    pub important: bool,
    #[serde(default)]
    pub deadline: bool,
    /// When true, hides completed (`done == true`) nodes.
    #[serde(default)]
    pub done: bool,
}

/// Active theme selection (mirrors `frontend/src/hooks/themeConstants.ts`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ActiveTheme {
    #[default]
    BananaCrisis,
    ManhattanLagoon,
    BroodingBurg,
    CarbonNoir,
    MonochromeDystopia,
    Custom,
}

/// 12 semantic color tokens matching `frontend/src/themes.css`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColorMap {
    #[serde(rename = "--bg-primary")]
    pub bg_primary: String,
    #[serde(rename = "--bg-secondary")]
    pub bg_secondary: String,
    #[serde(rename = "--text-primary")]
    pub text_primary: String,
    #[serde(rename = "--text-secondary")]
    pub text_secondary: String,
    #[serde(rename = "--border-color")]
    pub border_color: String,
    #[serde(rename = "--accent")]
    pub accent: String,
    #[serde(rename = "--semantic-important")]
    pub semantic_important: String,
    #[serde(rename = "--semantic-important-stroke")]
    pub semantic_important_stroke: String,
    #[serde(rename = "--semantic-overdue")]
    pub semantic_overdue: String,
    #[serde(rename = "--grid-color")]
    pub grid_color: String,
    #[serde(rename = "--edge-color")]
    pub edge_color: String,
    #[serde(rename = "--backdrop")]
    pub backdrop: String,
}

/// Persisted theme choice and optional custom palette.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeState {
    #[serde(default)]
    pub active: ActiveTheme,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_colors: Option<ColorMap>,
}

/// Edge arrowhead rendering style shared across web and native UIs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeArrowStyle {
    /// Plain connecting curves with no arrowheads.
    None,
    /// Arrowhead pointing parent → child (default).
    #[default]
    Right,
    /// Arrowhead pointing child → parent.
    Left,
    /// Arrowheads on both ends.
    Both,
}

/// Deadline urgency bucket relative to `Model::now_epoch_ms`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeadlineStatus {
    Overdue,
    Near,
    #[default]
    Ok,
}

/// Root application state shared across native and web frontends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Model {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub graph: Graph,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_name: Option<String>,
    #[serde(default)]
    pub dirty: bool,
    #[serde(default)]
    pub loading: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected_node_id: Option<i64>,
    #[serde(default)]
    pub nav_filter: NavFilter,
    #[serde(default)]
    pub theme: ThemeState,
    #[serde(default)]
    pub edge_arrow_style: EdgeArrowStyle,
    /// User-chosen IANA zone (e.g. `"America/Los_Angeles"`), or `None` for OS/browser default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_time_zone: Option<String>,
    /// Current wall-clock instant (epoch ms) injected via [`crate::Event::SetNow`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub now_epoch_ms: Option<i64>,
    /// User-facing error text set by [`crate::update`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            version: MODEL_VERSION,
            graph: Graph::default(),
            file_name: None,
            dirty: false,
            loading: false,
            selected_node_id: None,
            nav_filter: NavFilter::default(),
            theme: ThemeState::default(),
            edge_arrow_style: EdgeArrowStyle::default(),
            display_time_zone: None,
            now_epoch_ms: None,
            error: None,
        }
    }
}
