mod bridge;
mod images;
mod models;
mod player;
mod state;
mod theme;
mod ui;

use gpui::{App, Bounds, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size};
use gpui_platform::application;

use crate::ui::app_view::HongguoApp;

fn main() {
    application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1260.0), px(820.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("红果短剧 · GPUI 客户端".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |_window, cx| cx.new(HongguoApp::new),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
