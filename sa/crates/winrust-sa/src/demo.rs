//! The demo windows: one GPUI window per showcase, each a small tour of Ely.

use std::rc::Rc;

use ely_gpui_component::{
    buttons::{Button, ButtonVariant, IconButton, SegmentedControl},
    data_display::Badge,
    feedback::Alert,
    forms::{Checkbox, Switch},
    layout::{Card, CardHeader},
    primitives::{FocusScope, IconName, Severity},
    theme::{ActiveTheme, TextSize},
    typography::Heading,
};
use gpui::{
    Context, Entity, FocusHandle, IntoElement, ParentElement, Render, SharedString, Styled, Window,
    div, prelude::*,
};
use winrust_ui::{DiskFs, FileBrowser};

use crate::handlers::{self, ClickHandler, FlagHandler, ValueHandler};
use crate::platform;

/// Which showcase a demo window holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DemoKind {
    /// Buttons, icon buttons and a segmented control.
    Buttons,
    /// Switches and checkboxes.
    Forms,
    /// Alerts and badges.
    Feedback,
    /// The file browser, rooted at the exe's folder.
    Files,
}

impl DemoKind {
    /// Every demo, in the order the app lists them.
    pub const ALL: [DemoKind; 4] = [
        DemoKind::Buttons,
        DemoKind::Forms,
        DemoKind::Feedback,
        DemoKind::Files,
    ];

    /// The window title and the button label.
    pub fn title(self) -> &'static str {
        match self {
            DemoKind::Buttons => "Buttons & actions",
            DemoKind::Forms => "Forms",
            DemoKind::Feedback => "Feedback",
            DemoKind::Files => "Files",
        }
    }

    /// One line on what it shows.
    pub fn blurb(self) -> &'static str {
        match self {
            DemoKind::Buttons => "Buttons, icon buttons and a segmented control.",
            DemoKind::Forms => "Switches and checkboxes that keep their own state.",
            DemoKind::Feedback => "Alerts and badges, in every severity.",
            DemoKind::Files => "The file browser, rooted at the exe's folder.",
        }
    }

    /// Its icon in the app.
    pub fn icon(self) -> IconName {
        match self {
            DemoKind::Buttons => IconName::MousePointer2,
            DemoKind::Forms => IconName::SlidersHorizontal,
            DemoKind::Feedback => IconName::MessageSquare,
            DemoKind::Files => IconName::FolderOpen,
        }
    }
}

/// A demo window's content.
pub struct DemoView {
    focus: FocusHandle,
    kind: DemoKind,
    presses: usize,
    switch_on: bool,
    checked: bool,
    size: SharedString,
    browser: Option<Entity<FileBrowser>>,
}

impl DemoView {
    /// The view of `kind`; the Files demo opens its own browser.
    pub fn new(kind: DemoKind, focus: FocusHandle, cx: &mut Context<Self>) -> Self {
        let browser = (kind == DemoKind::Files).then(|| {
            cx.new(|_| {
                FileBrowser::new(Rc::new(DiskFs::new(platform::exe_dir()))).on_open_file(
                    |path, _, _| {
                        winrust_win32::open_path(path);
                    },
                )
            })
        });
        Self {
            focus,
            kind,
            presses: 0,
            switch_on: true,
            checked: false,
            size: "md".into(),
            browser,
        }
    }

    fn buttons(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let press: ClickHandler = Rc::new({
            let this = this.clone();
            move |_, _, cx| {
                this.update(cx, |view, cx| {
                    view.presses += 1;
                    cx.notify();
                });
            }
        });
        let segment: ValueHandler = Rc::new(move |value, _, cx| {
            this.update(cx, |view, cx| {
                view.size = value.clone();
                cx.notify();
            });
        });
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("demo-primary", "Primary")
                            .primary()
                            .on_click(handlers::on_click(&press)),
                    )
                    .child(
                        Button::new("demo-secondary", "Secondary")
                            .variant(ButtonVariant::Secondary)
                            .on_click(handlers::on_click(&press)),
                    )
                    .child(
                        Button::new("demo-outline", "Outline")
                            .variant(ButtonVariant::Outline)
                            .on_click(handlers::on_click(&press)),
                    )
                    .child(
                        Button::new("demo-ghost", "Ghost")
                            .variant(ButtonVariant::Ghost)
                            .on_click(handlers::on_click(&press)),
                    )
                    .child(
                        Button::new("demo-danger", "Danger")
                            .variant(ButtonVariant::Danger)
                            .on_click(handlers::on_click(&press)),
                    )
                    .child(Button::new("demo-link", "Link").variant(ButtonVariant::Link))
                    .child(
                        Button::new("demo-icon", "With an icon")
                            .icon(IconName::Sparkles)
                            .on_click(handlers::on_click(&press)),
                    )
                    .child(Badge::new(format!("{} presses", self.presses))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(IconButton::new("demo-icon-search", IconName::Search).tooltip("Search"))
                    .child(IconButton::new("demo-icon-bell", IconName::Bell).tooltip("Notifications"))
                    .child(IconButton::new("demo-icon-heart", IconName::Heart).tooltip("Favorite"))
                    .child(IconButton::new("demo-icon-trash", IconName::Trash2).tooltip("Delete")),
            )
            .child(
                SegmentedControl::new("demo-size", self.size.clone())
                    .segment("sm", "Small", None)
                    .segment("md", "Medium", None)
                    .segment("lg", "Large", None)
                    .on_change(handlers::on_value(&segment)),
            )
    }

    fn forms(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let switch: FlagHandler = Rc::new({
            let this = this.clone();
            move |on, _, cx| {
                this.update(cx, |view, cx| {
                    view.switch_on = on;
                    cx.notify();
                });
            }
        });
        let check: FlagHandler = Rc::new(move |on, _, cx| {
            this.update(cx, |view, cx| {
                view.checked = on;
                cx.notify();
            });
        });
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(
                        Switch::new("demo-switch", self.switch_on)
                            .label("Live updates")
                            .on_change(handlers::on_flag(&switch)),
                    )
                    .child(Badge::new(if self.switch_on { "on" } else { "off" })),
            )
            .child(
                Checkbox::new("demo-check", self.checked)
                    .label("Show hidden files")
                    .on_change(handlers::on_flag(&check)),
            )
            .child(
                div()
                    .text_size(cx.theme().text_size(TextSize::Sm))
                    .text_color(cx.theme().colors.fg_muted)
                    .child("Each control keeps its state in the demo view; nothing here touches the system."),
            )
    }

    fn feedback(&mut self, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                Alert::new("demo-info", Severity::Info, "Info")
                    .body("The taskbar overlay can be turned on in the main window."),
            )
            .child(Alert::new("demo-success", Severity::Success, "Success").body("A demo window opened."))
            .child(
                Alert::new("demo-warning", Severity::Warning, "Warning")
                    .body("Snapping changes system windows."),
            )
            .child(
                Alert::new("demo-danger", Severity::Danger, "Danger")
                    .body("Closing a window loses unsaved work."),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(Badge::new("Default"))
                    .child(Badge::new("Beta"))
                    .child(Badge::new("New")),
            )
    }

    fn files(&mut self) -> impl IntoElement {
        match &self.browser {
            Some(browser) => div().flex_1().min_h_0().child(browser.clone()),
            None => div().child("No browser"),
        }
    }
}

impl Render for DemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.kind {
            DemoKind::Buttons => self.buttons(cx).into_any_element(),
            DemoKind::Forms => self.forms(cx).into_any_element(),
            DemoKind::Feedback => self.feedback(cx).into_any_element(),
            DemoKind::Files => self.files().into_any_element(),
        };
        let theme = cx.theme();
        let colors = &theme.colors;
        FocusScope::new(&self.focus)
            .root()
            .size_full()
            .flex()
            .flex_col()
            .gap_4()
            .p_6()
            .min_h_0()
            .bg(colors.bg)
            .text_color(colors.fg)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(Heading::h2(self.kind.title()))
                    .child(
                        div()
                            .text_size(theme.text_size(TextSize::Sm))
                            .text_color(colors.fg_muted)
                            .child(self.kind.blurb()),
                    ),
            )
            .child(
                Card::new()
                    .header(CardHeader::new("Ely components"))
                    .child(body),
            )
    }
}
