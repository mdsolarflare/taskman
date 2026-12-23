//! Taskman native desktop entry point (GPUI 0.3.0).

mod app;
mod effects;
mod theme;
mod views;

use gpui::{App, AppContext, Bounds, QuitMode, TaskExt, WindowBounds, WindowOptions, px, size};
use gpui_platform::application;

use crate::app::TaskmanApp;

fn main() {
    application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            let bounds = Bounds::centered(None, size(px(1280.0), px(800.0)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(gpui::TitlebarOptions {
                        title: Some("Taskman".into()),
                        appears_transparent: cfg!(target_os = "windows"),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                |_window, cx| cx.new(TaskmanApp::new),
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
