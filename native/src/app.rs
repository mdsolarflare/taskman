//! Core GPUI application entity owning `ichor::Model` and executing `Effect`s.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    PathPromptOptions, Render, Styled, Window, div, prelude::FluentBuilder, px,
};
use ichor::{Effect, Event, GraphNode, Model, NodeInput, update};

use crate::effects::{
    SAMPLE_YAML, atomic_write, default_dialog_dir, display_file_name, now_epoch_ms,
    read_persisted_state, read_yaml_file, write_persisted_state,
};
use crate::theme::resolve_palette;
use crate::views::{canvas, nav_panel, node_editor, top_bar};

pub const NODE_WIDTH: f32 = 200.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorField {
    Name,
    Details,
    Deadline,
}

#[derive(Debug, Clone)]
pub struct NodeEditorState {
    pub is_create: bool,
    pub node_id: Option<i64>,
    pub parent_id: Option<i64>,
    pub name: String,
    pub details: String,
    pub deadline: String,
    pub important: bool,
    pub done: bool,
    pub subtask_ids: Vec<i64>,
    pub active_field: EditorField,
}

pub struct TaskmanApp {
    pub model: Model,
    pub active_path: Option<PathBuf>,
    pub last_save_error: Option<String>,
    pub viewport_x: f32,
    pub viewport_y: f32,
    pub zoom: f32,
    /// Last painted canvas origin in window coordinates (updated by the canvas paint closure).
    pub canvas_origin: Rc<Cell<(f32, f32)>>,
    pub pan_anchor: Option<(f32, f32, f32, f32)>,
    pub nav_open: bool,
    pub menu_open: bool,
    pub theme_modal_open: bool,
    pub about_open: bool,
    pub confirm_load_sample: bool,
    pub editor: Option<NodeEditorState>,
    pub deleting_node_id: Option<i64>,
    pub focus_handle: FocusHandle,
    pub has_centered: bool,
}

impl TaskmanApp {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut app = Self {
            model: Model::default(),
            active_path: None,
            last_save_error: None,
            viewport_x: 120.0,
            viewport_y: 120.0,
            zoom: 1.0,
            canvas_origin: Rc::new(Cell::new((0.0, 88.0))),
            pan_anchor: None,
            nav_open: true,
            menu_open: false,
            theme_modal_open: false,
            about_open: false,
            confirm_load_sample: false,
            editor: None,
            deleting_node_id: None,
            focus_handle: cx.focus_handle(),
            has_centered: false,
        };

        app.dispatch(
            Event::SetNow {
                epoch_ms: now_epoch_ms(),
            },
            cx,
        );

        if let Some(json) = read_persisted_state() {
            app.dispatch(Event::Hydrate { json }, cx);
        } else {
            app.dispatch(Event::HydrateEmpty, cx);
        }

        app
    }

    /// Prompt before disconnecting a linked file; otherwise load the sample immediately.
    pub fn request_load_sample(&mut self, cx: &mut Context<Self>) {
        self.menu_open = false;
        if self.active_path.is_some() || self.model.file_name.is_some() {
            self.confirm_load_sample = true;
            cx.notify();
        } else {
            self.dispatch(Event::RequestLoadSample, cx);
        }
    }

    /// Single mutation path: forwards `event` to `ichor::update()`, executes returned
    /// `Effect`s, and requests a redraw.
    pub fn dispatch(&mut self, event: Event, cx: &mut Context<Self>) {
        let effects = update(&mut self.model, event);
        cx.notify();

        for effect in effects {
            self.execute_effect(effect, cx);
        }
    }

    fn execute_effect(&mut self, effect: Effect, cx: &mut Context<Self>) {
        match effect {
            Effect::Persist { json } => {
                if let Err(err) = write_persisted_state(&json) {
                    self.dispatch(Event::FileSaveFailed { message: err }, cx);
                }
            }
            Effect::LoadSample => {
                // `ClearFileHandle` is emitted by `ichor::update` only after `LoadYaml` succeeds.
                self.dispatch(
                    Event::LoadYaml {
                        yaml: SAMPLE_YAML.to_string(),
                        file_name: None,
                        is_sample: true,
                    },
                    cx,
                );
            }
            Effect::OpenFileDialog => {
                let receiver = cx.prompt_for_paths(PathPromptOptions {
                    files: true,
                    directories: false,
                    multiple: false,
                    prompt: Some("Open Taskman YAML".into()),
                });
                cx.spawn(async move |this, cx| {
                    let Ok(Ok(Some(paths))) = receiver.await else {
                        return;
                    };
                    let Some(path) = paths.into_iter().next() else {
                        return;
                    };
                    let result = read_yaml_file(&path);
                    let _ = this.update(cx, |app, cx| match result {
                        Ok(yaml) => {
                            let file_name = display_file_name(&path);
                            app.active_path = Some(path);
                            app.last_save_error = None;
                            app.has_centered = false;
                            app.dispatch(
                                Event::LoadYaml {
                                    yaml,
                                    file_name: Some(file_name),
                                    is_sample: false,
                                },
                                cx,
                            );
                        }
                        Err(message) => {
                            app.dispatch(Event::FileSaveFailed { message }, cx);
                        }
                    });
                })
                .detach();
            }
            Effect::SaveFileDialog { yaml } => {
                let dir = self
                    .active_path
                    .as_deref()
                    .and_then(|p| p.parent())
                    .map(PathBuf::from)
                    .unwrap_or_else(default_dialog_dir);
                let suggested = self
                    .model
                    .file_name
                    .clone()
                    .unwrap_or_else(|| "tasks.yaml".to_string());
                let receiver = cx.prompt_for_new_path(&dir, Some(&suggested));
                cx.spawn(async move |this, cx| {
                    let Ok(Ok(Some(path))) = receiver.await else {
                        return;
                    };
                    let write_res = atomic_write(&path, &yaml);
                    let _ = this.update(cx, |app, cx| match write_res {
                        Ok(()) => {
                            let file_name = display_file_name(&path);
                            app.active_path = Some(path);
                            app.last_save_error = None;
                            app.dispatch(Event::FileHandleAssociated { file_name }, cx);
                        }
                        Err(message) => {
                            app.last_save_error = Some(message.clone());
                            app.dispatch(Event::FileSaveFailed { message }, cx);
                        }
                    });
                })
                .detach();
            }
            Effect::WriteFile { yaml } => {
                if let Some(ref path) = self.active_path {
                    match atomic_write(path, &yaml) {
                        Ok(()) => self.last_save_error = None,
                        Err(message) => {
                            self.last_save_error = Some(message.clone());
                            self.dispatch(Event::FileSaveFailed { message }, cx);
                        }
                    }
                }
            }
            Effect::ClearFileHandle => {
                self.active_path = None;
                self.last_save_error = None;
                self.has_centered = false;
            }
        }
    }

    pub fn open_create_editor(&mut self, parent_id: Option<i64>, cx: &mut Context<Self>) {
        self.menu_open = false;
        self.pan_anchor = None;
        self.editor = Some(NodeEditorState {
            is_create: true,
            node_id: None,
            parent_id,
            name: String::new(),
            details: String::new(),
            deadline: String::new(),
            important: false,
            done: false,
            subtask_ids: Vec::new(),
            active_field: EditorField::Name,
        });
        cx.notify();
    }

    pub fn open_edit_editor(&mut self, node: &GraphNode, cx: &mut Context<Self>) {
        self.menu_open = false;
        self.pan_anchor = None;
        self.editor = Some(NodeEditorState {
            is_create: false,
            node_id: Some(node.id),
            parent_id: None,
            name: node.name.clone(),
            details: node.details.clone().unwrap_or_default(),
            deadline: node.deadline.clone().unwrap_or_default(),
            important: node.important.unwrap_or(false),
            done: node.done.unwrap_or(false),
            subtask_ids: node.subtask_ids.clone().unwrap_or_default(),
            active_field: EditorField::Name,
        });
        cx.notify();
    }

    pub fn submit_editor(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = self.editor.take() else {
            return;
        };
        let name = if draft.name.trim().is_empty() && draft.is_create {
            "Untitled".to_string()
        } else {
            draft.name.trim().to_string()
        };
        let node = NodeInput {
            name,
            details: Some(draft.details),
            deadline: Some(draft.deadline),
            important: Some(draft.important),
            done: Some(draft.done),
            subtask_ids: if draft.subtask_ids.is_empty() {
                None
            } else {
                Some(draft.subtask_ids)
            },
        };
        if draft.is_create {
            self.dispatch(
                Event::AddNode {
                    parent_id: draft.parent_id,
                    node,
                },
                cx,
            );
        } else if let Some(id) = draft.node_id {
            self.dispatch(Event::UpdateNode { id, node }, cx);
        }
    }

    pub fn center_on_node(&mut self, node_id: i64, window_size: (f32, f32)) {
        let layout = ichor::layout::compute_layout(&self.model.graph, &Default::default());
        if let Some(pos) = layout.nodes.get(&node_id) {
            let nav_w = if self.nav_open { 240.0 } else { 0.0 };
            let canvas_w = (window_size.0 - nav_w).max(200.0);
            let canvas_h = (window_size.1 - 88.0).max(200.0);
            let cx = (pos.x as f32) + NODE_WIDTH / 2.0;
            let cy = (pos.y as f32) + (pos.height as f32) / 2.0;
            self.viewport_x = canvas_w / 2.0 - cx * self.zoom;
            self.viewport_y = canvas_h / 2.0 - cy * self.zoom;
        }
    }

    fn handle_key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let mods = event.keystroke.modifiers;

        if self.editor.is_some() {
            if key == "escape" {
                self.editor = None;
                cx.notify();
                return;
            }
            if key == "enter" && (mods.control || mods.platform) {
                self.submit_editor(cx);
                return;
            }
            if key == "tab" {
                if let Some(ref mut ed) = self.editor {
                    ed.active_field = match ed.active_field {
                        EditorField::Name => EditorField::Details,
                        EditorField::Details => EditorField::Deadline,
                        EditorField::Deadline => EditorField::Name,
                    };
                }
                cx.notify();
                return;
            }
            if key == "backspace" {
                if let Some(ref mut ed) = self.editor {
                    let target = match ed.active_field {
                        EditorField::Name => &mut ed.name,
                        EditorField::Details => &mut ed.details,
                        EditorField::Deadline => &mut ed.deadline,
                    };
                    target.pop();
                }
                cx.notify();
                return;
            }
            if let Some(ref text) = event.keystroke.key_char
                && !mods.control
                && !mods.platform
                && !mods.alt
                && let Some(ref mut ed) = self.editor
            {
                let target = match ed.active_field {
                    EditorField::Name => &mut ed.name,
                    EditorField::Details => &mut ed.details,
                    EditorField::Deadline => &mut ed.deadline,
                };
                target.push_str(text);
                cx.notify();
            }
            return;
        }

        if key == "escape" {
            self.menu_open = false;
            self.theme_modal_open = false;
            self.about_open = false;
            self.confirm_load_sample = false;
            self.deleting_node_id = None;
            cx.notify();
            return;
        }

        if (key == "delete" || key == "backspace")
            && let Some(id) = self.model.selected_node_id
        {
            self.deleting_node_id = Some(id);
            cx.notify();
            return;
        }

        if key == "+" || (key == "=" && mods.shift) {
            self.open_create_editor(self.model.selected_node_id, cx);
            return;
        }

        if key == "="
            && let Some(id) = self.model.selected_node_id
            && let Some(node) = self.model.graph.get_node(id).cloned()
        {
            self.open_edit_editor(&node, cx);
        }
    }
}

impl Render for TaskmanApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = resolve_palette(&self.model.theme);
        let layout = ichor::layout::compute_layout(&self.model.graph, &Default::default());
        let nav = ichor::nav::build_nav_tree(
            &self.model.graph,
            &self.model.nav_filter,
            self.model.now_epoch_ms,
        );

        let vp = window.viewport_size();
        let vp_tuple = (f32::from(vp.width), f32::from(vp.height));
        if !self.has_centered
            && let Some(&first_root_id) = self.model.graph.root_ids.first()
        {
            self.has_centered = true;
            self.center_on_node(first_root_id, vp_tuple);
        }

        div()
            .id("taskman-root")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, event, _window, cx| {
                this.handle_key_down(event, cx);
            }))
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            .bg(palette.bg_primary)
            .text_color(palette.text_primary)
            .relative()
            .child(top_bar::render(self, &palette, window, cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_hidden()
                    .child(canvas::render(self, &layout, &palette, vp_tuple, cx))
                    .when(self.nav_open, |this| {
                        this.child(nav_panel::render(self, &nav, &palette, vp_tuple, cx))
                    }),
            )
            .children(top_bar::render_menu_overlay(self, &palette, cx))
            .children(node_editor::render_overlays(self, &palette, cx))
    }
}
