//! What the interface is made of: smooth shapes, icons, text, and the controls
//! put together from them.

use eframe::egui::epaint::{CornerRadius, RectShape, Shadow};
use eframe::egui::{
    Align2, AsIdSalt, Color32, FontFamily, FontId, Id, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind,
    TextureId, Ui, Vec2, pos2, vec2,
};

use super::glass::{Room, Sort};
use super::icons::Icon;
use crate::theme::{Theme, fade, hex, mix};

/// Draws shapes and text.
#[derive(Clone)]
pub struct Pen {
    pub painter: Painter,
    /// The thinnest sharp line: a whole number of screen pixels.
    pub px: f32,
}

/// Size of an art pixel for panels and icons at this screen scale.
pub fn art_pixel(pixels_per_point: f32, wanted: f32) -> f32 {
    (wanted * pixels_per_point).round().max(1.0) / pixels_per_point
}

/// Corners of this size, or as round as the shape allows.
fn round(rect: Rect, radius: f32) -> CornerRadius {
    CornerRadius::from(radius.min(rect.width().min(rect.height()) / 2.0).max(0.0))
}

/// What stands on a shell's tile.
#[derive(Clone, Copy)]
pub enum Sign {
    Letters(&'static str),
    Icon(Icon),
}

impl Pen {
    pub fn new(ui: &Ui) -> Self {
        Self { painter: ui.painter().clone(), px: art_pixel(ui.ctx().pixels_per_point(), 1.0) }
    }

    /// Moves a position onto the screen's pixel grid.
    pub fn snap(&self, rect: Rect) -> Rect {
        let scale = self.painter.pixels_per_point();
        let on = |v: f32| (v * scale).round() / scale;
        Rect::from_min_max(pos2(on(rect.left()), on(rect.top())), pos2(on(rect.right()), on(rect.bottom())))
    }

    pub fn fill(&self, rect: Rect, radius: f32, color: Color32) {
        self.painter.add(self.filled(rect, radius, color));
    }

    pub fn filled(&self, rect: Rect, radius: f32, color: Color32) -> Shape {
        Shape::rect_filled(self.snap(rect), round(rect, radius), color)
    }

    /// The same shape filled with part of a picture that covers `whole`.
    pub fn picture(&self, rect: Rect, radius: f32, texture: TextureId, whole: Rect) {
        let at = |p: Pos2| ((p - whole.min) / whole.size()).to_pos2();
        let shape = RectShape::filled(rect, round(rect, radius), Color32::WHITE);
        self.painter.add(shape.with_texture(texture, Rect::from_min_max(at(rect.min), at(rect.max))));
    }

    /// A thin line just inside the shape's edge.
    pub fn outline(&self, rect: Rect, radius: f32, color: Color32) {
        self.painter.add(self.outlined(rect, radius, color));
    }

    pub fn outlined(&self, rect: Rect, radius: f32, color: Color32) -> Shape {
        Shape::Rect(RectShape::stroke(self.snap(rect), round(rect, radius), Stroke::new(self.px, color), StrokeKind::Inside))
    }

    /// A soft shadow around a shape. `strength` is its darkness, from 0 to 1.
    pub fn shadow(&self, rect: Rect, radius: f32, strength: f32) -> Shape {
        let shadow = Shadow { offset: [0, 6], blur: 22, spread: 0, color: fade(Color32::BLACK, strength) };
        Shape::Rect(shadow.as_shape(rect, round(rect, radius)))
    }

    pub fn icon(&self, center: Pos2, art: Icon, size: f32, color: Color32) {
        self.painter.text(center, Align2::CENTER_CENTER, art, FontId::new(size, FontFamily::Name("icons".into())), color);
    }

    /// A shell's sign on a tile in its colour. `strength` fades it, from 0 to 1.
    pub fn tile(&self, center: Pos2, (sign, color): (Sign, u32), strength: f32) {
        let color = hex(color);
        let rect = Rect::from_center_size(center, vec2(22.0, 20.0));
        self.fill(rect, 6.0, fade(color, 0.9 * strength));
        // Light from above.
        self.fill(Rect::from_min_max(rect.min, pos2(rect.right(), center.y)), 6.0, fade(Color32::WHITE, 0.08 * strength));
        let ink = fade(Color32::WHITE, strength);
        match sign {
            Sign::Letters(letters) => {
                self.painter.text(
                    center,
                    Align2::CENTER_CENTER,
                    letters,
                    FontId::new(10.5, FontFamily::Name("signs".into())),
                    ink,
                );
            }
            Sign::Icon(icon) => self.icon(center, icon, 14.0, ink),
        }
    }

    pub fn text(&self, at: Pos2, align: Align2, text: impl ToString, font: FontId, color: Color32) -> Rect {
        self.painter.text(at, align, text, font, color)
    }

    /// Text cut off with "…" where it would be wider than `width`.
    pub fn text_within(&self, at: Pos2, width: f32, text: &str, font: FontId, color: Color32) -> Rect {
        let mut job = eframe::egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
        job.wrap = eframe::egui::text::TextWrapping::truncate_at_width(width.max(1.0));
        let galley = self.painter.layout_job(job);
        let size = galley.size();
        let min = pos2(at.x, at.y - size.y / 2.0);
        self.painter.galley(min, galley, color);
        Rect::from_min_size(min, size)
    }
}

/// The name in large, smooth letters, from the accent colour to the text's.
/// `wave` runs from 0 to 1 again and again while something loads: a light that
/// goes over the letters. Returns how wide it is.
pub fn wordmark(painter: &Painter, corner: Pos2, tall: f32, theme: &Theme, wave: Option<f32>, on: f32) -> f32 {
    let mut x = corner.x;
    let count = crate::APP_NAME.len() as f32;
    for (i, letter) in crate::APP_NAME.chars().enumerate() {
        let part = i as f32 / (count - 1.0);
        let color = mix(theme.accent, theme.text, part * 0.85);
        let glow = wave.map_or(1.0, |wave| {
            let away = (part - (wave * 1.6 - 0.3)).abs();
            0.32 + 0.68 * (1.0 - away / 0.35).clamp(0.0, 1.0)
        });
        let galley = painter.layout_no_wrap(letter.into(), heading(tall * 0.92), Color32::WHITE);
        let wide = galley.size().x;
        let y = corner.y + (tall - galley.size().y) / 2.0;
        painter.galley_with_override_text_color(pos2(x, y), galley, fade(color, glow * on));
        x += wide;
    }
    x - corner.x
}

/// Text sizes in the pixel font, moved to the nearest one at which it is sharp:
/// a multiple of 11 screen pixels.
pub fn crisp(pixels_per_point: f32, size: f32) -> f32 {
    let screen = size * pixels_per_point;
    let sharp = (screen / 11.0).round().max(1.0) * 11.0;
    // Much smaller would be hard to read, and much bigger would waste space.
    if (0.9..1.2).contains(&(sharp / screen)) { sharp / pixels_per_point } else { size }
}

/// The font of the interface.
pub fn label(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn heading(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("heading".into()))
}

/// Clicks, without keyboard focus: Tab and Enter belong to the shell.
pub const CLICK: Sense = Sense::CLICK;

pub struct Kit<'a> {
    pub ui: &'a Ui,
    pub pen: Pen,
    pub theme: &'a Theme,
    pub room: Room,
}

/// Words that show up next to something under the mouse.
#[derive(Clone)]
pub struct Tip {
    pub beside: Rect,
    pub words: String,
    id: Id,
    since: f64,
    seen: f64,
}

/// Shows `words` when the mouse has been on something for a moment.
pub fn tip(response: &Response, words: &str) {
    if !response.hovered() || words.is_empty() {
        return;
    }
    let ctx = &response.ctx;
    let (now, moving) = ctx.input(|input| (input.time, input.pointer.any_down()));
    let old = ctx.data(|data| data.get_temp::<Tip>(Id::NULL));
    let since = match old {
        // Going from one button to the next, there is no new wait.
        Some(old) if now - old.seen < 0.25 && !moving => {
            if old.id == response.id || now - old.since > WAIT {
                old.since
            } else {
                now
            }
        }
        _ => now,
    };
    ctx.data_mut(|data| {
        data.insert_temp(Id::NULL, Tip { beside: response.rect, words: words.to_owned(), id: response.id, since, seen: now });
    });
    ctx.request_repaint_after(std::time::Duration::from_secs_f64((since + WAIT - now).max(0.02)));
}

const WAIT: f64 = 0.4;

impl Tip {
    /// The one to show now, if any.
    pub fn now(ui: &Ui) -> Option<Self> {
        let now = ui.input(|input| input.time);
        ui.ctx().data(|data| data.get_temp::<Self>(Id::NULL)).filter(|tip| tip.seen == now && now - tip.since >= WAIT)
    }
}

impl<'a> Kit<'a> {
    pub fn new(ui: &'a Ui, theme: &'a Theme) -> Self {
        let room = ui.ctx().data(|data| data.get_temp::<Room>(Id::NULL)).unwrap_or_default();
        Self { ui, pen: Pen::new(ui), theme, room }
    }

    pub fn font(&self, size: f32) -> FontId {
        label(size)
    }

    pub fn hit(&self, rect: Rect, id: impl AsIdSalt) -> Response {
        self.ui.interact(rect, self.ui.scope_id().with(id), CLICK)
    }

    /// 0 when off, 1 when on, and in between for a moment after it changes.
    pub fn ease(&self, id: impl AsIdSalt, on: bool) -> f32 {
        self.ui.ctx().animate_bool_with_time(self.ui.scope_id().with(id), on, 0.12)
    }

    pub fn icon(&self, center: Pos2, art: Icon, color: Color32) {
        self.pen.icon(center, art, 18.0, color);
    }

    /// Something to press, without a shape of its own: for places where one drop
    /// of glass moves between several of them.
    pub fn bare_button(&self, rect: Rect, id: &str, art: Icon, words: &str) -> Response {
        let response = self.hit(rect, id);
        let on = self.ease((id, "hover"), response.hovered());
        let down = if response.is_pointer_button_down_on() { self.pen.px } else { 0.0 };
        self.icon(rect.center() + vec2(0.0, down), art, mix(self.theme.muted, self.theme.text, 0.25 + 0.75 * on));
        tip(&response, words);
        response
    }

    pub fn icon_button(&self, rect: Rect, id: &str, art: Icon, words: &str) -> Response {
        let hovered = self.ui.rect_contains_pointer(rect);
        self.pen.painter.add(self.slab((id, "lens"), rect, 8.0, Sort::Lens, self.ease((id, "near"), hovered)));
        self.bare_button(rect, id, art, words)
    }

    /// A button with words. `strong` is for the one that matters most.
    pub fn button(&self, rect: Rect, id: impl AsIdSalt + Copy, text: &str, strong: bool) -> Response {
        let response = self.hit(rect, id);
        let on = self.ease((id, "hover"), response.hovered());
        let t = self.theme;
        let (color, cover, ink) =
            if strong { (t.accent, 0.82 + 0.1 * on, t.on_accent) } else { (t.text, 0.07 + 0.09 * on, t.text) };
        self.glass((id, "gel"), rect, 8.0, Sort::Gel(color, cover));
        let down = if response.is_pointer_button_down_on() { self.pen.px } else { 0.0 };
        self.pen.text(rect.center() + vec2(0.0, down), Align2::CENTER_CENTER, text, self.font(12.0), ink);
        response
    }

    pub fn toggle(&self, rect: Rect, id: impl AsIdSalt + Copy, on: bool) -> bool {
        let response = self.hit(rect, id);
        let at = self.ease((id, "on"), on);
        self.glass((id, "well"), rect, 99.0, Sort::Well);
        self.pen.painter.add(self.slab((id, "liquid"), rect, 99.0, Sort::Gel(self.theme.accent, 0.8), at));
        let x = rect.left() + rect.height() / 2.0 + at * (rect.width() - rect.height());
        self.bead(pos2(x, rect.center().y), rect.height() / 2.0 - 3.0);
        response.clicked()
    }

    /// The round part that you move.
    fn bead(&self, center: Pos2, radius: f32) {
        let rect = Rect::from_center_size(center, Vec2::splat(2.0 * radius));
        self.pen.painter.add(self.pen.shadow(rect, radius, 0.35));
        self.pen.painter.circle_filled(center, radius, mix(Color32::WHITE, self.theme.accent, 0.04));
    }

    /// A glass tube, filled up to a part of it from 0 to 1.
    pub fn tube(&self, rect: Rect, id: impl AsIdSalt + Copy, full: f32, color: Color32) {
        self.glass((id, "well"), rect, 99.0, Sort::Well);
        let wide = rect.width() * full.clamp(0.0, 1.0);
        if wide > 1.0 {
            self.pen.fill(rect.with_max_x(rect.left() + wide.max(rect.height())), 99.0, fade(color, 0.9));
        }
    }

    /// A line with a bead to drag along. Returns the new value while it changes.
    pub fn slider(&self, rect: Rect, id: impl AsIdSalt + Copy, value: f32, range: std::ops::RangeInclusive<f32>) -> Option<f32> {
        let response = self.ui.interact(rect, self.ui.scope_id().with(id), Sense::CLICK | Sense::DRAG);
        let (low, high) = (*range.start(), *range.end());
        const BEAD: f32 = 7.0;
        let way = rect.shrink2(vec2(BEAD, 0.0));
        let part = ((value - low) / (high - low)).clamp(0.0, 1.0);
        let line = Rect::from_center_size(rect.center(), vec2(rect.width(), 5.0));
        let x = way.left() + part * way.width();
        self.tube(line, id, (x - line.left()) / line.width(), self.theme.accent);
        self.bead(pos2(x, rect.center().y), BEAD + self.ease((id, "near"), response.hovered() || response.dragged()));
        let pointer = response.interact_pointer_pos().filter(|_| response.dragged() || response.clicked())?;
        Some(low + ((pointer.x - way.left()) / way.width()).clamp(0.0, 1.0) * (high - low))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixel_text_lands_on_whole_pixels() {
        assert_eq!(crisp(1.5, 14.0) * 1.5, 22.0);
        assert_eq!(crisp(1.0, 12.0), 11.0);
        // Too far from a sharp size, so left alone.
        assert_eq!(crisp(1.0, 16.0), 16.0);
    }
}
