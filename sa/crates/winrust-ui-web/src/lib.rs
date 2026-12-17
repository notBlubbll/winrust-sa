//! The WinRust SA components in a browser: the same GPUI views on the web target.
//!
//! Built for `wasm32-unknown-unknown` and loaded by `index.html`; on other targets it is
//! an empty library, so the workspace still checks natively.

#[cfg(target_family = "wasm")]
mod web {
    use std::rc::Rc;

    use ely_gpui_component::{
        Assets,
        layout::Card,
        primitives::FocusScope,
        theme::{ActiveTheme, Mode, TextSize, Theme},
        typography::Heading,
    };
    use gpui::{
        App, AppContext as _, Context, Entity, FocusHandle, IntoElement, ParentElement, Render,
        Styled, Window, WindowOptions, div, px,
    };
    use wasm_bindgen::prelude::*;
    use winrust_ui::{FileBrowser, MemoryFs, OverlayBar, WindowList, WindowRow};

    /// The page: the overlay bar, the window list and the file browser, on memory.
    struct Demo {
        focus: FocusHandle,
        browser: Entity<FileBrowser>,
    }

    impl Render for Demo {
        fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let theme = cx.theme();
            let colors = &theme.colors;
            let rows = vec![
                WindowRow {
                    id: 1,
                    title: "WinRust SA in the browser".into(),
                    app: "winrust-ui-web".into(),
                    minimized: false,
                    active: true,
                },
                WindowRow {
                    id: 2,
                    title: "main.rs".into(),
                    app: "winrust-sa.exe".into(),
                    minimized: false,
                    active: false,
                },
                WindowRow {
                    id: 3,
                    title: "Taskbar overlay".into(),
                    app: "winrust-sa.exe".into(),
                    minimized: true,
                    active: false,
                },
            ];
            FocusScope::new(&self.focus)
                .root()
                .size_full()
                .flex()
                .flex_col()
                .gap_4()
                .p_6()
                .bg(colors.bg)
                .text_color(colors.fg)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(Heading::h1("WinRust SA in the browser"))
                        .child(
                            div()
                                .text_size(theme.text_size(TextSize::Sm))
                                .text_color(colors.fg_muted)
                                .child("The same components as the desktop app, on GPUI's web target, with an in-memory file system."),
                        ),
                )
                .child(
                    div()
                        .h(px(52.0))
                        .flex_none()
                        .child(OverlayBar::new(rows.clone(), "14:05", "Thu, 17 Dec")),
                )
                .child(
                    div()
                        .flex()
                        .gap_4()
                        .flex_1()
                        .min_h_0()
                        .child(
                            Card::new().child(
                                div()
                                    .w(px(380.0))
                                    .flex_none()
                                    .child(WindowList::new(rows)),
                            ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .min_h_0()
                                .child(self.browser.clone()),
                        ),
                )
        }
    }

    /// The entry point `index.html` starts.
    #[wasm_bindgen(start)]
    pub fn start() {
        gpui_platform::web_init();
        // One thread: a static site gets no shared memory.
        gpui_platform::single_threaded_web()
            .with_assets(Assets)
            .run(|cx: &mut App| {
                ely_gpui_component::init(cx).expect("Ely failed to start");
                Theme::set_mode_now(Mode::Dark, cx);
                cx.open_window(WindowOptions::default(), |window, cx| {
                    let focus = cx.focus_handle();
                    window.focus(&focus, cx);
                    cx.new(|cx| Demo {
                        focus,
                        browser: cx.new(|_| FileBrowser::new(Rc::new(MemoryFs::demo()))),
                    })
                })
                .detach();
            });
    }
}

#[cfg(target_family = "wasm")]
pub use web::start;
