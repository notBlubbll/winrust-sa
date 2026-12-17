//! Stored GPUI callbacks, with the higher-ranked signatures the components need.
//!
//! A closure kept in a variable and handed to several elements loses its higher-ranked
//! signature to inference (the "implementation of `Fn` is not general enough" error).
//! These aliases pin it, and the wrappers hand the components a plain `Fn`.

use std::rc::Rc;

use gpui::{App, ClickEvent, SharedString, Window};

/// A click handler shared by several buttons.
pub type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
/// An on-off handler shared by switches and checkboxes.
pub type FlagHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;
/// A value handler for segmented controls.
pub type ValueHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// A `Button::on_click` argument from a stored handler.
pub fn on_click(handler: &ClickHandler) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let handler = handler.clone();
    move |event, window, cx| handler(event, window, cx)
}

/// A `Switch::on_change` or `Checkbox::on_change` argument from a stored handler.
pub fn on_flag(handler: &FlagHandler) -> impl Fn(bool, &mut Window, &mut App) + 'static {
    let handler = handler.clone();
    move |on, window, cx| handler(on, window, cx)
}

/// A `SegmentedControl::on_change` argument from a stored handler.
pub fn on_value(handler: &ValueHandler) -> impl Fn(&SharedString, &mut Window, &mut App) + 'static {
    let handler = handler.clone();
    move |value, window, cx| handler(value, window, cx)
}
