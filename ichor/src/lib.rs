//! Ichor: Pure Rust core for Taskman.
//!
//! Shared by both the native GPUI desktop frontend (direct [`update`] calls)
//! and the web/PWA frontend ([`wasm::handle`] over JSON).

pub mod effect;
pub mod event;
pub mod graph;
pub mod layout;
pub mod model;
pub mod nav;
pub mod update;
pub mod wasm;
pub mod yaml;

pub use effect::Effect;
pub use event::Event;
pub use model::{
    ActiveTheme, ColorMap, DeadlineStatus, EdgeArrowStyle, Graph, GraphNode, MODEL_VERSION, Model,
    NavFilter, NodeInput, ThemeState,
};
pub use update::update;
