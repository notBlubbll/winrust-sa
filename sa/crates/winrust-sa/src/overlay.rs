//! The taskbar overlay window's view.

use std::time::Duration;

use ely_gpui_component::{
    primitives::FocusScope,
    theme::ActiveTheme,
};
use gpui::{
    Context, FocusHandle, IntoElement, ParentElement, Render, SharedString, Styled, WeakEntity,
    Window, div, px,
};
use winrust_ui::{OverlayBar, WindowRow};

use crate::app::SaApp;

/// The bar drawn in the overlay window: the windows, the clock and a close button.
pub struct OverlayView {
    focus: FocusHandle,
    app: WeakEntity<SaApp>,
    windows: Vec<WindowRow>,
    now: SharedString,
    date: SharedString,
    started: bool,
}

impl OverlayView {
    /// A bar over `app`, refreshed every second once it renders.
    pub fn new(app: WeakEntity<SaApp>, focus: FocusHandle) -> Self {
        let (now, date) = clock();
        Self {
            focus,
            app,
            windows: rows(),
            now,
            date,
            started: false,
        }
    }

    fn refresh(&mut self) {
        self.windows = rows();
        (self.now, self.date) = clock();
    }
}

/// The open windows as overlay rows, in z-order.
fn rows() -> Vec<WindowRow> {
    let active = winrust_win32::foreground();
    winrust_win32::list_windows()
        .into_iter()
        .map(|window| {
            let id = window.id();
            WindowRow {
                id,
                title: window.title.into(),
                app: window.exe_name.into(),
                minimized: window.minimized,
                active: active == Some(id),
            }
        })
        .collect()
}

fn clock() -> (SharedString, SharedString) {
    let now = jiff::Zoned::now();
    (
        now.strftime("%H:%M").to_string().into(),
        now.strftime("%a, %d %b").to_string().into(),
    )
}

impl Render for OverlayView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.started {
            self.started = true;
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_secs(1))
                        .await;
                    if this
                        .update(cx, |view, cx| {
                            view.refresh();
                            cx.notify();
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .detach();
        }
        let theme = cx.theme();
        let app = self.app.clone();
        div()
            .size_full()
            .bg(theme.colors.overlay)
            .p(px(4.0))
            .child(
                FocusScope::new(&self.focus).root().size_full().child(
                    OverlayBar::new(self.windows.clone(), self.now.clone(), self.date.clone())
                        .on_activate(|id, _, _| winrust_win32::activate(id))
                        .on_disable(move |window, cx| {
                            if let Some(app) = app.upgrade() {
                                let _ = app.update(cx, |app, cx| {
                                    app.overlay_closed();
                                    cx.notify();
                                });
                            }
                            window.remove_window();
                        }),
                ),
            )
    }
}
