//! Input events representing user intents and external facts.

use serde::{Deserialize, Serialize};

use crate::model::{ActiveTheme, ColorMap, EdgeArrowStyle, NavFilter, NodeInput};

/// Every state transition enters [`crate::update`] as one `Event`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    /// Load persisted JSON state at startup (migrates older versions or sets `model.error`).
    Hydrate { json: String },
    /// No persisted state existed at startup; triggers loading the bundled sample.
    HydrateEmpty,
    /// Parse a YAML task document and replace the active graph.
    LoadYaml {
        yaml: String,
        #[serde(default)]
        file_name: Option<String>,
        #[serde(default)]
        is_sample: bool,
    },
    /// Report a failed sample load effect.
    LoadSampleFailed { message: String },
    /// Clear the workspace to an empty graph and disassociate any active file handle.
    NewWorkspace,
    /// Request loading the bundled sample YAML document.
    RequestLoadSample,
    /// Request opening a YAML file via the frontend's native/browser dialog.
    RequestOpenFile,
    /// Request saving the current graph via a Save As dialog.
    RequestSaveAs,
    /// Record the file name associated with the frontend's active file handle/path.
    FileHandleAssociated { file_name: String },
    /// Clear the file name after the frontend drops its file handle/path.
    FileHandleCleared,
    /// Report a failed file write/open/save effect.
    FileSaveFailed { message: String },
    /// Add a new node under `parent_id` (or as a root when `None`).
    AddNode {
        #[serde(default)]
        parent_id: Option<i64>,
        node: NodeInput,
    },
    /// Replace an existing node's editable fields, rebuilding adjacency and checking cycles.
    UpdateNode { id: i64, node: NodeInput },
    /// Delete a non-root node, remapping its children to all of its parents.
    DeleteNode { id: i64 },
    /// Collapse or expand a node's subtasks in the graph layout.
    ToggleCollapse { id: i64, collapsed: bool },
    /// Select (or clear selection for) a node.
    SelectNode {
        #[serde(default)]
        id: Option<i64>,
    },
    /// Update the navigation panel search and filter toggles.
    SetNavFilter { filter: NavFilter },
    /// Switch to a named theme (or `Custom` when custom colors exist).
    SwitchTheme { id: ActiveTheme },
    /// Save a custom 12-color palette and activate the custom theme.
    SaveCustomTheme { colors: ColorMap },
    /// Choose how edge arrowheads render in both UIs.
    SetEdgeArrowStyle { style: EdgeArrowStyle },
    /// Set or clear the display IANA time zone preference.
    SetDisplayTimeZone {
        #[serde(default)]
        time_zone: Option<String>,
    },
    /// Inject the current wall-clock timestamp (epoch ms) so `ichor` never reads a clock.
    SetNow { epoch_ms: i64 },
    /// Dismiss the current user-facing error message.
    DismissError,
}
