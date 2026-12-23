//! Modal overlays for editing/creating nodes, deleting nodes, switching themes, and About.

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use ichor::Event;

use crate::app::{EditorField, NodeEditorState, TaskmanApp};
use crate::theme::{ALL_NAMED_THEMES, Palette};

pub fn render_overlays(
    app: &TaskmanApp,
    p: &Palette,
    cx: &mut Context<TaskmanApp>,
) -> Vec<AnyElement> {
    let mut overlays = Vec::new();

    if let Some(ref editor) = app.editor {
        overlays.push(render_editor_modal(
            editor,
            app.model.display_time_zone.as_deref(),
            app.model.now_epoch_ms,
            p,
            cx,
        ));
    }
    if let Some(node_id) = app.deleting_node_id {
        let name = app
            .model
            .graph
            .get_node(node_id)
            .map_or_else(|| format!("#{node_id}"), |n| n.name.clone());
        overlays.push(render_delete_modal(node_id, name, p, cx));
    }
    if app.theme_modal_open {
        overlays.push(render_theme_modal(app, p, cx));
    }
    if app.about_open {
        overlays.push(render_about_modal(p, cx));
    }
    if app.confirm_load_sample {
        let file_label = app
            .model
            .file_name
            .clone()
            .or_else(|| {
                app.active_path
                    .as_deref()
                    .map(crate::effects::display_file_name)
            })
            .unwrap_or_else(|| "the linked file".to_string());
        overlays.push(render_load_sample_confirm_modal(file_label, p, cx));
    }

    overlays
}

fn backdrop(
    id: &'static str,
    p: &Palette,
    content: AnyElement,
    on_dismiss: impl Fn(&mut TaskmanApp, &mut Context<TaskmanApp>) + 'static,
    cx: &mut Context<TaskmanApp>,
) -> AnyElement {
    div()
        .id(id)
        .absolute()
        .inset_0()
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .bg(p.backdrop)
        .on_click(cx.listener(move |this, _, _, cx| on_dismiss(this, cx)))
        .child(content)
        .into_any_element()
}

fn text_field(
    id: &'static str,
    label: &'static str,
    placeholder: &'static str,
    ed: &NodeEditorState,
    field: EditorField,
    p: &Palette,
    cx: &mut Context<TaskmanApp>,
) -> AnyElement {
    let value = match field {
        EditorField::Name => ed.name.as_str(),
        EditorField::Details => ed.details.as_str(),
        EditorField::Deadline => ed.deadline.as_str(),
    };
    let active = ed.active_field == field;
    let display = if value.is_empty() {
        placeholder.to_string()
    } else if active {
        format!("{value}|")
    } else {
        value.to_string()
    };

    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .text_xs()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(p.text_secondary)
                .child(label),
        )
        .child(
            div()
                .id(id)
                .w_full()
                .px(px(10.0))
                .py(px(7.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(if active { p.accent } else { p.border_color })
                .bg(p.bg_primary)
                .text_xs()
                .text_color(if value.is_empty() {
                    p.text_secondary
                } else {
                    p.text_primary
                })
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(ref mut ed) = this.editor {
                        ed.active_field = field;
                    }
                    cx.notify();
                }))
                .child(display),
        )
        .into_any_element()
}

fn render_editor_modal(
    ed: &NodeEditorState,
    display_time_zone: Option<&str>,
    now_epoch_ms: Option<i64>,
    p: &Palette,
    cx: &mut Context<TaskmanApp>,
) -> AnyElement {
    let title = if ed.is_create {
        "Create Task"
    } else {
        "Edit Task"
    };
    let deadline_preview = (!ed.deadline.trim().is_empty()).then(|| {
        match crate::effects::format_deadline_display(&ed.deadline, display_time_zone, now_epoch_ms)
        {
            Some(formatted) => {
                let tz_label = crate::effects::display_time_zone_label(display_time_zone);
                div()
                    .text_xs()
                    .text_color(p.text_secondary)
                    .child(format!("Preview: {formatted} ({tz_label})"))
            }
            None => div()
                .text_xs()
                .text_color(p.semantic_overdue)
                .child("Unrecognized ISO-8601 date/time (e.g. 2026-05-30 or 2026-05-30T23:59:59Z)"),
        }
    });
    let card = div()
        .id("editor-card")
        .w(px(420.0))
        .p(px(20.0))
        .rounded(px(10.0))
        .bg(p.bg_secondary)
        .border_1()
        .border_color(p.border_color)
        .flex()
        .flex_col()
        .gap(px(12.0))
        .on_click(cx.listener(|_this, _, _, cx| {
            cx.stop_propagation();
        }))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_base()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(p.text_primary)
                        .child(title),
                )
                .child(
                    div()
                        .id("editor-close")
                        .w(px(28.0))
                        .h(px(28.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(6.0))
                        .text_sm()
                        .text_color(p.text_secondary)
                        .cursor_pointer()
                        .hover(|s| s.bg(p.bg_primary).text_color(p.text_primary))
                        .on_click(cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.editor = None;
                            cx.notify();
                        }))
                        .child("×"),
                ),
        )
        .child(text_field(
            "field-name",
            "Name",
            "Task name…",
            ed,
            EditorField::Name,
            p,
            cx,
        ))
        .child(text_field(
            "field-details",
            "Details",
            "Optional details…",
            ed,
            EditorField::Details,
            p,
            cx,
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(text_field(
                    "field-deadline",
                    "Deadline (ISO-8601 UTC)",
                    "e.g. 2026-05-30T23:59:59Z",
                    ed,
                    EditorField::Deadline,
                    p,
                    cx,
                ))
                .children(deadline_preview),
        )
        .child(
            div()
                .flex()
                .gap(px(12.0))
                .child(
                    div()
                        .id("toggle-important")
                        .px(px(10.0))
                        .py(px(5.0))
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(if ed.important {
                            p.semantic_important_stroke
                        } else {
                            p.border_color
                        })
                        .bg(if ed.important {
                            p.semantic_important
                        } else {
                            p.bg_primary
                        })
                        .text_xs()
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            if let Some(ref mut ed) = this.editor {
                                ed.important = !ed.important;
                            }
                            cx.notify();
                        }))
                        .child(if ed.important {
                            "☑ Important"
                        } else {
                            "☐ Important"
                        }),
                )
                .child(
                    div()
                        .id("toggle-done")
                        .px(px(10.0))
                        .py(px(5.0))
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(if ed.done { p.accent } else { p.border_color })
                        .bg(p.bg_primary)
                        .text_xs()
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            if let Some(ref mut ed) = this.editor {
                                ed.done = !ed.done;
                            }
                            cx.notify();
                        }))
                        .child(if ed.done { "☑ Done" } else { "☐ Done" }),
                ),
        )
        .child(
            div()
                .flex()
                .justify_end()
                .gap(px(8.0))
                .pt(px(4.0))
                .child(
                    div()
                        .id("editor-cancel")
                        .px(px(14.0))
                        .py(px(6.0))
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(p.border_color)
                        .text_xs()
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.editor = None;
                            cx.notify();
                        }))
                        .child("Cancel"),
                )
                .child(
                    div()
                        .id("editor-save")
                        .px(px(14.0))
                        .py(px(6.0))
                        .rounded(px(6.0))
                        .bg(p.accent)
                        .text_color(gpui::white())
                        .text_xs()
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.submit_editor(cx);
                        }))
                        .child("Save"),
                ),
        )
        .into_any_element();

    backdrop(
        "editor-backdrop",
        p,
        card,
        |this, cx| {
            this.editor = None;
            cx.notify();
        },
        cx,
    )
}

fn render_delete_modal(
    node_id: i64,
    node_name: String,
    p: &Palette,
    cx: &mut Context<TaskmanApp>,
) -> AnyElement {
    let card = div()
        .id("delete-card")
        .w(px(360.0))
        .p(px(20.0))
        .rounded(px(10.0))
        .bg(p.bg_secondary)
        .border_1()
        .border_color(p.border_color)
        .flex()
        .flex_col()
        .gap(px(12.0))
        .on_click(cx.listener(|_, _, _, cx| {
            cx.stop_propagation();
        }))
        .child(
            div()
                .text_base()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child("Delete Task"),
        )
        .child(
            div()
                .text_xs()
                .text_color(p.text_secondary)
                .child(format!(
                    "Delete '{node_name}'? Children are remapped to all parents. Root nodes are protected by ichor."
                )),
        )
        .child(
            div()
                .flex()
                .justify_end()
                .gap(px(8.0))
                .child(
                    div()
                        .id("delete-cancel")
                        .px(px(12.0))
                        .py(px(6.0))
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(p.border_color)
                        .text_xs()
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.deleting_node_id = None;
                            cx.notify();
                        }))
                        .child("Cancel"),
                )
                .child(
                    div()
                        .id("delete-confirm")
                        .px(px(12.0))
                        .py(px(6.0))
                        .rounded(px(6.0))
                        .bg(p.semantic_overdue)
                        .text_color(gpui::white())
                        .text_xs()
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.deleting_node_id = None;
                            this.dispatch(Event::DeleteNode { id: node_id }, cx);
                        }))
                        .child("Delete"),
                ),
        )
        .into_any_element();

    backdrop(
        "delete-backdrop",
        p,
        card,
        |this, cx| {
            this.deleting_node_id = None;
            cx.notify();
        },
        cx,
    )
}

fn render_theme_modal(app: &TaskmanApp, p: &Palette, cx: &mut Context<TaskmanApp>) -> AnyElement {
    let active = app.model.theme.active;
    let items: Vec<AnyElement> = ALL_NAMED_THEMES
        .iter()
        .enumerate()
        .map(|(idx, &(id, label))| {
            let is_active = active == id;
            div()
                .id(("theme-option", idx))
                .px(px(12.0))
                .py(px(8.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(if is_active { p.accent } else { p.border_color })
                .bg(if is_active {
                    p.bg_primary
                } else {
                    gpui::transparent_black()
                })
                .text_xs()
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.dispatch(Event::SwitchTheme { id }, cx);
                }))
                .child(label)
                .into_any_element()
        })
        .collect();

    let card = div()
        .id("theme-card")
        .w(px(320.0))
        .p(px(20.0))
        .rounded(px(10.0))
        .bg(p.bg_secondary)
        .border_1()
        .border_color(p.border_color)
        .flex()
        .flex_col()
        .gap(px(8.0))
        .on_click(cx.listener(|_, _, _, cx| {
            cx.stop_propagation();
        }))
        .child(
            div()
                .text_base()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child("Theme"),
        )
        .children(items)
        .child(
            div().flex().justify_end().pt(px(6.0)).child(
                div()
                    .id("theme-close")
                    .px(px(12.0))
                    .py(px(6.0))
                    .rounded(px(6.0))
                    .bg(p.accent)
                    .text_color(gpui::white())
                    .text_xs()
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.theme_modal_open = false;
                        cx.notify();
                    }))
                    .child("Done"),
            ),
        )
        .into_any_element();

    backdrop(
        "theme-backdrop",
        p,
        card,
        |this, cx| {
            this.theme_modal_open = false;
            cx.notify();
        },
        cx,
    )
}

fn render_about_modal(p: &Palette, cx: &mut Context<TaskmanApp>) -> AnyElement {
    let card = div()
        .id("about-card")
        .w(px(380.0))
        .p(px(20.0))
        .rounded(px(10.0))
        .bg(p.bg_secondary)
        .border_1()
        .border_color(p.border_color)
        .flex()
        .flex_col()
        .gap(px(12.0))
        .on_click(cx.listener(|_, _, _, cx| {
            cx.stop_propagation();
        }))
        .child(
            div()
                .text_base()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child("About Taskman"),
        )
        .child(
            div()
                .text_xs()
                .text_color(p.text_secondary)
                .child(
                    "Local-first task graph engine powered by the pure Rust `ichor` core with a native GPUI desktop frontend.",
                ),
        )
        .child(
            div().flex().justify_end().child(
                div()
                    .id("about-close")
                    .px(px(14.0))
                    .py(px(6.0))
                    .rounded(px(6.0))
                    .bg(p.accent)
                    .text_color(gpui::white())
                    .text_xs()
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.about_open = false;
                        cx.notify();
                    }))
                    .child("Got it"),
            ),
        )
        .into_any_element();

    backdrop(
        "about-backdrop",
        p,
        card,
        |this, cx| {
            this.about_open = false;
            cx.notify();
        },
        cx,
    )
}

fn render_load_sample_confirm_modal(
    file_label: String,
    p: &Palette,
    cx: &mut Context<TaskmanApp>,
) -> AnyElement {
    let card = div()
        .id("load-sample-confirm-card")
        .w(px(400.0))
        .p(px(20.0))
        .rounded(px(10.0))
        .bg(p.bg_secondary)
        .border_1()
        .border_color(p.border_color)
        .flex()
        .flex_col()
        .gap(px(12.0))
        .on_click(cx.listener(|_, _, _, cx| {
            cx.stop_propagation();
        }))
        .child(
            div()
                .text_base()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child("Load sample graph?"),
        )
        .child(
            div()
                .text_xs()
                .text_color(p.text_secondary)
                .child(format!(
                    "Loading the sample will replace your current view and disconnect \"{file_label}\" from auto-save. Your file on disk will not be modified."
                )),
        )
        .child(
            div()
                .flex()
                .justify_end()
                .gap(px(8.0))
                .child(
                    div()
                        .id("load-sample-cancel")
                        .px(px(12.0))
                        .py(px(6.0))
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(p.border_color)
                        .text_xs()
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.confirm_load_sample = false;
                            cx.notify();
                        }))
                        .child("Cancel"),
                )
                .child(
                    div()
                        .id("load-sample-confirm")
                        .px(px(14.0))
                        .py(px(6.0))
                        .rounded(px(6.0))
                        .bg(p.accent)
                        .text_color(gpui::white())
                        .text_xs()
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.confirm_load_sample = false;
                            this.dispatch(Event::RequestLoadSample, cx);
                        }))
                        .child("Load Sample"),
                ),
        )
        .into_any_element();

    backdrop(
        "load-sample-backdrop",
        p,
        card,
        |this, cx| {
            this.confirm_load_sample = false;
            cx.notify();
        },
        cx,
    )
}
