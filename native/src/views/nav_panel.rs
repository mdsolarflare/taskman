//! Right-hand navigation tree sidebar driven by `ichor::nav::build_nav_tree`.

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use ichor::nav::NavEntry;
use ichor::{DeadlineStatus, Event, NavFilter};

use crate::app::TaskmanApp;
use crate::theme::Palette;

pub fn render(
    app: &TaskmanApp,
    entries: &[NavEntry],
    p: &Palette,
    window_size: (f32, f32),
    cx: &mut Context<TaskmanApp>,
) -> impl IntoElement {
    let filter = app.model.nav_filter.clone();
    let selected = app.model.selected_node_id;
    let total = app.model.graph.nodes.len();

    let rows: Vec<AnyElement> = entries
        .iter()
        .filter_map(|entry| {
            let node = app.model.graph.get_node(entry.id)?;
            let is_selected = selected == Some(entry.id);
            let is_important = node.important == Some(true);
            let is_done = node.done == Some(true);
            let indent = 12.0 + (entry.depth as f32) * 16.0;
            let node_id = entry.id;
            let name = node.name.clone();
            let dl_status = entry.deadline_status;

            let mut row = div()
                .id(("nav-row", node_id as u64))
                .w_full()
                .flex()
                .items_center()
                .gap(px(4.0))
                .py(px(6.0))
                .pr(px(10.0))
                .pl(px(if is_selected { 9.0 } else { indent }))
                .border_l_1()
                .border_color(if is_selected {
                    p.accent
                } else {
                    gpui::transparent_black()
                })
                .bg(if is_selected {
                    p.bg_primary
                } else {
                    gpui::transparent_black()
                })
                .text_xs()
                .text_color(if is_selected {
                    p.text_primary
                } else {
                    p.text_secondary
                })
                .cursor_pointer()
                .hover(|s| s.bg(p.bg_primary))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.dispatch(Event::SelectNode { id: Some(node_id) }, cx);
                    this.center_on_node(node_id, window_size);
                    cx.notify();
                }));

            if dl_status != DeadlineStatus::Ok {
                row = row.child(
                    div()
                        .w(px(6.0))
                        .h(px(6.0))
                        .rounded_full()
                        .flex_shrink_0()
                        .bg(p.semantic_overdue),
                );
            }
            if is_important {
                row = row.child(
                    div()
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(p.semantic_overdue)
                        .child("!"),
                );
            }

            let mut name_el = div().flex_1().min_w(px(0.0)).truncate().child(name);
            if is_done {
                name_el = name_el.line_through().opacity(0.5);
            }
            row = row.child(name_el);
            Some(row.into_any_element())
        })
        .collect();

    let f_imp = filter.clone();
    let f_dl = filter.clone();
    let f_done = filter.clone();

    div()
        .w(px(240.0))
        .h_full()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .bg(p.bg_secondary)
        .border_l_1()
        .border_color(p.border_color)
        .child(
            div()
                .h(px(40.0))
                .flex()
                .items_center()
                .justify_center()
                .border_b_1()
                .border_color(p.border_color)
                .text_xs()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(p.text_secondary)
                .child("TASKS"),
        )
        .child(
            div()
                .flex()
                .gap(px(4.0))
                .p(px(6.0))
                .border_b_1()
                .border_color(p.border_color)
                .child(filter_chip(
                    "filter-important",
                    "!",
                    f_imp.important,
                    p,
                    move |this, cx| {
                        this.dispatch(
                            Event::SetNavFilter {
                                filter: NavFilter {
                                    important: !f_imp.important,
                                    ..f_imp.clone()
                                },
                            },
                            cx,
                        );
                    },
                    cx,
                ))
                .child(filter_chip(
                    "filter-deadline",
                    "Due",
                    f_dl.deadline,
                    p,
                    move |this, cx| {
                        this.dispatch(
                            Event::SetNavFilter {
                                filter: NavFilter {
                                    deadline: !f_dl.deadline,
                                    ..f_dl.clone()
                                },
                            },
                            cx,
                        );
                    },
                    cx,
                ))
                .child(filter_chip(
                    "filter-done",
                    "Hide Done",
                    f_done.done,
                    p,
                    move |this, cx| {
                        this.dispatch(
                            Event::SetNavFilter {
                                filter: NavFilter {
                                    done: !f_done.done,
                                    ..f_done.clone()
                                },
                            },
                            cx,
                        );
                    },
                    cx,
                )),
        )
        .child(
            div()
                .id("nav-list")
                .flex_1()
                .min_h(px(0.0))
                .overflow_y_scroll()
                .children(rows),
        )
        .child(
            div()
                .h(px(24.0))
                .flex()
                .items_center()
                .justify_center()
                .border_t_1()
                .border_color(p.border_color)
                .text_xs()
                .text_color(p.text_secondary)
                .child(format!("{} / {total} tasks", entries.len())),
        )
}

fn filter_chip(
    id: &'static str,
    label: &'static str,
    active: bool,
    p: &Palette,
    on_click: impl Fn(&mut TaskmanApp, &mut Context<TaskmanApp>) + 'static,
    cx: &mut Context<TaskmanApp>,
) -> AnyElement {
    div()
        .id(id)
        .px(px(6.0))
        .py(px(3.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(if active { p.accent } else { p.border_color })
        .bg(if active {
            p.bg_primary
        } else {
            gpui::transparent_black()
        })
        .text_xs()
        .text_color(if active { p.accent } else { p.text_secondary })
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
        .child(label)
        .into_any_element()
}
