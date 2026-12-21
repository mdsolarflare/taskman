//! Output effects requested by [`crate::update`] and executed by the active frontend.

use serde::{Deserialize, Serialize};

/// Pure description of an I/O side effect the frontend should perform.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Effect {
    /// Save serialized versioned [`crate::Model`] JSON (localStorage on web, config file on native).
    Persist { json: String },
    /// Fetch or read the bundled `sample.yaml` and send back [`crate::Event::LoadYaml`].
    LoadSample,
    /// Open a native/browser file picker for `.yaml`/`.yml` and send back `LoadYaml`.
    OpenFileDialog,
    /// Open a Save As picker and write `yaml` to the selected file.
    SaveFileDialog { yaml: String },
    /// Schedule or perform a write of `yaml` to the currently associated file (no-op if none).
    WriteFile { yaml: String },
    /// Forget the currently associated file handle/path (e.g., on `NewWorkspace`).
    ClearFileHandle,
}
