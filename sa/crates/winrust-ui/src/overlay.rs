//! The taskbar overlay bar: the open windows, the clock and the way to turn it off.

use std::rc::Rc;

use ely_gpui_component::{
    buttons::IconButton,
    primitives::IconName,
    theme::{ActiveTheme, ControlSize, Radius, TextSize},
};
use gpui::{
    App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, prelude::*, px,
};

use crate::window_list::WindowRow;

/// Runs with a window picked.
pub type OnWindowId = Rc<dyn Fn(isize, &mut Window, &mut App)>;

/// A slim bar over the taskbar: a window button per window, the date and time, and a close button.
#[derive(IntoElement)]
pub struct OverlayBar {
    rows: Vec<WindowRow>,
    now: SharedString,
    date: SharedString,
    on_activate: Option<OnWindowId>,
    on_disable: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
}

impl OverlayBar {
    /// A bar reading `now` (such as `14:05`) and `date` (such as `Thu, 17 Dec`).
    pub fn new(rows: impl IntoIterator<Item = WindowRow>, now: impl Into<SharedString>, date: impl Into<SharedString>) -> Self {
        Self {
            rows: rows.into_iter().collect(),
            now: now.into(),
            date: date.into(),
            on_activate: None,
            on_disable: None,
        }
    }

    /// Runs when a window button is pressed.
    pub fn on_activate(mut self, handler: impl Fn(isize, &mut Window, &mut App) + 'static) -> Self {
        self.on_activate = Some(Rc::new(handler));
        self
    }

    /// Runs when the close button is pressed: the host hides the overlay.
    pub fn on_disable(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_disable = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for OverlayBar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        let on_activate = self.on_activate;
        let on_disable = self.on_disable;
        let count = self.rows.len();

        div()
            .size_full()
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .rounded(theme.radius(Radius::Lg))
            .border_1()
            .border_color(colors.border_strong)
            .bg(colors.overlay.opacity(0.97))
            .text_color(colors.fg)
            .child(
                div()
                    .flex_none()
                    .px_2()
                    .py_1()
                    .rounded(theme.radius(Radius::Sm))
                    .bg(colors.accent)
                    .text_color(colors.on_accent)
                    .text_size(theme.text_size(TextSize::Xs))
                    .child("SA"),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap_1()
                    .overflow_hidden()
                    .when(count == 0, |row| {
                        row.child(
                            div()
                                .px_2()
                                .text_size(theme.text_size(TextSize::Sm))
                                .text_color(colors.fg_muted)
                                .child("No windows"),
                        )
                    })
                    .children(self.rows.into_iter().enumerate().map(|(index, row)| {
                        let id = row.id;
                        let on_activate = on_activate.clone();
                        div()
                            .id(("overlay-window", index))
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .px_2()
                            .h(theme.control_height(ControlSize::Md))
                            .min_w_0()
                            .rounded(theme.radius(Radius::Sm))
                            .bg(if row.active { colors.accent.opacity(0.22) } else { colors.surface })
                            .text_size(theme.text_size(TextSize::Sm))
                            .hover(|style| style.bg(colors.hover))
                            .child(
                                div()
                                    .size(px(6.0))
                                    .flex_none()
                                    .rounded_full()
                                    .bg(if row.active { colors.accent } else { colors.border_strong }),
                            )
                            .child(div().max_w(px(192.0)).truncate().child(row.title))
                            .on_click(move |_, window, cx| {
                                if let Some(handler) = &on_activate {
                                    handler(id, window, cx);
                                }
                            })
                    })),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .items_end()
                    .text_color(colors.fg_muted)
                    .child(div().text_size(theme.text_size(TextSize::Xs)).child(self.date))
                    .child(
                        div()
                            .text_size(theme.text_size(TextSize::Sm))
                            .text_color(colors.fg)
                            .child(self.now),
                    ),
            )
            .child(
                IconButton::new("overlay-close", IconName::X)
                    .tooltip("Hide the overlay")
                    .size(ControlSize::Sm)
                    .on_click(move |_, window, cx| {
                        if let Some(handler) = &on_disable {
                            handler(window, cx);
                        }
                    }),
            )
    }
}
