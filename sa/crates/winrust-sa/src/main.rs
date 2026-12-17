//! WinRust SA: a GPUI app on Ely that shows the standalone WinRust components.

mod app;
mod demo;
mod handlers;
mod overlay;
mod platform;

use app::SaApp;
use ely_gpui_component::{
    Assets,
    theme::{Mode, Theme},
};
use gpui::{
    App, AppContext as _, Bounds, TaskExt as _, TitlebarOptions, WindowBounds, WindowOptions, px,
    size,
};

fn main() {
    gpui_platform::application()
        .with_assets(Assets)
        .run(|cx: &mut App| {
            ely_gpui_component::init(cx).expect("Ely failed to start");
            Theme::set_mode_now(Mode::Dark, cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1180.0), px(760.0)),
                    cx,
                ))),
                window_min_size: Some(size(px(780.0), px(520.0))),
                titlebar: Some(TitlebarOptions {
                    title: Some("WinRust SA".into()),
                    appears_transparent: false,
                    traffic_light_position: None,
                }),
                ..Default::default()
            };
            cx.open_window(options, |window, cx| {
                let focus = cx.focus_handle();
                window.focus(&focus, cx);
                cx.new(|cx| SaApp::new(focus, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
