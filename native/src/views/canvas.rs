//! Graph canvas view with pan/zoom toolbar, bezier edges, and node cards.

use gpui::{
    AnyElement, Bounds, Context, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, ParentElement, PathBuilder, Pixels, ScrollEvent, StatefulInteractiveElement,
    Styled, canvas, div, point, px,
};
use ichor::layout::LayoutResult;
use ichor::{EdgeArrowStyle, Event};

use crate::app::{NODE_WIDTH, TaskmanApp};
use crate::theme::Palette;

const MIN_ZOOM: f32 = 0.1;
const MAX_ZOOM: f32 = 3.0;
const SCROLL_ZOOM_IN: f32 = 1.1;
const SCROLL_ZOOM_OUT: f32 = 0.9;
const BUTTON_ZOOM_STEP: f32 = 1.2;
const BASE_FONT_SIZE: f32 = 12.0;
const BASE_LINE_HEIGHT: f32 = 16.0;
const ARROW_LENGTH: f32 = 12.0;
const ARROW_HALF_WIDTH: f32 = 4.5;

/// Pick the first non-zero direction vector (handles degenerate Bezier segments).
fn non_zero_dir(candidates: [(f32, f32); 3]) -> Option<(f32, f32)> {
    candidates
        .into_iter()
        .find(|&(dx, dy)| (dx * dx + dy * dy) > f32::EPSILON)
}

/// Compute the `[tip, base_left, base_right]` triangle for a filled arrowhead
/// whose apex sits at `tip` pointing along `dir`. Returns `None` for zero or
/// non-finite directions.
fn arrow_triangle(
    tip: (f32, f32),
    dir: (f32, f32),
    length: f32,
    half_width: f32,
) -> Option<[(f32, f32); 3]> {
    let len = (dir.0 * dir.0 + dir.1 * dir.1).sqrt();
    if !len.is_finite() || len <= f32::EPSILON {
        return None;
    }
    let ux = dir.0 / len;
    let uy = dir.1 / len;
    let px_dir = -uy;
    let py_dir = ux;
    let bx = tip.0 - ux * length;
    let by = tip.1 - uy * length;
    Some([
        tip,
        (bx + px_dir * half_width, by + py_dir * half_width),
        (bx - px_dir * half_width, by - py_dir * half_width),
    ])
}

fn paint_arrowhead(
    window: &mut gpui::Window,
    tip: (f32, f32),
    dir: (f32, f32),
    zoom: f32,
    color: gpui::Hsla,
) {
    let length = (ARROW_LENGTH * zoom).max(4.0);
    let half_width = (ARROW_HALF_WIDTH * zoom).max(1.5);
    let Some([a, b, c]) = arrow_triangle(tip, dir, length, half_width) else {
        return;
    };
    let mut builder = PathBuilder::fill();
    builder.move_to(point(px(a.0), px(a.1)));
    builder.line_to(point(px(b.0), px(b.1)));
    builder.line_to(point(px(c.0), px(c.1)));
    builder.close();
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}

/// Compute new `(viewport_x, viewport_y, zoom)` pivoting around `(mouse_x, mouse_y)` in
/// canvas-local coordinates. Returns `None` when `dy == 0.0` or zoom is already clamped.
fn apply_cursor_zoom(
    viewport_x: f32,
    viewport_y: f32,
    zoom: f32,
    mouse_x: f32,
    mouse_y: f32,
    dy: f32,
) -> Option<(f32, f32, f32)> {
    if dy == 0.0 {
        return None;
    }
    let factor = if dy > 0.0 {
        SCROLL_ZOOM_IN
    } else {
        SCROLL_ZOOM_OUT
    };
    let new_zoom = (zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
    if (new_zoom - zoom).abs() < f32::EPSILON {
        return None;
    }
    let scale = new_zoom / zoom;
    let x = mouse_x - (mouse_x - viewport_x) * scale;
    let y = mouse_y - (mouse_y - viewport_y) * scale;
    Some((x, y, new_zoom))
}

/// Compute new `(viewport_x, viewport_y)` while panning, or `None` if the left
/// mouse button is no longer held (signaling the caller to clear `pan_anchor`).
fn apply_pan_move(
    anchor: (f32, f32, f32, f32),
    mouse_x: f32,
    mouse_y: f32,
    is_dragging: bool,
) -> Option<(f32, f32)> {
    if !is_dragging {
        return None;
    }
    let (start_x, start_y, base_vx, base_vy) = anchor;
    Some((base_vx + (mouse_x - start_x), base_vy + (mouse_y - start_y)))
}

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
    let canvas_origin = app.canvas_origin.clone();
    let selected = app.model.selected_node_id;
    let is_empty = app.model.graph.nodes.is_empty();
    let first_root = app.model.graph.root_ids.first().copied();

    // Clone edge segment endpoints and style for the paint closure.
    let edge_color = p.edge_color;
    let arrow_style = app.model.edge_arrow_style;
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

    let node_font = px(BASE_FONT_SIZE * zoom);
    let node_line_h = px(BASE_LINE_HEIGHT * zoom);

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

            let mut name_el = div()
                .flex_1()
                .min_w(px(0.0))
                .text_size(node_font)
                .line_height(node_line_h)
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(p.text_primary)
                .truncate()
                .child(if is_important {
                    format!("! {name}")
                } else {
                    name
                });
            if is_done {
                name_el = name_el.line_through().opacity(0.5);
            }

            let mut card = div()
                .id(("graph-node", node_id as u64))
                .absolute()
                .left(px(sx))
                .top(px(sy))
                .w(px(sw))
                .h(px(sh))
                .px(px(10.0 * zoom))
                .py(px(6.0 * zoom))
                .rounded(px(6.0 * zoom))
                .bg(fill)
                .border(px(zoom))
                .border_color(stroke)
                .flex()
                .flex_col()
                .gap(px(2.0 * zoom))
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
                        .gap(px(4.0 * zoom))
                        .child(name_el)
                        .children(has_children.then(|| {
                            div()
                                .id(("collapse-btn", node_id as u64))
                                .px(px(4.0 * zoom))
                                .rounded(px(3.0 * zoom))
                                .bg(p.bg_primary)
                                .text_size(node_font)
                                .line_height(node_line_h)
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
                let mut details_el = div()
                    .text_size(node_font)
                    .line_height(node_line_h)
                    .text_color(p.text_secondary)
                    .truncate()
                    .child(d);
                if is_done {
                    details_el = details_el.line_through().opacity(0.5);
                }
                card = card.child(details_el);
            }
            if let Some(dl) = deadline
                && !dl.is_empty()
            {
                let dl_status = ichor::nav::deadline_status(Some(&dl), app.model.now_epoch_ms);
                let dl_text = crate::effects::format_deadline_display(
                    &dl,
                    app.model.display_time_zone.as_deref(),
                    app.model.now_epoch_ms,
                )
                .unwrap_or(dl);
                let mut dl_el = div()
                    .text_size(node_font)
                    .line_height(node_line_h)
                    .text_color(if is_done {
                        p.text_secondary
                    } else {
                        match dl_status {
                            ichor::DeadlineStatus::Overdue | ichor::DeadlineStatus::Near => {
                                p.semantic_overdue
                            }
                            ichor::DeadlineStatus::Ok => p.text_secondary,
                        }
                    })
                    .truncate()
                    .child(dl_text);
                if is_done {
                    dl_el = dl_el.line_through().opacity(0.5);
                } else if dl_status == ichor::DeadlineStatus::Near {
                    dl_el = dl_el.opacity(0.7);
                }
                card = card.child(dl_el);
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
                    if let Some(anchor) = this.pan_anchor {
                        match apply_pan_move(
                            anchor,
                            f32::from(event.position.x),
                            f32::from(event.position.y),
                            event.dragging(),
                        ) {
                            Some((vx, vy)) => {
                                this.viewport_x = vx;
                                this.viewport_y = vy;
                            }
                            None => {
                                this.pan_anchor = None;
                            }
                        }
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
                    let (ox, oy) = this.canvas_origin.get();
                    let mouse_x = f32::from(event.position.x) - ox;
                    let mouse_y = f32::from(event.position.y) - oy;
                    if let Some((x, y, new_zoom)) = apply_cursor_zoom(
                        this.viewport_x,
                        this.viewport_y,
                        this.zoom,
                        mouse_x,
                        mouse_y,
                        dy,
                    ) {
                        this.viewport_x = x;
                        this.viewport_y = y;
                        this.zoom = new_zoom;
                        cx.notify();
                    }
                }))
                .child(
                    canvas(
                        |_bounds, _window, _cx| (),
                        move |bounds: Bounds<Pixels>, (), window, _cx| {
                            let ox = f32::from(bounds.origin.x);
                            let oy = f32::from(bounds.origin.y);
                            canvas_origin.set((ox, oy));
                            for &(x1, y1, x2, y2) in &edge_paths {
                                let sx1 = ox + vp_x + x1 * zoom;
                                let sy1 = oy + vp_y + y1 * zoom;
                                let sx2 = ox + vp_x + x2 * zoom;
                                let sy2 = oy + vp_y + y2 * zoom;
                                let mid = (sx1 + sx2) / 2.0;

                                let mut builder = PathBuilder::stroke(px((1.5 * zoom).max(0.5)));
                                builder.move_to(point(px(sx1), px(sy1)));
                                builder.cubic_bezier_to(
                                    point(px(sx2), px(sy2)),
                                    point(px(mid), px(sy1)),
                                    point(px(mid), px(sy2)),
                                );
                                if let Ok(path) = builder.build() {
                                    window.paint_path(path, edge_color);
                                }

                                let draw_start = matches!(
                                    arrow_style,
                                    EdgeArrowStyle::Left | EdgeArrowStyle::Both
                                );
                                let draw_end = matches!(
                                    arrow_style,
                                    EdgeArrowStyle::Right | EdgeArrowStyle::Both
                                );
                                if draw_start
                                    && let Some((tx, ty)) = non_zero_dir([
                                        (mid - sx1, 0.0),
                                        (mid - sx1, sy2 - sy1),
                                        (sx2 - sx1, sy2 - sy1),
                                    ])
                                {
                                    paint_arrowhead(
                                        window,
                                        (sx1, sy1),
                                        (-tx, -ty),
                                        zoom,
                                        edge_color,
                                    );
                                }
                                if draw_end
                                    && let Some((tx, ty)) = non_zero_dir([
                                        (sx2 - mid, 0.0),
                                        (sx2 - mid, sy2 - sy1),
                                        (sx2 - sx1, sy2 - sy1),
                                    ])
                                {
                                    paint_arrowhead(window, (sx2, sy2), (tx, ty), zoom, edge_color);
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
                    this.zoom = (this.zoom * BUTTON_ZOOM_STEP).min(MAX_ZOOM);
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
                    this.zoom = (this.zoom / BUTTON_ZOOM_STEP).max(MIN_ZOOM);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_delta_scroll_is_ignored() {
        assert_eq!(apply_cursor_zoom(120.0, 80.0, 1.0, 300.0, 200.0, 0.0), None);
    }

    #[test]
    fn scroll_zoom_anchors_graph_point_under_cursor() {
        let (vp_x, vp_y, zoom) = (50.0_f32, -30.0_f32, 1.2_f32);
        let (mx, my) = (400.0_f32, 260.0_f32);
        let gx_before = (mx - vp_x) / zoom;
        let gy_before = (my - vp_y) / zoom;

        let (nx, ny, nz) = apply_cursor_zoom(vp_x, vp_y, zoom, mx, my, 16.0).unwrap();
        assert!((nz - zoom * SCROLL_ZOOM_IN).abs() < 1e-5);
        assert!(((mx - nx) / nz - gx_before).abs() < 1e-4);
        assert!(((my - ny) / nz - gy_before).abs() < 1e-4);

        let (ox, oy, oz) = apply_cursor_zoom(nx, ny, nz, mx, my, -16.0).unwrap();
        assert!(((mx - ox) / oz - gx_before).abs() < 1e-4);
        assert!(((my - oy) / oz - gy_before).abs() < 1e-4);
    }

    #[test]
    fn scroll_zoom_clamps_to_web_bounds() {
        assert_eq!(
            apply_cursor_zoom(0.0, 0.0, MIN_ZOOM, 100.0, 100.0, -16.0),
            None
        );
        assert_eq!(
            apply_cursor_zoom(0.0, 0.0, MAX_ZOOM, 100.0, 100.0, 16.0),
            None
        );
    }

    #[test]
    fn pan_move_requires_left_button_drag() {
        let anchor = (100.0, 200.0, 10.0, -20.0);
        assert_eq!(apply_pan_move(anchor, 150.0, 240.0, false), None);
        assert_eq!(
            apply_pan_move(anchor, 150.0, 240.0, true),
            Some((60.0, 20.0))
        );
    }

    #[test]
    fn arrow_triangle_points_along_direction_and_rejects_degenerate() {
        let [tip, b1, b2] = arrow_triangle((10.0, 5.0), (2.0, 0.0), 12.0, 4.5).unwrap();
        assert_eq!(tip, (10.0, 5.0));
        assert!((b1.0 - (-2.0)).abs() < 1e-5 && (b1.1 - 9.5).abs() < 1e-5);
        assert!((b2.0 - (-2.0)).abs() < 1e-5 && (b2.1 - 0.5).abs() < 1e-5);

        let [ltip, lb1, lb2] = arrow_triangle((10.0, 5.0), (-1.0, 0.0), 12.0, 4.5).unwrap();
        assert_eq!(ltip, (10.0, 5.0));
        assert!((lb1.0 - 22.0).abs() < 1e-5 && (lb1.1 - 0.5).abs() < 1e-5);
        assert!((lb2.0 - 22.0).abs() < 1e-5 && (lb2.1 - 9.5).abs() < 1e-5);

        assert_eq!(arrow_triangle((0.0, 0.0), (0.0, 0.0), 12.0, 4.5), None);
        assert_eq!(arrow_triangle((0.0, 0.0), (f32::NAN, 1.0), 12.0, 4.5), None);
    }

    #[test]
    fn non_zero_dir_falls_back_past_zero_vectors() {
        assert_eq!(
            non_zero_dir([(0.0, 0.0), (0.0, 10.0), (5.0, 5.0)]),
            Some((0.0, 10.0))
        );
        assert_eq!(non_zero_dir([(0.0, 0.0), (0.0, 0.0), (0.0, 0.0)]), None);
    }
}
