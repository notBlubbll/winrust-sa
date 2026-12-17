//! The main window: one page per part of the app.

use std::rc::Rc;
use std::time::Duration;

use ely_gpui_component::{
    buttons::{Button, ButtonVariant, IconButton},
    data_display::Badge,
    feedback::Alert,
    forms::Switch,
    layout::{Card, CardHeader},
    primitives::{FocusScope, Icon, IconName, Severity},
    theme::{ActiveTheme, IconSize, Mode, Radius, TextSize, Theme},
    typography::Heading,
};
use gpui::{
    AnyElement, AnyWindowHandle, AppContext as _, Bounds, Context, Entity, FocusHandle,
    FontWeight, IntoElement, ParentElement, Render, SharedString, Styled, TaskExt as _,
    TitlebarOptions, Window, WindowBounds, WindowKind, WindowOptions, div, point, prelude::*, px,
    size, transparent_black,
};
use winrust_ui::{DiskFs, FileBrowser, WindowAction, WindowList, WindowRow};
use winrust_win32::{AppWindow, OverlayPlacement, SnapWatcher, SnapZone};

use crate::demo::{DemoKind, DemoView};
use crate::handlers::{self, ClickHandler, FlagHandler, ValueHandler};
use crate::overlay::OverlayView;
use crate::platform;

/// A page of the main window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Overview,
    Files,
    Windows,
    Settings,
}

impl Page {
    const ALL: [Page; 4] = [Page::Overview, Page::Files, Page::Windows, Page::Settings];

    fn label(self) -> &'static str {
        match self {
            Page::Overview => "Overview",
            Page::Files => "Files",
            Page::Windows => "Windows",
            Page::Settings => "Settings",
        }
    }

    fn icon(self) -> IconName {
        match self {
            Page::Overview => IconName::LayoutDashboard,
            Page::Files => IconName::FolderOpen,
            Page::Windows => IconName::AppWindow,
            Page::Settings => IconName::Settings,
        }
    }
}

/// The taskbar overlay's height, in logical pixels.
const OVERLAY_HEIGHT: f32 = 52.0;

/// The app: reusable components wired to the Win32 layer.
pub struct SaApp {
    focus: FocusHandle,
    page: Page,
    dark: bool,
    overlay: Option<AnyWindowHandle>,
    overlay_on: bool,
    snapping: bool,
    magnet: i32,
    snap_watcher: SnapWatcher,
    windows: Vec<AppWindow>,
    browser: Entity<FileBrowser>,
    demos_opened: usize,
}

impl SaApp {
    /// The app, with its file browser rooted at the exe's folder and its watcher off.
    pub fn new(focus: FocusHandle, cx: &mut Context<Self>) -> Self {
        let browser = cx.new(|_| {
            FileBrowser::new(Rc::new(DiskFs::new(platform::exe_dir()))).on_open_file(
                |path, _, _| {
                    winrust_win32::open_path(path);
                },
            )
        });
        let windows = winrust_win32::list_windows();
        let mut this = Self {
            focus,
            page: Page::Overview,
            dark: true,
            overlay: None,
            overlay_on: false,
            snapping: false,
            magnet: 14,
            snap_watcher: SnapWatcher::start(false, 14),
            windows,
            browser,
            demos_opened: 0,
        };
        this.start_ticker(cx);
        this
    }

    /// The overlay window closed itself: forget it.
    pub fn overlay_closed(&mut self) {
        self.overlay_on = false;
        self.overlay = None;
    }

    fn start_ticker(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(2))
                    .await;
                if this
                    .update(cx, |app, cx| {
                        app.refresh(cx);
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

    /// Reads the window list again and forgets an overlay that closed.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.windows = winrust_win32::list_windows();
        if let Some(overlay) = self.overlay {
            if !cx.windows().contains(&overlay) {
                self.overlay = None;
                self.overlay_on = false;
            }
        }
    }

    fn set_page(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
        self.refresh(cx);
        cx.notify();
    }

    fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.dark = !self.dark;
        let mode = if self.dark { Mode::Dark } else { Mode::Light };
        Theme::set_mode(mode, cx);
        cx.notify();
    }

    fn set_snapping(&mut self, on: bool, cx: &mut Context<Self>) {
        self.snapping = on;
        self.snap_watcher.set_enabled(on);
        cx.notify();
    }

    fn set_magnet(&mut self, pixels: i32, cx: &mut Context<Self>) {
        self.magnet = pixels;
        self.snap_watcher.set_magnet_distance(pixels);
        cx.notify();
    }

    fn set_overlay(&mut self, on: bool, cx: &mut Context<Self>) {
        self.overlay_on = on;
        if on {
            self.open_overlay(cx);
        } else {
            self.close_overlay(cx);
        }
        cx.notify();
    }

    /// Opens the overlay bar at the bottom of the primary monitor, or keeps the one already open.
    fn open_overlay(&mut self, cx: &mut Context<Self>) {
        if let Some(handle) = self.overlay {
            if cx.windows().contains(&handle) {
                return;
            }
        }
        let area = cx.primary_display().map(|display| display.bounds()).unwrap_or_else(|| {
            Bounds::new(point(px(0.0), px(0.0)), size(px(1280.0), px(720.0)))
        });
        let bounds = Bounds::new(
            point(area.left(), area.bottom() - px(OVERLAY_HEIGHT)),
            size(area.size.width, px(OVERLAY_HEIGHT)),
        );
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            kind: WindowKind::PopUp,
            is_resizable: false,
            is_minimizable: false,
            focus: false,
            ..Default::default()
        };
        let weak = cx.entity().downgrade();
        let for_view = weak.clone();
        let opened = cx.open_window(options, move |window, cx| {
            if let Some(hwnd) = platform::hwnd(window) {
                winrust_win32::configure_overlay(hwnd);
                let scale = window.scale_factor();
                winrust_win32::place_overlay(
                    hwnd,
                    (OVERLAY_HEIGHT * scale) as i32,
                    0,
                    OverlayPlacement::OverTaskbar,
                );
            }
            let focus = cx.focus_handle();
            cx.new(|_| OverlayView::new(for_view.clone(), focus))
        });
        cx.spawn(async move |_, cx| {
            let Ok(handle) = opened.await else {
                return;
            };
            // The toggle may have been turned off while the window was opening.
            let keep = weak.update(cx, |app, _| app.overlay_on).unwrap_or(false);
            if keep {
                let _ = weak.update(cx, |app, cx| {
                    app.overlay = Some(handle.into());
                    cx.notify();
                });
            } else {
                let _ = handle.update(cx, |_, window, _| window.remove_window());
            }
        })
        .detach();
    }

    fn close_overlay(&mut self, cx: &mut Context<Self>) {
        if let Some(handle) = self.overlay.take() {
            let _ = handle.update(cx, |_, window, _| window.remove_window());
        }
        self.overlay_on = false;
    }

    /// Opens a demo window, each a little below and right of the one before.
    fn open_demo(&mut self, kind: DemoKind, cx: &mut Context<Self>) {
        self.demos_opened += 1;
        let offset = (self.demos_opened % 8) as f32 * 28.0;
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(140.0 + offset), px(120.0 + offset)),
                size(px(720.0), px(560.0)),
            ))),
            window_min_size: Some(size(px(420.0), px(320.0))),
            titlebar: Some(TitlebarOptions {
                title: Some(kind.title().into()),
                appears_transparent: false,
                traffic_light_position: None,
            }),
            ..Default::default()
        };
        cx.open_window(options, move |window, cx| {
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            cx.new(|cx| DemoView::new(kind, focus, cx))
        })
        .detach_and_log_err(cx);
    }

    fn window_action(&mut self, id: isize, action: WindowAction, cx: &mut Context<Self>) {
        match action {
            WindowAction::Activate => winrust_win32::activate(id),
            WindowAction::Minimize => winrust_win32::minimize(id),
            WindowAction::Close => winrust_win32::close(id),
            WindowAction::SnapLeft => {
                winrust_win32::snap_window(id, SnapZone::LeftHalf);
            }
            WindowAction::SnapRight => {
                winrust_win32::snap_window(id, SnapZone::RightHalf);
            }
            WindowAction::Maximize => winrust_win32::maximize(id),
        }
        self.refresh(cx);
        cx.notify();
    }

    fn rows(&self) -> Vec<WindowRow> {
        let active = winrust_win32::foreground();
        self.windows
            .iter()
            .map(|window| WindowRow {
                id: window.id(),
                title: window.title.clone().into(),
                app: window.exe_name.clone().into(),
                minimized: window.minimized,
                active: active == Some(window.id()),
            })
            .collect()
    }

    fn header(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let this = cx.entity();
        let (dark, overlay_on) = (self.dark, self.overlay_on);
        div()
            .flex()
            .items_center()
            .gap_3()
            .px_4()
            .h(px(56.0))
            .flex_none()
            .border_b_1()
            .border_color(colors.border)
            .bg(colors.surface)
            .child(
                div()
                    .size(px(28.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(theme.radius(Radius::Sm))
                    .bg(colors.accent)
                    .text_color(colors.on_accent)
                    .text_size(theme.text_size(TextSize::Xs))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("SA"),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("WinRust SA"))
                    .child(
                        div()
                            .text_size(theme.text_size(TextSize::Xs))
                            .text_color(colors.fg_muted)
                            .child("Standalone Win32 components on GPUI and Ely"),
                    ),
            )
            .child(div().flex_1())
            .child(Badge::new(if overlay_on { "overlay on" } else { "overlay off" }).dot())
            .child(
                IconButton::new("theme-toggle", if dark { IconName::Sun } else { IconName::Moon })
                    .tooltip("Switch light or dark")
                    .on_click(move |_, _, cx| {
                        this.update(cx, |app, cx| app.toggle_theme(cx));
                    }),
            )
            .into_any_element()
    }

    fn sidebar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let this = cx.entity();
        let page = self.page;
        div()
            .w(px(210.0))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .gap_1()
            .p_3()
            .border_r_1()
            .border_color(colors.border)
            .children(Page::ALL.into_iter().map(|item| {
                let active = item == page;
                let this = this.clone();
                div()
                    .id(("nav", item as usize))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .rounded(theme.radius(Radius::Md))
                    .bg(if active {
                        colors.accent.opacity(0.14)
                    } else {
                        transparent_black()
                    })
                    .text_color(if active { colors.accent } else { colors.fg_muted })
                    .hover(|style| style.bg(colors.hover))
                    .on_click(move |_, _, cx| {
                        this.update(cx, |app, cx| app.set_page(item, cx));
                    })
                    .child(Icon::new(item.icon()).size(IconSize::Sm))
                    .child(
                        div()
                            .text_size(theme.text_size(TextSize::Sm))
                            .child(item.label()),
                    )
            }))
            .child(div().flex_1())
            .child(div().p_2().child(Badge::new("GPUI · Ely")))
            .into_any_element()
    }

    fn overview(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let this = cx.entity();
        let root = platform::exe_dir();
        let (overlay_on, snapping, window_count, magnet) =
            (self.overlay_on, self.snapping, self.windows.len(), self.magnet);

        let stat = |title: &'static str, value: SharedString, note: &'static str| -> AnyElement {
            Card::new()
                .header(CardHeader::new(title))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_size(theme.text_size(TextSize::Xl))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(value),
                        )
                        .child(
                            div()
                                .text_size(theme.text_size(TextSize::Xs))
                                .text_color(colors.fg_muted)
                                .child(note),
                        ),
                )
                .into_any_element()
        };

        let demo_button = |kind: DemoKind| -> AnyElement {
            let this = this.clone();
            Button::new(("demo", kind as usize), kind.title())
                .icon(kind.icon())
                .variant(ButtonVariant::Secondary)
                .on_click(move |_, _, cx| {
                    this.update(cx, |app, cx| app.open_demo(kind, cx));
                })
                .into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .gap_5()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(Heading::h1("WinRust SA"))
                    .child(
                        div()
                            .text_size(theme.text_size(TextSize::Sm))
                            .text_color(colors.fg_muted)
                            .child("The WinRust pieces as reusable, standalone components: Win32 window services, GPUI views on Ely, and this app that wires them together."),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(stat("Windows", window_count.to_string().into(), "visible top-level windows now"))
                    .child(stat("Snapping", (if snapping { "on" } else { "off" }).into(), "drag a window to a screen edge"))
                    .child(stat("Overlay", (if overlay_on { "on" } else { "off" }).into(), "taskbar bar at the bottom"))
                    .child(stat("Magnet", format!("{magnet} px").into(), "how close an edge sticks")),
            )
            .child(
                Card::new()
                    .header(CardHeader::new("Spawn a demo window"))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .children(DemoKind::ALL.into_iter().map(demo_button)),
                    ),
            )
            .child(Alert::new("overview-root", Severity::Info, "Everything is rooted at the exe").body(format!("The file browser cannot climb above {}", root.display())))
            .into_any_element()
    }

    fn files(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        div()
            .flex()
            .flex_col()
            .gap_4()
            .size_full()
            .min_h_0()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(Heading::h2("Files"))
                    .child(
                        div()
                            .text_size(theme.text_size(TextSize::Sm))
                            .text_color(colors.fg_muted)
                            .child("The reusable file browser, reading the disk through its backend and confined to the folder the exe sits in."),
                    ),
            )
            .child(div().flex_1().min_h_0().child(self.browser.clone()))
            .into_any_element()
    }

    fn windows_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let this = cx.entity();
        let rows = self.rows();
        let snapping = self.snapping;
        let count = rows.len();

        let tile: ClickHandler = Rc::new({
            let this = this.clone();
            move |_, _, cx| {
                this.update(cx, |app, cx| {
                    let ids: Vec<isize> = app
                        .windows
                        .iter()
                        .filter(|window| !window.minimized)
                        .map(|window| window.id())
                        .collect();
                    winrust_win32::tile_windows(&ids);
                    cx.notify();
                });
            }
        });
        let refresh: ClickHandler = Rc::new({
            let this = this.clone();
            move |_, _, cx| {
                this.update(cx, |app, cx| app.set_page(Page::Windows, cx));
            }
        });
        let snap_switch: FlagHandler = Rc::new({
            let this = this.clone();
            move |on, _, cx| {
                this.update(cx, |app, cx| app.set_snapping(on, cx));
            }
        });

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(Heading::h2("Windows"))
                    .child(
                        div()
                            .text_size(theme.text_size(TextSize::Sm))
                            .text_color(colors.fg_muted)
                            .child(format!("{count} windows: activate, minimize, close, snap or maximize any of them.")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(Button::new("win-refresh", "Refresh").icon(IconName::RefreshCw).variant(ButtonVariant::Secondary).on_click(handlers::on_click(&refresh)))
                    .child(Button::new("win-tile", "Tile all").icon(IconName::LayoutGrid).variant(ButtonVariant::Secondary).on_click(handlers::on_click(&tile)))
                    .child(Switch::new("win-snap", snapping).label("Snap on drag").on_change(handlers::on_flag(&snap_switch))),
            )
            .child(WindowList::new(rows).on_action({
                let this = this.clone();
                move |id, action, _, cx| {
                    this.update(cx, |app, cx| app.window_action(id, action, cx));
                }
            }))
            .into_any_element()
    }

    fn settings(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let this = cx.entity();
        let (overlay_on, snapping, magnet) = (self.overlay_on, self.snapping, self.magnet);

        let overlay_switch: FlagHandler = Rc::new({
            let this = this.clone();
            move |on, _, cx| {
                this.update(cx, |app, cx| app.set_overlay(on, cx));
            }
        });
        let snap_switch: FlagHandler = Rc::new({
            let this = this.clone();
            move |on, _, cx| {
                this.update(cx, |app, cx| app.set_snapping(on, cx));
            }
        });
        let magnet_pick: ValueHandler = Rc::new(move |value, _, cx| {
            let pixels = value.to_string().parse().unwrap_or(14);
            this.update(cx, |app, cx| app.set_magnet(pixels, cx));
        });

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(Heading::h2("Settings"))
            .child(
                Card::new()
                    .header(CardHeader::new("Desktop integration"))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .child(
                                Switch::new("set-overlay", overlay_on)
                                    .label("Taskbar overlay")
                                    .on_change(handlers::on_flag(&overlay_switch)),
                            )
                            .child(
                                Switch::new("set-snap", snapping)
                                    .label("Snap windows dropped on a screen edge")
                                    .on_change(handlers::on_flag(&snap_switch)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .child(div().text_size(theme.text_size(TextSize::Sm)).child("Magnet distance"))
                                    .child(
                                        ely_gpui_component::buttons::SegmentedControl::new(
                                            "set-magnet",
                                            magnet.to_string(),
                                        )
                                        .segment("8", "8 px", None)
                                        .segment("14", "14 px", None)
                                        .segment("24", "24 px", None)
                                        .on_change(handlers::on_value(&magnet_pick)),
                                    ),
                            ),
                    ),
            )
            .child(
                Card::new()
                    .header(CardHeader::new("Where things live"))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .text_size(theme.text_size(TextSize::Sm))
                            .text_color(colors.fg_muted)
                            .child("winrust-win32: window inventory, snapping and overlay styles, with no UI dependency.")
                            .child("winrust-ui: the GPUI views, built on Ely, with no Win32 dependency, so a browser build can reuse them.")
                            .child("winrust-sa: this app, which composes the two."),
                    ),
            )
            .into_any_element()
    }
}

impl Render for SaApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = match self.page {
            Page::Overview => self.overview(cx),
            Page::Files => self.files(cx),
            Page::Windows => self.windows_page(cx),
            Page::Settings => self.settings(cx),
        };
        let header = self.header(cx);
        let sidebar = self.sidebar(cx);
        let theme = cx.theme();
        let colors = &theme.colors;
        FocusScope::new(&self.focus)
            .root()
            .size_full()
            .flex()
            .flex_col()
            .bg(colors.bg)
            .text_color(colors.fg)
            .child(header)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(sidebar)
                    .child(
                        div()
                            .id("page-scroll")
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .overflow_y_scroll()
                            .p_5()
                            .child(page),
                    ),
            )
    }
}
