//! Top bar with File/Theme/Help menu dropdown, status text, error pill, and nav toggle.

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use ichor::Event;

use crate::app::TaskmanApp;
use crate::theme::{Palette, theme_label};

pub fn render(app: &TaskmanApp, p: &Palette, cx: &mut Context<TaskmanApp>) -> impl IntoElement {
    let status_text = if app.model.loading {
        "Loading…".to_string()
    } else if let Some(ref name) = app.model.file_name {
        format!("{name} - {} nodes", app.model.graph.nodes.len())
    } else {
        format!("{} nodes (unsaved)", app.model.graph.nodes.len())
    };

    let error_msg = app.model.error.clone();
    let menu_open = app.menu_open;
    let nav_open = app.nav_open;

    div()
        .relative()
        .h(px(48.0))
        .w_full()
        .flex()
        .items_center()
        .gap(px(8.0))
        .px(px(12.0))
        .bg(p.bg_secondary)
        .border_b_1()
        .border_color(p.border_color)
        .flex_shrink_0()
        .child(
            div()
                .id("menu-toggle")
                .w(px(32.0))
                .h(px(32.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.0))
                .cursor_pointer()
                .bg(if menu_open {
                    p.bg_primary
                } else {
                    gpui::transparent_black()
                })
                .hover(|s| s.bg(p.bg_primary))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.menu_open = !this.menu_open;
                    cx.notify();
                }))
                .child("≡"),
        )
        .child(
            div()
                .text_sm()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(p.text_primary)
                .child("Taskman"),
        )
        .child(div().w(px(1.0)).h(px(20.0)).bg(p.border_color).mx(px(4.0)))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .text_xs()
                .text_color(p.text_secondary)
                .truncate()
                .child(status_text),
        )
        .children(error_msg.map(|msg| {
            div()
                .id("error-pill")
                .flex()
                .items_center()
                .gap(px(6.0))
                .px(px(8.0))
                .py(px(4.0))
                .rounded(px(6.0))
                .bg(p.bg_primary)
                .border_1()
                .border_color(p.semantic_overdue)
                .text_xs()
                .text_color(p.semantic_overdue)
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.dispatch(Event::DismissError, cx);
                }))
                .child(format!("Error: {msg}  ×"))
        }))
        .child(
            div()
                .id("nav-toggle")
                .w(px(32.0))
                .h(px(32.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.0))
                .cursor_pointer()
                .hover(|s| s.bg(p.bg_primary))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.nav_open = !this.nav_open;
                    cx.notify();
                }))
                .child(if nav_open { "◧" } else { "▤" }),
        )
}

/// Render the open sandwich menu above the canvas and nav panel with a
/// transparent click-away backdrop.
pub fn render_menu_overlay(
    app: &TaskmanApp,
    p: &Palette,
    cx: &mut Context<TaskmanApp>,
) -> Option<AnyElement> {
    if !app.menu_open {
        return None;
    }
    let active_theme_label = theme_label(app.model.theme.active);
    Some(
        div()
            .id("menu-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .on_click(cx.listener(|this, _, _, cx| {
                this.menu_open = false;
                cx.notify();
            }))
            .child(render_menu(p, active_theme_label, cx))
            .into_any_element(),
    )
}

fn menu_item(
    id: &'static str,
    label: String,
    p: &Palette,
    on_click: impl Fn(&mut TaskmanApp, &mut Context<TaskmanApp>) + 'static,
    cx: &mut Context<TaskmanApp>,
) -> AnyElement {
    div()
        .id(id)
        .w_full()
        .px(px(12.0))
        .py(px(7.0))
        .text_xs()
        .text_color(p.text_primary)
        .cursor_pointer()
        .hover(|s| s.bg(p.bg_primary))
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            this.menu_open = false;
            on_click(this, cx);
        }))
        .child(label)
        .into_any_element()
}

fn section_label(text: &'static str, p: &Palette) -> AnyElement {
    div()
        .px(px(12.0))
        .pt(px(6.0))
        .pb(px(3.0))
        .text_xs()
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(p.text_secondary)
        .child(text)
        .into_any_element()
}

fn render_menu(
    p: &Palette,
    active_theme_label: &'static str,
    cx: &mut Context<TaskmanApp>,
) -> AnyElement {
    div()
        .id("menu-dropdown")
        .absolute()
        .top(px(46.0))
        .left(px(12.0))
        .w(px(210.0))
        .occlude()
        .bg(p.bg_secondary)
        .border_1()
        .border_color(p.border_color)
        .rounded(px(8.0))
        .overflow_hidden()
        .on_click(cx.listener(|_, _, _, cx| {
            cx.stop_propagation();
        }))
        .child(
            div()
                .py(px(4.0))
                .border_b_1()
                .border_color(p.border_color)
                .child(section_label("FILE", p))
                .child(menu_item(
                    "menu-new",
                    "New".into(),
                    p,
                    |this, cx| this.dispatch(Event::NewWorkspace, cx),
                    cx,
                ))
                .child(menu_item(
                    "menu-open",
                    "Open…".into(),
                    p,
                    |this, cx| this.dispatch(Event::RequestOpenFile, cx),
                    cx,
                ))
                .child(menu_item(
                    "menu-save-as",
                    "Save As…".into(),
                    p,
                    |this, cx| this.dispatch(Event::RequestSaveAs, cx),
                    cx,
                )),
        )
        .child(
            div()
                .py(px(4.0))
                .border_b_1()
                .border_color(p.border_color)
                .child(section_label("THEME", p))
                .child(menu_item(
                    "menu-theme",
                    active_theme_label.to_string(),
                    p,
                    |this, cx| {
                        this.theme_modal_open = true;
                        cx.notify();
                    },
                    cx,
                )),
        )
        .child(
            div()
                .py(px(4.0))
                .child(section_label("HELP", p))
                .child(menu_item(
                    "menu-about",
                    "About".into(),
                    p,
                    |this, cx| {
                        this.about_open = true;
                        cx.notify();
                    },
                    cx,
                ))
                .child(menu_item(
                    "menu-sample",
                    "Load Sample".into(),
                    p,
                    |this, cx| this.dispatch(Event::RequestLoadSample, cx),
                    cx,
                )),
        )
        .into_any_element()
}
