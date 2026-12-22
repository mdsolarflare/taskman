//! Graph canvas view with pan/zoom toolbar, bezier edges, and node cards.

use gpui::{
    AnyElement, Bounds, Context, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, ParentElement, PathBuilder, Pixels, ScrollEvent, StatefulInteractiveElement,
    Styled, canvas, div, point, px,
};
use ichor::Event;
use ichor::layout::LayoutResult;

use crate::app::{NODE_WIDTH, TaskmanApp};
use crate::theme::Palette;

pub fn render(
    app: &TaskmanApp,
    layout: &LayoutResult,
    p: &Palette,
    window_size: (f32, f32),
    cx: &mut Context<TaskmanApp>,
) -> impl IntoElement {
    let vp_x = app.viewport_x;
    let vp_y = app.viewport_y;
    let zoom = app.zoom;
    let selected = app.model.selected_node_id;
    let is_empty = app.model.graph.nodes.is_empty();
    let first_root = app.model.graph.root_ids.first().copied();

    // Clone edge segment endpoints for the paint closure.
    let edge_color = p.edge_color;
    let edge_paths: Vec<(f32, f32, f32, f32)> = layout
        .edges
        .iter()
        .filter_map(|e| {
            let from = layout.nodes.get(&e.from)?;
            let to = layout.nodes.get(&e.to)?;
            Some((
                (from.x as f32) + NODE_WIDTH,
                (from.y as f32) + (from.height as f32) / 2.0,
                to.x as f32,
                (to.y as f32) + (to.height as f32) / 2.0,
            ))
        })
        .collect();

    let node_elements: Vec<AnyElement> = layout
        .nodes
        .iter()
        .filter_map(|(&node_id, pos)| {
            let node = app.model.graph.get_node(node_id)?;
            let is_selected = selected == Some(node_id);
            let is_important = node.important == Some(true);
            let is_done = node.done == Some(true);
            let has_children = node.subtask_ids.as_ref().is_some_and(|v| !v.is_empty());
            let is_collapsed = node.collapsed;

            let sx = vp_x + (pos.x as f32) * zoom;
            let sy = vp_y + (pos.y as f32) * zoom;
            let sw = NODE_WIDTH * zoom;
            let sh = (pos.height as f32) * zoom;

            let fill = if is_selected {
                p.bg_secondary
            } else if is_important {
                p.semantic_important
            } else {
                p.bg_secondary
            };
            let stroke = if is_selected {
                p.accent
            } else if is_important {
                p.semantic_important_stroke
            } else {
                p.border_color
            };

            let name = node.name.clone();
            let details = node.details.clone();
            let deadline = node.deadline.clone();
            let node_for_edit = node.clone();

            let mut card = div()
                .id(("graph-node", node_id as u64))
                .absolute()
                .left(px(sx))
                .top(px(sy))
                .w(px(sw))
                .min_h(px(sh))
                .px(px((10.0 * zoom).max(4.0)))
                .py(px((6.0 * zoom).max(3.0)))
                .rounded(px((6.0 * zoom).max(3.0)))
                .bg(fill)
                .border_1()
                .border_color(stroke)
                .flex()
                .flex_col()
                .gap(px((2.0 * zoom).max(1.0)))
                .cursor_pointer()
                .overflow_hidden()
                .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, cx| {
                    if event.click_count() >= 2 {
                        this.dispatch(Event::SelectNode { id: Some(node_id) }, cx);
                        this.open_edit_editor(&node_for_edit, cx);
                    } else {
                        let next = if this.model.selected_node_id == Some(node_id) {
                            None
                        } else {
                            Some(node_id)
                        };
                        this.dispatch(Event::SelectNode { id: next }, cx);
                    }
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(4.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(if is_done {
                                    p.text_secondary
                                } else {
                                    p.text_primary
                                })
                                .truncate()
                                .child(if is_important {
                                    format!("! {name}")
                                } else {
                                    name
                                }),
                        )
                        .children(has_children.then(|| {
                            div()
                                .id(("collapse-btn", node_id as u64))
                                .px(px(4.0))
                                .rounded(px(3.0))
                                .bg(p.bg_primary)
                                .text_xs()
                                .text_color(p.accent)
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.dispatch(
                                        Event::ToggleCollapse {
                                            id: node_id,
                                            collapsed: !is_collapsed,
                                        },
                                        cx,
                                    );
                                }))
                                .child(if is_collapsed { "+" } else { "−" })
                        })),
                );

            if let Some(d) = details
                && !d.is_empty()
            {
                card = card.child(
                    div()
                        .text_xs()
                        .text_color(p.text_secondary)
                        .truncate()
                        .child(d),
                );
            }
            if let Some(dl) = deadline
                && !dl.is_empty()
            {
                card = card.child(
                    div()
                        .text_xs()
                        .text_color(p.text_secondary)
                        .truncate()
                        .child(dl),
                );
            }

            Some(card.into_any_element())
        })
        .collect();

    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .child(render_toolbar(app, p, first_root, window_size, cx))
        .child(
            div()
                .id("graph-canvas")
                .relative()
                .flex_1()
                .w_full()
                .min_h(px(0.0))
                .overflow_hidden()
                .bg(p.bg_primary)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, event: &MouseDownEvent, window, cx| {
                        this.pan_anchor = Some((
                            f32::from(event.position.x),
                            f32::from(event.position.y),
                            this.viewport_x,
                            this.viewport_y,
                        ));
                        this.focus_handle.focus(window, cx);
                        cx.notify();
                    }),
                )
                .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                    if let Some((start_x, start_y, base_vx, base_vy)) = this.pan_anchor {
                        this.viewport_x = base_vx + (f32::from(event.position.x) - start_x);
                        this.viewport_y = base_vy + (f32::from(event.position.y) - start_y);
                        cx.notify();
                    }
                }))
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.pan_anchor = None;
                        cx.notify();
                    }),
                )
                .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
                    let dy = f32::from(event.delta.pixel_delta(px(16.0)).y);
                    let factor = if dy > 0.0 { 1.1 } else { 0.9 };
                    this.zoom = (this.zoom * factor).clamp(0.25, 2.5);
                    cx.notify();
                }))
                .child(
                    canvas(
                        |_bounds, _window, _cx| (),
                        move |bounds: Bounds<Pixels>, (), window, _cx| {
                            let ox = f32::from(bounds.origin.x);
                            let oy = f32::from(bounds.origin.y);
                            for &(x1, y1, x2, y2) in &edge_paths {
                                let sx1 = ox + vp_x + x1 * zoom;
                                let sy1 = oy + vp_y + y1 * zoom;
                                let sx2 = ox + vp_x + x2 * zoom;
                                let sy2 = oy + vp_y + y2 * zoom;
                                let mid = (sx1 + sx2) / 2.0;

                                let mut builder = PathBuilder::stroke(px((1.5 * zoom).max(1.0)));
                                builder.move_to(point(px(sx1), px(sy1)));
                                builder.cubic_bezier_to(
                                    point(px(sx2), px(sy2)),
                                    point(px(mid), px(sy1)),
                                    point(px(mid), px(sy2)),
                                );
                                if let Ok(path) = builder.build() {
                                    window.paint_path(path, edge_color);
                                }
                            }
                        },
                    )
                    .size_full()
                    .absolute()
                    .top_0()
                    .left_0(),
                )
                .children(node_elements)
                .children(is_empty.then(|| {
                    div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_sm()
                        .text_color(p.text_secondary)
                        .child("Click \"+ Add\" or press Shift + '+' to create your first task")
                })),
        )
}

fn toolbar_divider(p: &Palette) -> AnyElement {
    div()
        .w(px(1.0))
        .h(px(20.0))
        .bg(p.border_color)
        .mx(px(4.0))
        .into_any_element()
}

fn render_toolbar(
    app: &TaskmanApp,
    p: &Palette,
    first_root: Option<i64>,
    window_size: (f32, f32),
    cx: &mut Context<TaskmanApp>,
) -> impl IntoElement {
    let selected = app.model.selected_node_id;
    let has_selection = selected.is_some();

    let mut edit_btn = div()
        .id("toolbar-edit")
        .px(px(8.0))
        .py(px(4.0))
        .rounded(px(4.0))
        .text_xs()
        .bg(if has_selection {
            p.accent
        } else {
            gpui::transparent_black()
        })
        .text_color(if has_selection {
            gpui::white()
        } else {
            p.text_primary
        })
        .opacity(if has_selection { 1.0 } else { 0.4 })
        .child("Edit");

    if let Some(sel_id) = selected {
        edit_btn = edit_btn
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(node) = this.model.graph.get_node(sel_id).cloned() {
                    this.open_edit_editor(&node, cx);
                }
            }));
    }

    let mut delete_btn = div()
        .id("toolbar-delete")
        .px(px(8.0))
        .py(px(4.0))
        .rounded(px(4.0))
        .text_xs()
        .bg(if has_selection {
            p.semantic_overdue
        } else {
            gpui::transparent_black()
        })
        .text_color(if has_selection {
            gpui::white()
        } else {
            p.text_primary
        })
        .opacity(if has_selection { 1.0 } else { 0.4 })
        .child("Delete");

    if let Some(sel_id) = selected {
        delete_btn = delete_btn
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.deleting_node_id = Some(sel_id);
                cx.notify();
            }));
    }

    div()
        .h(px(40.0))
        .w_full()
        .flex()
        .items_center()
        .gap(px(4.0))
        .px(px(12.0))
        .bg(p.bg_secondary)
        .border_b_1()
        .border_color(p.border_color)
        .flex_shrink_0()
        .child(
            div()
                .id("toolbar-add")
                .px(px(8.0))
                .py(px(4.0))
                .rounded(px(4.0))
                .text_xs()
                .bg(p.accent)
                .text_color(gpui::white())
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open_create_editor(selected, cx);
                }))
                .child("+ Add"),
        )
        .child(edit_btn)
        .child(toolbar_divider(p))
        .child(
            div()
                .id("zoom-in")
                .px(px(8.0))
                .py(px(3.0))
                .rounded(px(4.0))
                .cursor_pointer()
                .hover(|s| s.bg(p.bg_primary))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.zoom = (this.zoom * 1.15).min(2.5);
                    cx.notify();
                }))
                .child("+"),
        )
        .child(
            div()
                .text_xs()
                .text_color(p.text_primary)
                .child(format!("{}%", (app.zoom * 100.0).round() as i32)),
        )
        .child(
            div()
                .id("zoom-out")
                .px(px(8.0))
                .py(px(3.0))
                .rounded(px(4.0))
                .cursor_pointer()
                .hover(|s| s.bg(p.bg_primary))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.zoom = (this.zoom / 1.15).max(0.25);
                    cx.notify();
                }))
                .child("−"),
        )
        .child(toolbar_divider(p))
        .child(div().text_xs().text_color(p.text_secondary).child(format!(
            "Position: {}, {}",
            app.viewport_x.round() as i32,
            app.viewport_y.round() as i32
        )))
        .child(toolbar_divider(p))
        .child(
            div()
                .id("reset-view")
                .px(px(8.0))
                .py(px(3.0))
                .rounded(px(4.0))
                .text_xs()
                .cursor_pointer()
                .hover(|s| s.bg(p.bg_primary))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.zoom = 1.0;
                    if let Some(target) = selected.or(first_root) {
                        this.center_on_node(target, window_size);
                    } else {
                        this.viewport_x = 120.0;
                        this.viewport_y = 120.0;
                    }
                    cx.notify();
                }))
                .child("Reset"),
        )
        .child(div().flex_1())
        .child(delete_btn)
}
