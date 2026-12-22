//! WebAssembly JSON-in / JSON-out entry point.
//!
//! This is the only module in `ichor` allowed to use `#[cfg(target_arch)]`
//! or `#[wasm_bindgen]`.

use serde::Serialize;

use crate::effect::Effect;
use crate::event::Event;
use crate::layout::{LayoutConfig, LayoutResult, compute_layout};
use crate::model::Model;
use crate::nav::{NavEntry, build_nav_tree};
use crate::update::update;

#[derive(Serialize)]
struct HandleResponse {
    model: Model,
    effects: Vec<Effect>,
    layout: LayoutResult,
    nav: Vec<NavEntry>,
}

/// Pure JSON-in / JSON-out wrapper backing the WASM `handle()` export.
///
/// Exposed without `#[cfg(target_arch)]` so native tests exercise the exact
/// serialization contract used by the web frontend.
pub fn handle_json(model_json: &str, event_json: &str) -> String {
    let mut model = if model_json.trim().is_empty() || model_json.trim() == "{}" {
        Model::default()
    } else {
        match serde_json::from_str::<Model>(model_json) {
            Ok(m) => m,
            Err(e) => Model {
                error: Some(format!("Invalid model JSON: {e}")),
                ..Default::default()
            },
        }
    };

    let effects = match serde_json::from_str::<Event>(event_json) {
        Ok(event) => update(&mut model, event),
        Err(e) => {
            model.error = Some(format!("Invalid event JSON: {e}"));
            Vec::new()
        }
    };

    let layout = compute_layout(&model.graph, &LayoutConfig::default());
    let nav = build_nav_tree(&model.graph, &model.nav_filter, model.now_epoch_ms);
    let response = HandleResponse {
        model,
        effects,
        layout,
        nav,
    };

    serde_json::to_string(&response).unwrap_or_else(|e| {
        format!(
            r#"{{"model":{{"version":1,"graph":{{"nodes":[],"adjacency":{{}},"reverse_adjacency":{{}},"root_ids":[]}},"error":"Serialization error: {e}"}},"effects":[],"layout":{{"nodes":{{}},"edges":[],"bounds":{{"min_x":0,"min_y":0,"max_x":0,"max_y":0,"width":0,"height":0}}}},"nav":[]}}"#
        )
    })
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn handle(model_json: &str, event_json: &str) -> String {
    handle_json(model_json, event_json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handle_json_returns_model_effects_layout_nav() {
        let out = handle_json("{}", r#"{"type":"add_node","node":{"name":"Hello"}}"#);
        let parsed: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(parsed["model"]["graph"]["nodes"][0]["name"], "Hello");
        assert_eq!(parsed["effects"][0]["type"], "persist");
        assert_eq!(parsed["effects"][1]["type"], "write_file");
        assert!(parsed["layout"]["nodes"]["1"].is_object());
        assert_eq!(parsed["nav"][0]["id"], 1);
    }

    #[test]
    fn handle_json_surfaces_invalid_event_without_panic() {
        let out = handle_json("{}", r#"{"type":"does_not_exist"}"#);
        let parsed: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert!(
            parsed["model"]["error"]
                .as_str()
                .unwrap()
                .contains("Invalid event JSON")
        );
        assert_eq!(parsed["effects"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn handle_json_rejects_malformed_subtask_ids() {
        let out = handle_json(
            "{}",
            r#"{"type":"add_node","node":{"name":"Bad","subtask_ids":["not-an-int"]}}"#,
        );
        let parsed: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert!(
            parsed["model"]["error"]
                .as_str()
                .unwrap()
                .contains("Invalid event JSON")
        );
        assert!(parsed["effects"].as_array().unwrap().is_empty());
    }
}
