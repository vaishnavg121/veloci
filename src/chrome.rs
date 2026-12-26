//! The parts of the window that Windows normally draws: the title bar, the
//! three buttons, dragging and resizing. The window is "frameless", so we draw
//! and handle all of it.

use alacritty_terminal::grid::{Dimensions, Scroll};
use eframe::egui::{
    Align2, Color32, CursorIcon, FontId, IconData, Painter, Pos2, Rect, ResizeDirection, Sense,
    Stroke, StrokeKind, Ui, ViewportCommand, pos2, vec2,
};

use crate::session::Session;
use crate::theme;

pub const TITLE_BAR: f32 = 38.0;
/// Space between the window edge and the text. The moon lines up with it too.
pub const PADDING: f32 = 14.0;
/// How close to the edge counts as grabbing it to resize.
const GRIP: f32 = 5.0;
const BUTTON_WIDTH: f32 = 46.0;
const MOON_RADIUS: f32 = 7.0;

pub fn title_bar(ui: &Ui, window: Rect, session: Option<&Session>, title: &str, focused: bool) {
    let bar = window.with_max_y(window.top() + TITLE_BAR);
    let drag = ui.interact(
        bar,
        ui.scope_id().with("title bar"),
        Sense::CLICK | Sense::DRAG,
    );
    let maximized = ui.input(|input| input.viewport().maximized.unwrap_or(false));
    if drag.double_clicked() {
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    } else if drag.drag_started() {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }

    let (back, history) = session.map_or((0, 0), |session| {
        let term = session.term.lock();
        (term.grid().display_offset(), term.history_size())
    });

    // The moon is full while you're at the newest output, and wanes as you
    // scroll back. Clicking it returns to the present.
    let center = pos2(bar.left() + PADDING + MOON_RADIUS, bar.center().y);
    let hit = Rect::from_center_size(center, vec2(28.0, 28.0));
    let moon_click = ui.interact(hit, ui.scope_id().with("moon"), Sense::CLICK);
    // The square root makes the first few screens of scrolling easy to see.
    let lit = if history == 0 {
        1.0
    } else {
        1.0 - (back as f32 / history as f32).sqrt()
    };
    let lit = ui
        .ctx()
        .animate_value_with_time(ui.scope_id().with("phase"), lit, 0.12);
    let color = if focused || back > 0 {
        theme::MOON
    } else {
        theme::MUTED
    };
    moon(ui.painter(), center, MOON_RADIUS, lit, color);
    if back > 0 {
        let hover = moon_click.on_hover_cursor(CursorIcon::PointingHand);
        if hover.on_hover_text("Jump to the latest output").clicked()
            && let Some(session) = session
        {
            session.term.lock().scroll_display(Scroll::Bottom);
        }
    }

    let buttons_left = bar.right() - 3.0 * BUTTON_WIDTH;
    let label = match back {
        0 => title.to_owned(),
        1 => "1 line back".to_owned(),
        n => format!("{} lines back", thousands(n)),
    };
    ui.painter()
        .with_clip_rect(bar.with_max_x(buttons_left - 12.0))
        .text(
            pos2(center.x + MOON_RADIUS + 10.0, bar.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(13.0),
            theme::MUTED,
        );

    for (i, button) in [Button::Minimize, Button::Maximize, Button::Close]
        .into_iter()
        .enumerate()
    {
        let left = buttons_left + i as f32 * BUTTON_WIDTH;
        let rect = Rect::from_min_max(
            pos2(left, bar.top()),
            pos2(left + BUTTON_WIDTH, bar.bottom()),
        );
        window_button(ui, rect, button, maximized);
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Button {
    Minimize,
    Maximize,
    Close,
}

fn window_button(ui: &Ui, rect: Rect, button: Button, maximized: bool) {
    let response = ui.interact(
        rect,
        ui.scope_id().with(format!("{button:?}")),
        Sense::CLICK,
    );
    let mut color = theme::MUTED;
    if response.hovered() {
        let fill = if button == Button::Close {
            theme::CLOSE
        } else {
            theme::RAISED
        };
        ui.painter().rect_filled(rect, 0, fill);
        color = Color32::WHITE;
    }

    let stroke = Stroke::new(1.0, color);
    let icon = Rect::from_center_size(rect.center(), vec2(10.0, 10.0));
    let painter = ui.painter();
    match button {
        Button::Minimize => {
            painter.hline(icon.x_range(), icon.center().y, stroke);
        }
        Button::Maximize if maximized => {
            let front = Rect::from_min_max(icon.min + vec2(0.0, 2.5), icon.max - vec2(2.5, 0.0));
            painter.rect_stroke(front, 1, stroke, StrokeKind::Middle);
            painter.line(
                vec![
                    pos2(front.left() + 2.5, icon.top()),
                    icon.right_top(),
                    pos2(icon.right(), front.bottom() - 2.5),
                ],
                stroke,
            );
        }
        Button::Maximize => {
            painter.rect_stroke(icon, 1, stroke, StrokeKind::Middle);
        }
        Button::Close => {
            painter.line_segment([icon.left_top(), icon.right_bottom()], stroke);
            painter.line_segment([icon.right_top(), icon.left_bottom()], stroke);
        }
    }

    if response.clicked() {
        ui.ctx().send_viewport_cmd(match button {
            Button::Minimize => ViewportCommand::Minimized(true),
            Button::Maximize => ViewportCommand::Maximized(!maximized),
            Button::Close => ViewportCommand::Close,
        });
    }
}

/// A moon with `lit` from 0 (thin crescent) to 1 (full): a bright disc with a
/// disc of background colour sliding over it.
fn moon(painter: &Painter, center: Pos2, radius: f32, lit: f32, color: Color32) {
    painter.circle_filled(center, radius, color);
    if lit < 0.999 {
        let slide = radius * (0.45 + 1.65 * lit);
        painter
            .with_clip_rect(Rect::from_center_size(center, vec2(radius, radius) * 2.4))
            .circle_filled(center - vec2(slide, slide * 0.35), radius, theme::NIGHT);
        painter.circle_stroke(center, radius, Stroke::new(1.0, color.gamma_multiply(0.35)));
    }
}

/// Lets you resize by dragging the window's edges.
pub fn resize_edges(ui: &Ui, window: Rect) {
    let (pointer, pressed, maximized) = ui.input(|input| {
        (
            input.pointer.latest_pos(),
            input.pointer.primary_pressed(),
            input.viewport().maximized.unwrap_or(false),
        )
    });
    let Some(pointer) = pointer.filter(|p| !maximized && window.contains(*p)) else {
        return;
    };
    let left = pointer.x < window.left() + GRIP;
    let right = pointer.x > window.right() - GRIP;
    let top = pointer.y < window.top() + GRIP;
    let bottom = pointer.y > window.bottom() - GRIP;
    let (direction, icon) = match (left, right, top, bottom) {
        (true, _, true, _) => (ResizeDirection::NorthWest, CursorIcon::ResizeNorthWest),
        (_, true, true, _) => (ResizeDirection::NorthEast, CursorIcon::ResizeNorthEast),
        (true, _, _, true) => (ResizeDirection::SouthWest, CursorIcon::ResizeSouthWest),
        (_, true, _, true) => (ResizeDirection::SouthEast, CursorIcon::ResizeSouthEast),
        (true, ..) => (ResizeDirection::West, CursorIcon::ResizeWest),
        (_, true, ..) => (ResizeDirection::East, CursorIcon::ResizeEast),
        (_, _, true, _) => (ResizeDirection::North, CursorIcon::ResizeNorth),
        (.., true) => (ResizeDirection::South, CursorIcon::ResizeSouth),
        _ => return,
    };
    // Covers whatever is under the pointer, so that grabbing an edge doesn't
    // also select text or press a button.
    let cover = Rect::from_center_size(pointer, vec2(GRIP, GRIP) * 2.0);
    ui.interact(
        cover,
        ui.scope_id().with("edge"),
        Sense::CLICK | Sense::DRAG,
    );
    ui.set_cursor_icon(icon);
    if pressed {
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::BeginResize(direction));
    }
}

/// The taskbar icon, drawn in code so there's no image file to keep in step
/// with the theme.
pub fn icon() -> IconData {
    const SIZE: u32 = 64;
    let coverage = |x: f32, y: f32, cx: f32, cy: f32, r: f32| {
        (r - ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() + 0.5).clamp(0.0, 1.0)
    };
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
            let sky = coverage(x, y, 32.0, 32.0, 31.0);
            let moon = coverage(x, y, 32.0, 32.0, 19.0) * (1.0 - coverage(x, y, 22.0, 28.0, 18.0));
            let color = theme::RAISED.lerp_to_gamma(theme::MOON, moon);
            rgba.extend([color.r(), color.g(), color.b(), (sky * 255.0) as u8]);
        }
    }
    IconData {
        rgba,
        width: SIZE,
        height: SIZE,
    }
}

fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// Asks Windows 11 to round the corners and tint the window's thin edge.
/// Windows 10 ignores both.
#[cfg(windows)]
pub fn style_window(window: &eframe::CreationContext<'_>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
    };

    let Ok(handle) = window.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return;
    };
    let hwnd = handle.hwnd.get() as *mut core::ffi::c_void;
    let corners = DWMWCP_ROUND;
    let edge = theme::RAISED;
    // Windows stores colours as blue, green, red.
    let edge = u32::from_be_bytes([0, edge.b(), edge.g(), edge.r()]);
    // `unsafe` because we pass raw pointers to Windows, which Rust can't check.
    // Both point at local values that outlive the call, with the right size.
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&raw const corners).cast(),
            4,
        );
        DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR as u32, (&raw const edge).cast(), 4);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_digits() {
        assert_eq!(thousands(7), "7");
        assert_eq!(thousands(1234), "1,234");
        assert_eq!(thousands(1234567), "1,234,567");
    }
}
