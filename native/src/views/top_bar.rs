//! Top bar with File/Theme/Help menu dropdown, status text, error pill, and nav toggle.

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, AppContext, Context, Hsla, InteractiveElement, IntoElement, ParentElement,
    Render, StatefulInteractiveElement, Styled, Window, WindowControlArea, div, px, rems, svg,
};
use ichor::{EdgeArrowStyle, Event};

use crate::app::TaskmanApp;
use crate::theme::{Palette, theme_label};

const GITHUB_URL: &str = "https://github.com/mdsolarflare/taskman";
const GITHUB_ICON_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="black"><path d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.013 8.013 0 0016 8c0-4.42-3.58-8-8-8z"/></svg>"#;
const WIN_MIN_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" viewBox="0 0 10 10" fill="black"><rect x="0" y="4.5" width="10" height="1"/></svg>"#;
const WIN_MAX_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" viewBox="0 0 10 10" fill="black"><path fill-rule="evenodd" d="M0 0h10v10H0V0zm1 1v8h8V1H1z"/></svg>"#;
const WIN_RESTORE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" viewBox="0 0 10 10" fill="black"><path fill-rule="evenodd" d="M2 0h8v8H8v2H0V2h2V0zm1 1v1h5v5h1V1H3zM1 3v6h6V3H1z"/></svg>"#;
const WIN_CLOSE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" viewBox="0 0 10 10" fill="black"><path d="M0.7 0L5 4.3L9.3 0L10 0.7L5.7 5L10 9.3L9.3 10L5 5.7L0.7 10L0 9.3L4.3 5L0 0.7L0.7 0Z"/></svg>"#;

struct SimpleTooltip {
    text: String,
    bg: Hsla,
    border: Hsla,
    fg: Hsla,
}

impl Render for SimpleTooltip {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        // GPUI lays out tooltips with `AvailableSpace::min_size()`, so `max_w`
        // alone measures text unwrapped and can clip past the box or bottom.
        // Shape each line against a capped width and pass a definite width to
        // every line child so measurement, wrapping, and painting agree.
        let mut text_style = window.text_style();
        text_style.font_size = rems(0.75).into();
        let rem_size = window.rem_size();
        let font_size = text_style.font_size.to_pixels(rem_size);
        let line_height = text_style.line_height_in_pixels(rem_size);
        let max_inner_w = px((f32::from(window.viewport_size().width) - 48.0).clamp(160.0, 480.0));

        let mut content_w = px(0.0);
        for raw_line in self.text.lines() {
            if raw_line.is_empty() {
                continue;
            }
            let run = text_style.to_run(raw_line.len());
            if let Ok(lines) = window.text_system().shape_text(
                raw_line.to_string().into(),
                font_size,
                &[run],
                Some(max_inner_w),
                None,
            ) {
                for line in lines {
                    content_w = content_w.max(line.size(line_height).width);
                }
            }
        }
        let inner_w = if content_w > px(0.0) {
            px(f32::from(content_w).ceil() + 4.0)
        } else {
            px(320.0)
        };

        div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .px(px(8.0))
            .py(px(5.0))
            .bg(self.bg)
            .border_1()
            .border_color(self.border)
            .rounded(px(6.0))
            .text_xs()
            .text_color(self.fg)
            .children(
                self.text
                    .lines()
                    .map(|line| div().w(inner_w).flex_shrink_0().child(line.to_string())),
            )
    }
}

fn auto_save_indicator_state(app: &TaskmanApp, p: &Palette) -> (Hsla, &'static str, f32, String) {
    if let Some(ref err) = app.last_save_error {
        let mut tip = format!("Auto-save error: {err}");
        if let Some(ref path) = app.active_path {
            tip.push_str(&format!("\nFile: {}", path.display()));
        }
        return (p.semantic_overdue, "Auto-save error", 1.0, tip);
    }

    if let Some(ref path) = app.active_path {
        let tip = format!(
            "Auto-save is ON. Changes are written to disk automatically after each edit.\nFile: {}",
            path.display()
        );
        return (p.accent, "Auto-save on", 1.0, tip);
    }

    let mut tip =
        "Auto-save is not available yet. Use Open / Save As to track a file first.".to_string();
    if let Some(ref name) = app.model.file_name {
        tip.push_str(&format!(
            "\nLast session file: {name} (re-open to resume auto-save)."
        ));
    }
    (p.border_color, "Auto-save off", 0.55, tip)
}

fn make_tooltip(
    text: String,
    p: &Palette,
) -> impl Fn(&mut Window, &mut App) -> gpui::AnyView + 'static {
    let bg = p.bg_secondary;
    let border = p.border_color;
    let fg = p.text_primary;
    move |_window, cx| {
        let text = text.clone();
        cx.new(|_| SimpleTooltip {
            text,
            bg,
            border,
            fg,
        })
        .into()
    }
}

/// Native Windows caption button. Clicks are intentionally NOT intercepted with
/// `on_click`: `gpui_platform_windows` handles `HTMINBUTTON` / `HTMAXBUTTON` /
/// `HTCLOSE` natively in `WM_NCLBUTTONUP` (including Windows 11 Snap Layouts).
fn window_control_button(
    id: &'static str,
    area: WindowControlArea,
    icon_svg: &'static [u8],
    hover_bg: Hsla,
    hover_fg: Hsla,
    p: &Palette,
) -> AnyElement {
    div()
        .id(id)
        .group(id)
        .w(px(46.0))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .window_control_area(area)
        .hover(move |s| s.bg(hover_bg))
        .child(
            // GPUI's `svg()` reads its own `style.text.color`, not the parent's
            // inherited text style, so color must be set directly on `svg()`.
            svg()
                .data(icon_svg)
                .size(px(10.0))
                .text_color(p.text_primary)
                .group_hover(id, move |s| s.text_color(hover_fg)),
        )
        .into_any_element()
}

pub fn render(
    app: &TaskmanApp,
    p: &Palette,
    window: &Window,
    cx: &mut Context<TaskmanApp>,
) -> impl IntoElement {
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
    let custom_win_chrome = cfg!(target_os = "windows");
    let max_icon = if window.is_maximized() {
        WIN_RESTORE_SVG
    } else {
        WIN_MAX_SVG
    };
    let (dot_color, autosave_label, autosave_opacity, autosave_tooltip) =
        auto_save_indicator_state(app, p);
    let autosave_text_color = if app.last_save_error.is_some() {
        p.semantic_overdue
    } else {
        p.text_secondary
    };

    div()
        .relative()
        .h(px(48.0))
        .w_full()
        .flex()
        .items_center()
        .gap(px(8.0))
        .pl(px(12.0))
        .pr(px(if custom_win_chrome { 0.0 } else { 12.0 }))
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
        // Only the non-interactive title + status strip registers as Drag so
        // adjacent buttons and tooltips keep receiving client mouse events.
        .child(
            div()
                .flex_1()
                .h_full()
                .min_w(px(0.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .when(custom_win_chrome, |d| {
                    d.window_control_area(WindowControlArea::Drag)
                })
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(p.text_primary)
                        .flex_shrink_0()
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
                ),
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
                .id("github-link")
                .w(px(32.0))
                .h(px(32.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.0))
                .cursor_pointer()
                .hover(|s| s.bg(p.bg_primary))
                .tooltip(make_tooltip("View source on GitHub".to_string(), p))
                .on_click(cx.listener(|_, _, _, cx| {
                    cx.open_url(GITHUB_URL);
                }))
                .child(
                    svg()
                        .data(GITHUB_ICON_SVG)
                        .size(px(16.0))
                        .text_color(p.text_primary),
                ),
        )
        .child(
            div()
                .id("autosave-indicator")
                .flex()
                .items_center()
                .gap(px(5.0))
                .px(px(8.0))
                .py(px(4.0))
                .rounded(px(999.0))
                .bg(p.bg_primary)
                .border_1()
                .border_color(p.border_color)
                .opacity(autosave_opacity)
                .flex_shrink_0()
                .tooltip(make_tooltip(autosave_tooltip, p))
                .child(div().w(px(8.0)).h(px(8.0)).rounded_full().bg(dot_color))
                .child(
                    div()
                        .text_xs()
                        .text_color(autosave_text_color)
                        .child(autosave_label),
                ),
        )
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
        .when(custom_win_chrome, |bar| {
            bar.child(
                div()
                    .h_full()
                    .flex()
                    .items_center()
                    .ml(px(4.0))
                    .flex_shrink_0()
                    .child(window_control_button(
                        "win-min",
                        WindowControlArea::Min,
                        WIN_MIN_SVG,
                        p.bg_primary,
                        p.text_primary,
                        p,
                    ))
                    .child(window_control_button(
                        "win-max",
                        WindowControlArea::Max,
                        max_icon,
                        p.bg_primary,
                        p.text_primary,
                        p,
                    ))
                    .child(window_control_button(
                        "win-close",
                        WindowControlArea::Close,
                        WIN_CLOSE_SVG,
                        gpui::rgb(0xe81123).into(),
                        gpui::white(),
                        p,
                    )),
            )
        })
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
    let active_arrow_style = app.model.edge_arrow_style;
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
            .child(render_menu(p, active_theme_label, active_arrow_style, cx))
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

fn arrow_menu_item(
    id: &'static str,
    symbol: &'static str,
    label: &'static str,
    style: EdgeArrowStyle,
    active: bool,
    p: &Palette,
    cx: &mut Context<TaskmanApp>,
) -> AnyElement {
    div()
        .id(id)
        .w_full()
        .px(px(12.0))
        .py(px(7.0))
        .flex()
        .items_center()
        .justify_between()
        .text_xs()
        .font_weight(if active {
            gpui::FontWeight::SEMIBOLD
        } else {
            gpui::FontWeight::NORMAL
        })
        .text_color(if active { p.accent } else { p.text_primary })
        .cursor_pointer()
        .hover(|s| s.bg(p.bg_primary))
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            this.menu_open = false;
            this.dispatch(Event::SetEdgeArrowStyle { style }, cx);
        }))
        .child(format!("{symbol}  {label}"))
        .children(active.then_some("✓"))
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
    active_arrow_style: EdgeArrowStyle,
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
                .border_b_1()
                .border_color(p.border_color)
                .child(section_label("EDGE ARROWS", p))
                .child(arrow_menu_item(
                    "menu-arrow-right",
                    "→",
                    "Right",
                    EdgeArrowStyle::Right,
                    active_arrow_style == EdgeArrowStyle::Right,
                    p,
                    cx,
                ))
                .child(arrow_menu_item(
                    "menu-arrow-left",
                    "←",
                    "Left",
                    EdgeArrowStyle::Left,
                    active_arrow_style == EdgeArrowStyle::Left,
                    p,
                    cx,
                ))
                .child(arrow_menu_item(
                    "menu-arrow-both",
                    "↔",
                    "Both",
                    EdgeArrowStyle::Both,
                    active_arrow_style == EdgeArrowStyle::Both,
                    p,
                    cx,
                ))
                .child(arrow_menu_item(
                    "menu-arrow-none",
                    "—",
                    "None",
                    EdgeArrowStyle::None,
                    active_arrow_style == EdgeArrowStyle::None,
                    p,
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
                    |this, cx| this.request_load_sample(cx),
                    cx,
                )),
        )
        .into_any_element()
}
