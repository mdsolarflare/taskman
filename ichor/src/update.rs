//! The single mutation entry point for Taskman.
//!
//! Pure and deterministic: no I/O, no clock, no randomness, no panics on untrusted input.

use crate::effect::Effect;
use crate::event::Event;
use crate::model::{ActiveTheme, Graph, MODEL_VERSION, Model};

fn persist_effect(model: &Model) -> Option<Effect> {
    let mut snapshot = model.clone();
    // Never persist transient UI states across reloads.
    snapshot.loading = false;
    snapshot.error = None;
    serde_json::to_string(&snapshot)
        .ok()
        .map(|json| Effect::Persist { json })
}

fn persist_vec(model: &Model) -> Vec<Effect> {
    persist_effect(model).into_iter().collect()
}

fn after_graph_mutation(model: &mut Model) -> Vec<Effect> {
    model.error = None;
    model.dirty = true;
    let mut effects = persist_vec(model);
    match model.graph.to_yaml() {
        Ok(yaml) => effects.push(Effect::WriteFile { yaml }),
        Err(msg) => model.error = Some(msg),
    }
    effects
}

fn migrate_and_hydrate(json: &str) -> Result<Model, String> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("Failed to parse saved state: {e}"))?;

    let version = value
        .get("version")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| "Saved state is missing a numeric 'version' field.".to_string())?
        as u32;

    if version > MODEL_VERSION {
        return Err(format!(
            "Saved state version {version} is newer than supported version {MODEL_VERSION}."
        ));
    }

    // Future version migrations (e.g. 1 -> 2) live here.
    if version == 0 {
        return Err("Saved state version 0 is not supported.".to_string());
    }

    let mut hydrated: Model =
        serde_json::from_value(value).map_err(|e| format!("Invalid saved state schema: {e}"))?;
    hydrated.version = MODEL_VERSION;
    hydrated.loading = false;
    hydrated.error = None;
    // Always re-run graph invariants on load.
    hydrated.graph = Graph::try_from_nodes(hydrated.graph.nodes)?;
    if hydrated
        .selected_node_id
        .is_some_and(|id| hydrated.graph.get_node(id).is_none())
    {
        hydrated.selected_node_id = None;
    }
    Ok(hydrated)
}

/// Apply one [`Event`] to `model` and return the I/O [`Effect`]s the frontend must execute.
pub fn update(model: &mut Model, event: Event) -> Vec<Effect> {
    match event {
        Event::Hydrate { json } => match migrate_and_hydrate(&json) {
            Ok(hydrated) => {
                // Keep clock injected earlier in startup if the persisted state lacks one.
                let prev_now = model.now_epoch_ms;
                *model = hydrated;
                if model.now_epoch_ms.is_none() {
                    model.now_epoch_ms = prev_now;
                }
                Vec::new()
            }
            Err(msg) => {
                model.loading = false;
                model.error = Some(msg);
                Vec::new()
            }
        },

        Event::HydrateEmpty => {
            model.loading = true;
            model.error = None;
            vec![Effect::LoadSample]
        }

        Event::LoadYaml {
            yaml,
            file_name,
            is_sample,
        } => match Graph::from_yaml(&yaml) {
            Ok(graph) => {
                model.graph = graph;
                model.loading = false;
                model.error = None;
                model.dirty = false;
                model.selected_node_id = None;
                if let Some(name) = file_name {
                    model.file_name = Some(name);
                } else if is_sample {
                    model.file_name = None;
                }
                if is_sample {
                    vec![Effect::ClearFileHandle]
                } else {
                    persist_vec(model)
                }
            }
            Err(msg) => {
                model.loading = false;
                model.error = Some(msg);
                Vec::new()
            }
        },

        Event::LoadSampleFailed { message } => {
            model.loading = false;
            model.error = Some(format!("Failed to load sample: {message}"));
            Vec::new()
        }

        Event::NewWorkspace => {
            model.graph = Graph::default();
            model.file_name = None;
            model.dirty = false;
            model.loading = false;
            model.selected_node_id = None;
            model.error = None;
            let mut effects = vec![Effect::ClearFileHandle];
            effects.extend(persist_effect(model));
            effects
        }

        Event::RequestLoadSample => {
            model.loading = true;
            model.error = None;
            vec![Effect::LoadSample]
        }

        Event::RequestOpenFile => vec![Effect::OpenFileDialog],

        Event::RequestSaveAs => match model.graph.to_yaml() {
            Ok(yaml) => {
                model.error = None;
                let mut effects = persist_vec(model);
                effects.push(Effect::SaveFileDialog { yaml });
                effects
            }
            Err(msg) => {
                model.error = Some(msg);
                Vec::new()
            }
        },

        Event::FileHandleAssociated { file_name } => {
            model.file_name = Some(file_name);
            model.dirty = false;
            persist_vec(model)
        }

        Event::FileHandleCleared => {
            model.file_name = None;
            persist_vec(model)
        }

        Event::FileSaveFailed { message } => {
            model.error = Some(message);
            Vec::new()
        }

        Event::AddNode { parent_id, node } => match model.graph.add_node(parent_id, node) {
            Ok(new_id) => {
                model.selected_node_id = Some(new_id);
                after_graph_mutation(model)
            }
            Err(msg) => {
                model.error = Some(msg);
                Vec::new()
            }
        },

        Event::UpdateNode { id, node } => match model.graph.update_node(id, node) {
            Ok(()) => after_graph_mutation(model),
            Err(msg) => {
                model.error = Some(msg);
                Vec::new()
            }
        },

        Event::DeleteNode { id } => match model.graph.delete_node(id) {
            Ok(()) => {
                if model.selected_node_id == Some(id) {
                    model.selected_node_id = None;
                }
                after_graph_mutation(model)
            }
            Err(msg) => {
                model.error = Some(msg);
                Vec::new()
            }
        },

        Event::ToggleCollapse { id, collapsed } => {
            match model.graph.toggle_collapse(id, collapsed) {
                Ok(()) => persist_vec(model),
                Err(msg) => {
                    model.error = Some(msg);
                    Vec::new()
                }
            }
        }

        Event::SelectNode { id } => {
            model.selected_node_id = id.filter(|nid| model.graph.get_node(*nid).is_some());
            Vec::new()
        }

        Event::SetNavFilter { filter } => {
            model.nav_filter = filter;
            Vec::new()
        }

        Event::SwitchTheme { id } => {
            if id == ActiveTheme::Custom && model.theme.custom_colors.is_none() {
                return Vec::new();
            }
            model.theme.active = id;
            persist_vec(model)
        }

        Event::SaveCustomTheme { colors } => {
            model.theme.custom_colors = Some(colors);
            model.theme.active = ActiveTheme::Custom;
            persist_vec(model)
        }

        Event::SetEdgeArrowStyle { style } => {
            model.edge_arrow_style = style;
            persist_vec(model)
        }

        Event::SetDisplayTimeZone { time_zone } => {
            model.display_time_zone = time_zone.filter(|tz| !tz.trim().is_empty());
            persist_vec(model)
        }

        Event::SetNow { epoch_ms } => {
            model.now_epoch_ms = Some(epoch_ms);
            Vec::new()
        }

        Event::DismissError => {
            model.error = None;
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ColorMap, EdgeArrowStyle, NavFilter, NodeInput};

    fn sample_colors() -> ColorMap {
        ColorMap {
            bg_primary: "#111111".into(),
            bg_secondary: "#222222".into(),
            text_primary: "#ffffff".into(),
            text_secondary: "#aaaaaa".into(),
            border_color: "#333333".into(),
            accent: "#444444".into(),
            semantic_important: "#555555".into(),
            semantic_important_stroke: "#666666".into(),
            semantic_overdue: "#ff0000".into(),
            grid_color: "#181818".into(),
            edge_color: "#777777".into(),
            backdrop: "rgba(0,0,0,0.5)".into(),
        }
    }

    #[test]
    fn hydrate_empty_requests_sample() {
        let mut model = Model::default();
        let effects = update(&mut model, Event::HydrateEmpty);
        assert!(model.loading);
        assert_eq!(effects, vec![Effect::LoadSample]);
    }

    #[test]
    fn hydrate_invalid_or_future_version_sets_error_without_panic() {
        let mut model = Model::default();
        assert!(
            update(
                &mut model,
                Event::Hydrate {
                    json: "{bad".into()
                }
            )
            .is_empty()
        );
        assert!(model.error.is_some());

        let future = format!(r#"{{"version":{}}}"#, MODEL_VERSION + 1);
        let mut model = Model::default();
        assert!(update(&mut model, Event::Hydrate { json: future }).is_empty());
        assert!(model.error.unwrap().contains("newer"));
    }

    #[test]
    fn load_yaml_sample_does_not_persist_user_yaml_persists() {
        let yaml = "nodes:\n  - id: 1\n    name: Root\n";
        let mut model = Model::default();
        let sample_fx = update(
            &mut model,
            Event::LoadYaml {
                yaml: yaml.into(),
                file_name: None,
                is_sample: true,
            },
        );
        assert_eq!(sample_fx, vec![Effect::ClearFileHandle]);
        assert_eq!(model.graph.nodes.len(), 1);
        assert!(!model.loading);

        // Failed sample load preserves existing file_name and emits no ClearFileHandle.
        let mut linked = Model {
            file_name: Some("tasks.yaml".into()),
            ..Default::default()
        };
        let failed_sample_fx = update(
            &mut linked,
            Event::LoadYaml {
                yaml: "nodes: [invalid".into(),
                file_name: None,
                is_sample: true,
            },
        );
        assert!(failed_sample_fx.is_empty());
        assert_eq!(linked.file_name.as_deref(), Some("tasks.yaml"));
        assert!(linked.error.is_some());

        let user_fx = update(
            &mut model,
            Event::LoadYaml {
                yaml: yaml.into(),
                file_name: Some("tasks.yaml".into()),
                is_sample: false,
            },
        );
        assert_eq!(model.file_name.as_deref(), Some("tasks.yaml"));
        assert!(matches!(user_fx.as_slice(), [Effect::Persist { .. }]));
    }

    #[test]
    fn add_update_delete_emit_persist_and_write_file() {
        let mut model = Model::default();
        let fx = update(
            &mut model,
            Event::AddNode {
                parent_id: None,
                node: NodeInput {
                    name: "Root".into(),
                    ..Default::default()
                },
            },
        );
        assert_eq!(model.selected_node_id, Some(1));
        assert!(model.dirty);
        assert!(matches!(
            fx.as_slice(),
            [Effect::Persist { .. }, Effect::WriteFile { .. }]
        ));

        let fx = update(
            &mut model,
            Event::AddNode {
                parent_id: Some(1),
                node: NodeInput {
                    name: "Child".into(),
                    ..Default::default()
                },
            },
        );
        assert_eq!(model.graph.nodes.len(), 2);
        assert!(matches!(
            fx.as_slice(),
            [Effect::Persist { .. }, Effect::WriteFile { .. }]
        ));

        let fx = update(
            &mut model,
            Event::UpdateNode {
                id: 2,
                node: NodeInput {
                    name: "Child 2".into(),
                    done: Some(true),
                    ..Default::default()
                },
            },
        );
        assert_eq!(model.graph.get_node(2).unwrap().name, "Child 2");
        assert!(matches!(
            fx.as_slice(),
            [Effect::Persist { .. }, Effect::WriteFile { .. }]
        ));

        // Deleting root fails cleanly via model.error.
        assert!(update(&mut model, Event::DeleteNode { id: 1 }).is_empty());
        assert!(
            model
                .error
                .as_deref()
                .unwrap()
                .contains("Cannot delete root")
        );

        let fx = update(&mut model, Event::DeleteNode { id: 2 });
        assert_eq!(model.graph.nodes.len(), 1);
        assert_eq!(model.selected_node_id, None);
        assert!(matches!(
            fx.as_slice(),
            [Effect::Persist { .. }, Effect::WriteFile { .. }]
        ));
    }

    #[test]
    fn toggle_collapse_persists_without_write_file() {
        let mut model = Model::default();
        update(
            &mut model,
            Event::AddNode {
                parent_id: None,
                node: NodeInput {
                    name: "Root".into(),
                    ..Default::default()
                },
            },
        );
        let fx = update(
            &mut model,
            Event::ToggleCollapse {
                id: 1,
                collapsed: true,
            },
        );
        assert!(model.graph.get_node(1).unwrap().collapsed);
        assert!(matches!(fx.as_slice(), [Effect::Persist { .. }]));
    }

    #[test]
    fn ephemeral_events_do_not_persist() {
        let mut model = Model::default();
        assert!(
            update(
                &mut model,
                Event::SetNavFilter {
                    filter: NavFilter {
                        search: "abc".into(),
                        ..Default::default()
                    },
                }
            )
            .is_empty()
        );
        assert!(update(&mut model, Event::SetNow { epoch_ms: 123 }).is_empty());
        assert!(update(&mut model, Event::SelectNode { id: Some(999) }).is_empty());
        assert_eq!(model.selected_node_id, None);
    }

    #[test]
    fn theme_custom_invariant_enforced() {
        let mut model = Model::default();
        assert!(
            update(
                &mut model,
                Event::SwitchTheme {
                    id: ActiveTheme::Custom
                }
            )
            .is_empty()
        );
        assert_eq!(model.theme.active, ActiveTheme::BananaCrisis);

        let fx = update(
            &mut model,
            Event::SaveCustomTheme {
                colors: sample_colors(),
            },
        );
        assert_eq!(model.theme.active, ActiveTheme::Custom);
        assert!(matches!(fx.as_slice(), [Effect::Persist { .. }]));
    }

    #[test]
    fn new_workspace_clears_handle_and_persists() {
        let mut model = Model::default();
        update(
            &mut model,
            Event::LoadYaml {
                yaml: "nodes:\n  - id: 1\n    name: Root\n".into(),
                file_name: Some("work.yaml".into()),
                is_sample: false,
            },
        );
        let fx = update(&mut model, Event::NewWorkspace);
        assert!(model.graph.nodes.is_empty());
        assert_eq!(model.file_name, None);
        assert!(matches!(
            fx.as_slice(),
            [Effect::ClearFileHandle, Effect::Persist { .. }]
        ));
    }

    #[test]
    fn persist_then_hydrate_roundtrips_and_runs_invariants() {
        let mut model = Model::default();
        update(
            &mut model,
            Event::AddNode {
                parent_id: None,
                node: NodeInput {
                    name: "Root".into(),
                    ..Default::default()
                },
            },
        );
        let fx = update(
            &mut model,
            Event::SwitchTheme {
                id: ActiveTheme::CarbonNoir,
            },
        );
        let Some(Effect::Persist { json }) = fx.into_iter().next() else {
            panic!("expected Persist effect");
        };

        let mut restored = Model::default();
        update(&mut restored, Event::SetNow { epoch_ms: 42 });
        let hydrate_fx = update(&mut restored, Event::Hydrate { json });
        assert!(hydrate_fx.is_empty());
        assert_eq!(restored.theme.active, ActiveTheme::CarbonNoir);
        assert_eq!(restored.graph.root_ids, vec![1]);
        assert_eq!(restored.now_epoch_ms, Some(42));
    }

    #[test]
    fn add_root_then_remap_updates_indexes_layout_nav_and_allows_delete() {
        // Regression guard for #41: adding a new root node and remapping it to
        // adopt the previous root must immediately update root_ids, parent_ids,
        // derived layout/nav, and delete eligibility without requiring reload.
        let mut model = Model::default();
        update(
            &mut model,
            Event::AddNode {
                parent_id: None,
                node: NodeInput {
                    name: "Original Root".into(),
                    ..Default::default()
                },
            },
        );
        update(
            &mut model,
            Event::AddNode {
                parent_id: None,
                node: NodeInput {
                    name: "New Root".into(),
                    ..Default::default()
                },
            },
        );
        assert_eq!(model.graph.root_ids, vec![1, 2]);

        let fx = update(
            &mut model,
            Event::UpdateNode {
                id: 2,
                node: NodeInput {
                    name: "New Root".into(),
                    subtask_ids: Some(vec![1]),
                    ..Default::default()
                },
            },
        );
        assert_eq!(model.error, None);
        assert_eq!(model.graph.root_ids, vec![2]);
        assert_eq!(model.graph.get_node(1).unwrap().parent_ids, Some(vec![2]));
        assert_eq!(model.graph.adjacency.get(&2), Some(&vec![1]));
        assert_eq!(model.graph.reverse_adjacency.get(&1), Some(&vec![2]));

        let layout =
            crate::layout::compute_layout(&model.graph, &crate::layout::LayoutConfig::default());
        assert_eq!(layout.edges.len(), 1);
        assert_eq!(layout.edges[0].from, 2);
        assert_eq!(layout.edges[0].to, 1);
        assert!(layout.nodes[&2].x < layout.nodes[&1].x);

        let nav = crate::nav::build_nav_tree(&model.graph, &model.nav_filter, model.now_epoch_ms);
        assert_eq!(nav.len(), 2);
        assert_eq!((nav[0].id, nav[0].depth), (2, 0));
        assert_eq!((nav[1].id, nav[1].depth), (1, 1));

        // New root cannot be deleted, but the adopted former root can be.
        update(&mut model, Event::DeleteNode { id: 2 });
        assert!(
            model
                .error
                .as_deref()
                .is_some_and(|e| e.contains("Cannot delete root"))
        );
        update(&mut model, Event::DismissError);

        update(&mut model, Event::DeleteNode { id: 1 });
        assert_eq!(model.error, None);
        assert_eq!(model.graph.nodes.len(), 1);
        assert_eq!(model.graph.root_ids, vec![2]);
        assert_eq!(model.graph.get_node(2).unwrap().subtask_ids, None);

        // Persisted payload matches post-remap+delete state on hydrate.
        let Some(Effect::Persist { json }) = fx.into_iter().next() else {
            panic!("expected Persist effect after remap");
        };
        let mut reloaded = Model::default();
        update(&mut reloaded, Event::Hydrate { json });
        assert_eq!(reloaded.graph.root_ids, vec![2]);
        assert_eq!(
            reloaded.graph.get_node(1).unwrap().parent_ids,
            Some(vec![2])
        );
    }

    #[test]
    fn edge_arrow_style_defaults_updates_and_roundtrips() {
        let model = Model::default();
        assert_eq!(model.edge_arrow_style, EdgeArrowStyle::Right);

        // Older persisted JSON without `edge_arrow_style` defaults to Right.
        let legacy_json = serde_json::json!({
            "version": 1,
            "graph": { "nodes": [], "adjacency": {}, "reverse_adjacency": {}, "root_ids": [] },
            "dirty": false,
            "loading": false,
            "nav_filter": { "search": "", "important": false, "deadline": false, "done": false },
            "theme": { "active": "banana-crisis" }
        })
        .to_string();
        let mut legacy = Model {
            edge_arrow_style: EdgeArrowStyle::None,
            ..Default::default()
        };
        update(&mut legacy, Event::Hydrate { json: legacy_json });
        assert_eq!(legacy.edge_arrow_style, EdgeArrowStyle::Right);

        let cases = [
            (EdgeArrowStyle::None, "none"),
            (EdgeArrowStyle::Right, "right"),
            (EdgeArrowStyle::Left, "left"),
            (EdgeArrowStyle::Both, "both"),
        ];
        let mut active = Model::default();
        for (style, wire) in cases {
            let fx = update(&mut active, Event::SetEdgeArrowStyle { style });
            assert_eq!(active.edge_arrow_style, style);
            let Some(Effect::Persist { json }) = fx.into_iter().next() else {
                panic!("expected Persist effect for {wire}");
            };
            let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
            assert_eq!(parsed["edge_arrow_style"], wire);

            let mut reloaded = Model::default();
            update(&mut reloaded, Event::Hydrate { json });
            assert_eq!(reloaded.edge_arrow_style, style);
        }
    }
}
