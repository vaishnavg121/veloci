//! The interface around the terminal, drawn in pixels.
//!
//! - `pixel` draws panels, icons and controls.
//! - `backdrop` is the landscape or picture behind the glass.
//! - `icons` has the pictures for `pixel`, made by `assets/tools/icons.py`.
//! - `glass` bends and blurs what is behind a panel.
//! - `window` is the bar, the frame, the window buttons and Milo's stage.
//! - `launcher`, `dashboard`, `settings` and `dialogs` open on top.

pub mod backdrop;
pub mod dashboard;
pub mod dialogs;
pub mod glass;
pub mod icons;
pub mod launcher;
pub mod pixel;
pub mod settings;
pub mod window;

use eframe::egui::{FontId, Frame, Id, Margin, Rect, Response, TextEdit, Ui};

use crate::theme::Theme;

/// A line of text to type in, without a box of its own.
pub fn field(ui: &mut Ui, rect: Rect, id: &str, text: &mut String, hint: &str, font: FontId, theme: &Theme) -> Response {
    let edit = TextEdit::singleline(text)
        .id(Id::unique(id))
        .font(font.clone())
        .text_color(theme.text)
        .hint_text(eframe::egui::RichText::new(hint).font(font).color(theme.muted))
        .frame(Frame::NONE)
        .margin(Margin::ZERO)
        .align(eframe::egui::Align2::LEFT_CENTER)
        .desired_width(rect.width());
    ui.put(rect, edit)
}
