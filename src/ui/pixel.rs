//! The pixel look: panels with stepped corners, sharp little icons and the
//! controls made of them. Everything snaps to one grid of square "art pixels".

use eframe::egui::{
    Align2, AsIdSalt, Color32, FontFamily, FontId, Id, Mesh, Painter, Pos2, Rect, Response, Sense, Shape, TextureId, Ui, pos2,
    vec2,
};

use super::glass::{Room, Sort};
use super::icons;
use crate::theme::{Theme, fade, hex, mix};

/// Draws with art pixels of a fixed size.
#[derive(Clone)]
pub struct Pen {
    pub painter: Painter,
    /// Size of one art pixel, a whole number of screen pixels.
    pub px: f32,
    /// The smaller pixels of icons, so that they can show more.
    pub fine: f32,
}

/// Size of an art pixel for panels and icons at this screen scale.
pub fn art_pixel(pixels_per_point: f32, wanted: f32) -> f32 {
    (wanted * pixels_per_point).round().max(1.0) / pixels_per_point
}

/// Icons are drawn for one screen pixel each at 100%. In between they would get
/// uneven, so this keeps to whole numbers.
fn fine_pixel(pixels_per_point: f32) -> f32 {
    (pixels_per_point + 0.75).floor().max(1.0) / pixels_per_point
}

/// How far a round corner of `radius` steps comes in, row by row from the edge.
fn inset(radius: usize, row: usize) -> f32 {
    let r = radius as f32;
    let y = r - row as f32 - 0.5;
    (r - (r * r - y * y).max(0.0).sqrt()).round()
}

impl Pen {
    pub fn new(ui: &Ui) -> Self {
        let scale = ui.ctx().pixels_per_point();
        Self { painter: ui.painter().clone(), px: art_pixel(scale, 2.0), fine: fine_pixel(scale) }
    }

    /// Moves a position onto the screen's pixel grid.
    pub fn snap(&self, rect: Rect) -> Rect {
        let scale = self.painter.pixels_per_point();
        let on = |v: f32| (v * scale).round() / scale;
        Rect::from_min_max(pos2(on(rect.left()), on(rect.top())), pos2(on(rect.right()), on(rect.bottom())))
    }

    /// A rectangle with stepped corners, cut into strips that don't overlap, so
    /// that see-through colours stay even.
    fn strips(&self, rect: Rect, radius: usize) -> Vec<Rect> {
        let most = (rect.width().min(rect.height()) / 2.0 / self.px).max(0.0) as usize;
        let radius = radius.min(most);
        let band = radius as f32 * self.px;
        let mut strips = vec![Rect::from_min_max(pos2(rect.left(), rect.top() + band), pos2(rect.right(), rect.bottom() - band))];
        for row in 0..radius {
            let x = inset(radius, row) * self.px;
            let y = row as f32 * self.px;
            let line = |top: f32| Rect::from_min_max(pos2(rect.left() + x, top), pos2(rect.right() - x, top + self.px));
            strips.push(line(rect.top() + y));
            strips.push(line(rect.bottom() - y - self.px));
        }
        strips
    }

    pub fn fill(&self, rect: Rect, radius: usize, color: Color32) {
        if color.a() > 0 {
            self.painter.add(self.filled(rect, radius, color));
        }
    }

    pub fn filled(&self, rect: Rect, radius: usize, color: Color32) -> Shape {
        Shape::Vec(self.strips(self.snap(rect), radius).into_iter().map(|strip| Shape::rect_filled(strip, 0, color)).collect())
    }

    /// The same shape filled with part of a picture that covers `whole`.
    pub fn picture(&self, rect: Rect, radius: usize, texture: TextureId, whole: Rect) {
        let mut mesh = Mesh::with_texture(texture);
        let at = |p: Pos2| ((p - whole.min) / whole.size()).to_pos2();
        for strip in self.strips(self.snap(rect), radius) {
            mesh.add_rect_with_uv(strip, Rect::from_min_max(at(strip.min), at(strip.max)), Color32::WHITE);
        }
        self.painter.add(Shape::mesh(mesh));
    }

    /// A line one art pixel wide, just inside the shape's edge.
    pub fn outline(&self, rect: Rect, radius: usize, color: Color32) {
        self.painter.add(self.outlined(rect, radius, color));
    }

    pub fn outlined(&self, rect: Rect, radius: usize, color: Color32) -> Shape {
        let rect = self.snap(rect);
        let px = self.px;
        let most = (rect.width().min(rect.height()) / 2.0 / px).max(0.0) as usize;
        let radius = radius.min(most);
        let band = radius as f32 * px;
        let mut shapes = Vec::new();
        let mut block = |x0: f32, y0: f32, x1: f32, y1: f32| {
            shapes.push(Shape::rect_filled(Rect::from_min_max(pos2(x0, y0), pos2(x1, y1)), 0, color));
        };
        block(rect.left(), rect.top() + band, rect.left() + px, rect.bottom() - band);
        block(rect.right() - px, rect.top() + band, rect.right(), rect.bottom() - band);
        for row in 0..radius {
            let near = inset(radius, row) * px;
            // Each step reaches as far as the step above it.
            let far = if row == 0 { rect.width() / 2.0 } else { (inset(radius, row - 1) * px).max(near + px) };
            let y = row as f32 * px;
            for top in [rect.top() + y, rect.bottom() - y - px] {
                block(rect.left() + near, top, rect.left() + far, top + px);
                block(rect.right() - far, top, rect.right() - near, top + px);
            }
        }
        if radius == 0 {
            block(rect.left() + px, rect.top(), rect.right() - px, rect.top() + px);
            block(rect.left() + px, rect.bottom() - px, rect.right() - px, rect.bottom());
        }
        Shape::Vec(shapes)
    }

    /// A soft shadow around a shape, in steps of one art pixel.
    pub fn shadow(&self, rect: Rect, radius: usize, strength: f32) -> Shape {
        const REACH: usize = 7;
        let mut shapes = Vec::new();
        for i in 1..=REACH {
            let fall = 1.0 - i as f32 / (REACH + 1) as f32;
            let around = self.snap(rect).expand(i as f32 * self.px).translate(vec2(0.0, 2.0 * self.px));
            let color = fade(Color32::BLACK, strength * fall * fall);
            shapes.extend(self.strips(around, radius + i).into_iter().map(|strip| Shape::rect_filled(strip, 0, color)));
        }
        Shape::Vec(shapes)
    }

    /// An icon: `x` in the main colour, `o` fainter and `a` in the accent colour.
    pub fn icon(&self, center: Pos2, art: icons::Art, color: Color32, accent: Color32) {
        self.art(center, self.fine, art, |c| match c {
            b'a' => accent,
            b'o' => fade(color, 0.45),
            _ => color,
        });
    }

    /// A shell's tile, lit from above. `strength` fades it, from 0 to 1.
    pub fn tile(&self, center: Pos2, (art, color): (icons::Art, u32), strength: f32) {
        let color = hex(color);
        self.art(center, self.fine, art, |c| {
            let ink = match c {
                b'b' => color,
                b'h' => mix(color, Color32::WHITE, 0.45),
                b'd' => mix(color, Color32::BLACK, 0.28),
                _ => Color32::WHITE,
            };
            fade(ink, strength)
        });
    }

    /// Pixel art in several colours, centred. Any letter but `.` is a pixel.
    pub fn art(&self, center: Pos2, px: f32, art: &[&str], ink: impl Fn(u8) -> Color32) {
        let width = art.first().map_or(0, |row| row.len()) as f32 * px;
        let size = vec2(width, art.len() as f32 * px);
        // As one mesh, because lines as thin as a pixel may get lost as rectangles.
        let mut mesh = Mesh::default();
        let corner = self.snap(Rect::from_min_size(center - size / 2.0, size)).min;
        for (y, row) in art.iter().enumerate() {
            let row = row.as_bytes();
            let mut x = 0;
            // Neighbours of one colour are drawn as one block.
            while x < row.len() {
                let start = x;
                while x < row.len() && row[x] == row[start] {
                    x += 1;
                }
                if row[start] != b'.' {
                    let min = corner + vec2(start as f32, y as f32) * px;
                    let size = vec2((x - start) as f32, 1.0) * px;
                    mesh.add_colored_rect(Rect::from_min_size(min, size), ink(row[start]));
                }
            }
        }
        self.painter.add(Shape::mesh(mesh));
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

/// The pixel font for labels. It is sharpest at multiples of 11 screen pixels,
/// so sizes near one are moved there.
pub fn label(pixels_per_point: f32, size: f32) -> FontId {
    FontId::new(crisp(pixels_per_point, size), FontFamily::Name("pixel".into()))
}

pub fn crisp(pixels_per_point: f32, size: f32) -> f32 {
    let screen = size * pixels_per_point;
    let sharp = (screen / 11.0).round().max(1.0) * 11.0;
    // Much smaller would be hard to read, and much bigger would waste space.
    if (0.9..1.2).contains(&(sharp / screen)) { sharp / pixels_per_point } else { size }
}

/// The rounder pixel font for headings.
pub fn heading(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("heading".into()))
}

/// Clicks, without keyboard focus: Tab and Enter belong to the shell.
pub const CLICK: Sense = Sense::CLICK;

pub struct Kit<'a> {
    pub ui: &'a Ui,
    pub pen: Pen,
    pub theme: &'a Theme,
    pub scale: f32,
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
        Self { ui, pen: Pen::new(ui), theme, scale: ui.ctx().pixels_per_point(), room }
    }

    pub fn font(&self, size: f32) -> FontId {
        label(self.scale, size)
    }

    pub fn hit(&self, rect: Rect, id: impl AsIdSalt) -> Response {
        self.ui.interact(rect, self.ui.scope_id().with(id), CLICK)
    }

    /// 0 when off, 1 when on, and in between for a moment after it changes.
    pub fn ease(&self, id: impl AsIdSalt, on: bool) -> f32 {
        self.ui.ctx().animate_bool_with_time(self.ui.scope_id().with(id), on, 0.12)
    }

    pub fn icon(&self, center: Pos2, art: icons::Art, color: Color32) {
        self.pen.icon(center, art, color, self.theme.accent);
    }

    /// Something to press, without a shape of its own: for places where one drop
    /// of glass moves between several of them.
    pub fn bare_button(&self, rect: Rect, id: &str, art: icons::Art, words: &str) -> Response {
        let response = self.hit(rect, id);
        let on = self.ease((id, "hover"), response.hovered());
        let down = if response.is_pointer_button_down_on() { self.pen.px } else { 0.0 };
        self.icon(rect.center() + vec2(0.0, down), art, mix(self.theme.muted, self.theme.text, 0.35 + 0.65 * on));
        tip(&response, words);
        response
    }

    pub fn icon_button(&self, rect: Rect, id: &str, art: icons::Art, words: &str) -> Response {
        let hovered = self.ui.rect_contains_pointer(rect);
        self.pen.painter.add(self.slab((id, "lens"), rect, 4, Sort::Lens, self.ease((id, "near"), hovered)));
        self.bare_button(rect, id, art, words)
    }

    /// A button with words. `strong` is for the one that matters most.
    pub fn button(&self, rect: Rect, id: impl AsIdSalt + Copy, text: &str, strong: bool) -> Response {
        let response = self.hit(rect, id);
        let on = self.ease((id, "hover"), response.hovered());
        let t = self.theme;
        let (color, cover, ink) =
            if strong { (t.accent, 0.82 + 0.1 * on, t.on_accent) } else { (t.text, 0.07 + 0.09 * on, t.text) };
        self.glass((id, "gel"), rect, 4, Sort::Gel(color, cover));
        let down = if response.is_pointer_button_down_on() { self.pen.px } else { 0.0 };
        self.pen.text(rect.center() + vec2(0.0, down), Align2::CENTER_CENTER, text, self.font(12.0), ink);
        response
    }

    pub fn toggle(&self, rect: Rect, id: impl AsIdSalt + Copy, on: bool) -> bool {
        let response = self.hit(rect, id);
        let at = self.ease((id, "on"), on);
        self.glass((id, "well"), rect, 5, Sort::Well);
        self.pen.painter.add(self.slab((id, "liquid"), rect, 5, Sort::Gel(self.theme.accent, 0.8), at));
        let size = vec2(rect.height() + 2.0 * self.pen.px, rect.height() + 1.0 * self.pen.px);
        let x = rect.left() + rect.height() / 2.0 + at * (rect.width() - rect.height());
        self.glass((id, "bead"), Rect::from_center_size(pos2(x, rect.center().y), size), 5, Sort::Bead);
        response.clicked()
    }

    /// A glass tube, filled up to a part of it from 0 to 1. Returns where it ends.
    pub fn tube(&self, rect: Rect, id: impl AsIdSalt + Copy, full: f32, color: Color32) -> f32 {
        self.glass((id, "well"), rect, 3, Sort::Well);
        let inner = rect.shrink(self.pen.px);
        let end = inner.left() + inner.width() * full.clamp(0.0, 1.0);
        if end - inner.left() > 2.0 * self.pen.px {
            self.glass((id, "liquid"), inner.with_max_x(end), 2, Sort::Gel(color, 0.85));
        }
        end
    }

    /// A tube with a bead to drag along. Returns the new value while it changes.
    pub fn slider(&self, rect: Rect, id: impl AsIdSalt + Copy, value: f32, range: std::ops::RangeInclusive<f32>) -> Option<f32> {
        let response = self.ui.interact(rect, self.ui.scope_id().with(id), Sense::CLICK | Sense::DRAG);
        let (low, high) = (*range.start(), *range.end());
        let bead = vec2(16.0, 20.0);
        let way = rect.shrink2(vec2(bead.x / 2.0, 0.0));
        let part = ((value - low) / (high - low)).clamp(0.0, 1.0);
        let line = Rect::from_center_size(rect.center(), vec2(rect.width(), 10.0));
        let x = way.left() + part * way.width();
        self.tube(line, id, (x - line.left()) / line.width(), self.theme.accent);
        let grown = self.ease((id, "near"), response.hovered() || response.dragged()) * self.pen.px;
        self.glass((id, "bead"), Rect::from_center_size(pos2(x, rect.center().y), bead).expand(grown), 4, Sort::Bead);
        let pointer = response.interact_pointer_pos().filter(|_| response.dragged() || response.clicked())?;
        Some(low + ((pointer.x - way.left()) / way.width()).clamp(0.0, 1.0) * (high - low))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_step_evenly() {
        let steps: Vec<f32> = (0..6).map(|row| inset(6, row)).collect();
        assert!(steps.windows(2).all(|pair| pair[0] >= pair[1]), "{steps:?}");
        assert_eq!(*steps.last().unwrap(), 0.0);
    }

    #[test]
    fn pixel_text_lands_on_whole_pixels() {
        assert_eq!(crisp(1.5, 14.0) * 1.5, 22.0);
        assert_eq!(crisp(1.0, 12.0), 11.0);
        // Too far from a sharp size, so left alone.
        assert_eq!(crisp(1.0, 16.0), 16.0);
    }
}
