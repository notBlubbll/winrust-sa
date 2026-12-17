//! A list of desktop windows with the actions a taskbar offers.

use std::rc::Rc;

use ely_gpui_component::{
    buttons::IconButton,
    data_display::Badge,
    primitives::IconName,
    theme::{ActiveTheme, ControlSize, Radius, TextSize},
};
use gpui::{
    App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, prelude::*, px,
};

/// One window in a [`WindowList`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowRow {
    /// Its handle, as a plain number.
    pub id: isize,
    /// Its title.
    pub title: SharedString,
    /// The program that owns it, such as `winrust-sa.exe`.
    pub app: SharedString,
    /// Whether it is minimized.
    pub minimized: bool,
    /// Whether it is in front right now.
    pub active: bool,
}

/// What a row's buttons ask the host to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowAction {
    /// Bring it to the front.
    Activate,
    /// Minimize it.
    Minimize,
    /// Ask it to close.
    Close,
    /// Snap it to the left half.
    SnapLeft,
    /// Snap it to the right half.
    SnapRight,
    /// Maximize it.
    Maximize,
}

/// Runs with the window and the action picked.
pub type OnWindowAction = Rc<dyn Fn(isize, WindowAction, &mut Window, &mut App)>;

/// A column of windows, each with its title, program and action buttons.
#[derive(IntoElement)]
pub struct WindowList {
    rows: Vec<WindowRow>,
    on_action: Option<OnWindowAction>,
    empty: SharedString,
}

impl WindowList {
    /// A list of `rows`; without [`WindowList::on_action`], its buttons do nothing.
    pub fn new(rows: impl IntoIterator<Item = WindowRow>) -> Self {
        Self {
            rows: rows.into_iter().collect(),
            on_action: None,
            empty: "No windows".into(),
        }
    }

    /// Runs with each button pressed.
    pub fn on_action(
        mut self,
        handler: impl Fn(isize, WindowAction, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_action = Some(Rc::new(handler));
        self
    }

    /// The text shown when there is no row.
    pub fn empty(mut self, text: impl Into<SharedString>) -> Self {
        self.empty = text.into();
        self
    }
}

impl RenderOnce for WindowList {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let on_action = self.on_action;
        let rows = self.rows;
        let empty = self.empty;

        let button = |id: isize, action: WindowAction, icon: IconName, tip: &'static str| {
            let on_action = on_action.clone();
            IconButton::new((tip, id as usize), icon)
                .tooltip(tip)
                .size(ControlSize::Sm)
                .on_click(move |_, window, cx| {
                    if let Some(handler) = &on_action {
                        handler(id, action, window, cx);
                    }
                })
        };

        div()
            .flex()
            .flex_col()
            .gap_1()
            .when(rows.is_empty(), |column| {
                column.child(
                    div()
                        .p_4()
                        .text_size(theme.text_size(TextSize::Base))
                        .text_color(colors.fg_muted)
                        .child(empty),
                )
            })
            .children(rows.into_iter().enumerate().map(|(index, row)| {
                let id = row.id;
                div()
                    .id(("window-row", index))
                    .group("window-row")
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .rounded(theme.radius(Radius::Md))
                    .border_1()
                    .border_color(if row.active { colors.accent } else { colors.border })
                    .bg(if row.active { colors.accent.opacity(0.08) } else { colors.surface })
                    .hover(|style| style.bg(colors.hover))
                    .child(
                        div()
                            .size(px(8.0))
                            .flex_none()
                            .rounded_full()
                            .bg(if row.active { colors.accent } else { colors.border_strong }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(theme.text_size(TextSize::Base))
                                    .text_color(colors.fg)
                                    .child(row.title),
                            )
                            .child(
                                div()
                                    .text_size(theme.text_size(TextSize::Xs))
                                    .text_color(colors.fg_muted)
                                    .child(row.app),
                            ),
                    )
                    .when(row.minimized, |row| row.child(Badge::new("Minimized")))
                    .child(button(id, WindowAction::Activate, IconName::AppWindow, "Activate"))
                    .child(button(id, WindowAction::Minimize, IconName::Minus, "Minimize"))
                    .child(button(id, WindowAction::SnapLeft, IconName::AlignStartHorizontal, "Snap left"))
                    .child(button(id, WindowAction::SnapRight, IconName::AlignEndHorizontal, "Snap right"))
                    .child(button(id, WindowAction::Maximize, IconName::Maximize2, "Maximize"))
                    .child(button(id, WindowAction::Close, IconName::X, "Close"))
            }))
    }
}
