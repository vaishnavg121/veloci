//! The pixel look: panels with stepped corners, sharp little icons and the
//! controls made of them. Everything snaps to one grid of square "art pixels".

use eframe::egui::{
    Align2, AsIdSalt, Color32, FontFamily, FontId, Mesh, Painter, Pos2, Rect, Response, Sense, Shape, TextureId, Ui, Vec2, pos2,
    vec2,
};

use crate::theme::{Theme, fade, mix};

/// Draws with art pixels of a fixed size.
#[derive(Clone)]
pub struct Pen {
    pub painter: Painter,
    /// Size of one art pixel, a whole number of screen pixels.
    pub px: f32,
}

/// Size of an art pixel for panels and icons at this screen scale.
pub fn art_pixel(pixels_per_point: f32, wanted: f32) -> f32 {
    (wanted * pixels_per_point).round().max(1.0) / pixels_per_point
}

/// How far a round corner of `radius` steps comes in, row by row from the edge.
fn inset(radius: usize, row: usize) -> f32 {
    let r = radius as f32;
    let y = r - row as f32 - 0.5;
    (r - (r * r - y * y).max(0.0).sqrt()).round()
}

impl Pen {
    pub fn new(ui: &Ui) -> Self {
        Self { painter: ui.painter().clone(), px: art_pixel(ui.ctx().pixels_per_point(), 2.0) }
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
        if color.a() == 0 {
            return;
        }
        for strip in self.strips(self.snap(rect), radius) {
            self.painter.rect_filled(strip, 0, color);
        }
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
        let rect = self.snap(rect);
        let px = self.px;
        let most = (rect.width().min(rect.height()) / 2.0 / px).max(0.0) as usize;
        let radius = radius.min(most);
        let band = radius as f32 * px;
        let block = |x0: f32, y0: f32, x1: f32, y1: f32| {
            self.painter.rect_filled(Rect::from_min_max(pos2(x0, y0), pos2(x1, y1)), 0, color);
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

    /// Pixel art in one colour, centred. Any letter but `.` is a pixel.
    pub fn icon(&self, center: Pos2, art: &[&str], color: Color32) {
        self.art(center, art, |_| color);
    }

    /// Pixel art in several colours, centred.
    pub fn art(&self, center: Pos2, art: &[&str], ink: impl Fn(u8) -> Color32) {
        let width = art.first().map_or(0, |row| row.len()) as f32 * self.px;
        let size = vec2(width, art.len() as f32 * self.px);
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
                    let min = corner + vec2(start as f32, y as f32) * self.px;
                    let size = vec2((x - start) as f32, 1.0) * self.px;
                    self.painter.rect_filled(Rect::from_min_size(min, size), 0, ink(row[start]));
                }
            }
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
}

impl<'a> Kit<'a> {
    pub fn new(ui: &'a Ui, theme: &'a Theme) -> Self {
        Self { ui, pen: Pen::new(ui), theme, scale: ui.ctx().pixels_per_point() }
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

    pub fn icon_button(&self, rect: Rect, id: &str, art: &[&str], tip: &str) -> Response {
        let response = self.hit(rect, id);
        let on = self.ease((id, "hover"), response.hovered());
        self.pen.fill(rect, 4, fade(self.theme.raised, on));
        self.pen.icon(rect.center(), art, mix(self.theme.muted, self.theme.text, on));
        if tip.is_empty() { response } else { response.on_hover_text(tip) }
    }

    /// A button with words. `strong` is for the one that matters most.
    pub fn button(&self, rect: Rect, id: impl AsIdSalt + Copy, text: &str, strong: bool) -> Response {
        let response = self.hit(rect, id);
        let on = self.ease((id, "hover"), response.hovered());
        let t = self.theme;
        let (fill, ink) =
            if strong { (mix(t.accent, t.text, on * 0.25), t.on_accent) } else { (mix(t.raised, t.text, on * 0.12), t.text) };
        self.pen.fill(rect, 4, fill);
        self.pen.text(rect.center(), Align2::CENTER_CENTER, text, self.font(12.0), ink);
        response
    }

    pub fn toggle(&self, rect: Rect, id: impl AsIdSalt + Copy, on: bool) -> bool {
        let response = self.hit(rect, id);
        let t = self.theme;
        let at = self.ease((id, "on"), on);
        self.pen.fill(rect, 5, mix(t.raised, t.accent, at));
        let knob = rect.height() - 4.0 * self.pen.px;
        let x = rect.left() + 2.0 * self.pen.px + at * (rect.width() - knob - 4.0 * self.pen.px);
        let knob = Rect::from_min_size(pos2(x, rect.top() + 2.0 * self.pen.px), Vec2::splat(knob));
        self.pen.fill(knob, 3, mix(t.muted, t.on_accent, at));
        response.clicked()
    }

    /// A bar of blocks to drag along. Returns the new value while it changes.
    pub fn slider(&self, rect: Rect, id: impl AsIdSalt, value: f32, range: std::ops::RangeInclusive<f32>) -> Option<f32> {
        let response = self.ui.interact(rect, self.ui.scope_id().with(id), Sense::CLICK | Sense::DRAG);
        let (low, high) = (*range.start(), *range.end());
        let t = self.theme;
        let px = self.pen.px;
        let count = (rect.width() / (4.0 * px)) as usize;
        let filled = ((value - low) / (high - low) * count as f32).round() as usize;
        for i in 0..count {
            let on = i < filled;
            let tall = if i + 1 == filled { 8.0 } else { 4.0 } * px;
            let block =
                Rect::from_center_size(pos2(rect.left() + (i as f32 * 4.0 + 1.5) * px, rect.center().y), vec2(3.0 * px, tall));
            self.pen.fill(block, 0, if on { t.accent } else { t.raised });
        }
        let pointer = response.interact_pointer_pos().filter(|_| response.dragged() || response.clicked())?;
        let part = ((pointer.x - rect.left()) / (count as f32 * 4.0 * px)).clamp(0.0, 1.0);
        Some(low + part * (high - low))
    }
}

/// Icons, one letter for each art pixel.
#[rustfmt::skip]
pub mod icons {
    pub type Art = &'static [&'static str];
    pub const PLUS: Art = &["...x...", "...x...", "...x...", "xxxxxxx", "...x...", "...x...", "...x..."];
    pub const DOWN: Art = &["x.....x", ".x...x.", "..x.x..", "...x..."];
    pub const RIGHT: Art = &["x...", ".x..", "..x.", "...x", "..x.", ".x..", "x..."];
    pub const CLOSE: Art = &["x.....x", ".x...x.", "..x.x..", "...x...", "..x.x..", ".x...x.", "x.....x"];
    pub const MINIMIZE: Art = &[".......", ".......", ".......", "xxxxxxx", ".......", ".......", "......."];
    pub const MAXIMIZE: Art = &["xxxxxxx", "x.....x", "x.....x", "x.....x", "x.....x", "x.....x", "xxxxxxx"];
    pub const RESTORE: Art = &["..xxxxx", "..x...x", "xxxxx.x", "x...x.x", "x...xxx", "x...x..", "xxxxx.."];
    pub const SEARCH: Art = &[".xxxx....", "x....x...", "x....x...", "x....x...", "x....x...", ".xxxx....", ".....xx..", "......xx.", ".......xx"];
    pub const GEAR: Art = &["...xxx...", ".xx.x.xx.", ".x.....x.", "x..xxx..x", "xx.x.x.xx", "x..xxx..x", ".x.....x.", ".xx.x.xx.", "...xxx..."];
    pub const COMMAND: Art = &["x........", ".x.......", "..x......", "...x.....", "..x......", ".x.......", "x...xxxxx"];
    pub const SPLIT_RIGHT: Art = &["xxxxxxxxx", "x...x...x", "x...x...x", "x...x...x", "x...x...x", "x...x...x", "xxxxxxxxx"];
    pub const SPLIT_DOWN: Art = &["xxxxxxxxx", "x.......x", "x.......x", "xxxxxxxxx", "x.......x", "x.......x", "xxxxxxxxx"];
    pub const SHIELD: Art = &["....x....", ".xxxxxxx.", ".xxxx..x.", ".xxxx..x.", ".xxxx..x.", ".x..xxxx.", "..x.xxx..", "...xxx...", "....x...."];
    pub const FOLDER: Art = &[".xxx.....", "x...xxxx.", "x.......x", "x.......x", "x.......x", "x.......x", ".xxxxxxx."];
    pub const PIN: Art = &["..xxxxx..", "...xxx...", "...xxx...", "..xxxxx..", ".xxxxxxx.", "....x....", "....x....", "....x...."];
    pub const COPY: Art = &["xxxxxx...", "x....x...", "x..xxxxxx", "x..x....x", "x..x....x", "xxxx....x", "...x....x", "...xxxxxx"];
    pub const PENCIL: Art = &[".......x.", "......x.x", ".....x.x.", "....x.x..", "...x.x...", "..x.x....", ".x.x.....", ".xx......"];
    pub const TRASH: Art = &["...xxx...", "xxxxxxxxx", ".........", ".xxxxxxx.", ".x.x.x.x.", ".x.x.x.x.", ".x.x.x.x.", ".xxxxxxx."];
    pub const EYE: Art = &["..xxxxx..", ".x.....x.", "x..xxx..x", "x..xxx..x", "x..xxx..x", ".x.....x.", "..xxxxx.."];
    pub const CAST: Art = &["x.......x", "x.x...x.x", "x.x.x.x.x", "x.x...x.x", "x.......x", "....x....", "....x....", "...xxx..."];
    pub const HEART: Art = &[".xx...xx.", "xxxx.xxxx", "xxxxxxxxx", "xxxxxxxxx", ".xxxxxxx.", "..xxxxx..", "...xxx...", "....x...."];
    pub const REFRESH: Art = &["..xxxx..x", ".x....x.x", "x......xx", "x....xxxx", "x........", "x.......x", ".x.....x.", "..xxxxx.."];
    pub const WINDOW: Art = &["xxxxxxxxx", "xxxxxxxxx", "x.......x", "x.......x", "x.......x", "x.......x", "xxxxxxxxx"];

    // Shells. b is the tile, w the drawing on it.
    pub const POWERSHELL: Art = &[".bbbbbbbbbbb.", "bbbbbbbbbbbbb", "bbbwwbbbbbbbb", "bbbbwwbbbbbbb", "bbbbbwwbbbbbb", "bbbbbbwwbbbbb", "bbbbbwwbbbbbb", "bbbbwwbbbbbbb", "bbbwwbbwwwwbb", "bbbbbbbbbbbbb", ".bbbbbbbbbbb."];
    pub const PROMPT: Art = &[".bbbbbbbbbbb.", "bbbbbbbbbbbbb", "bbbbbbbbbbbbb", "bbwwbbwbbwbbb", "bwbbbbbbbbwbb", "bwbbbbbbbbbwb", "bwbbbbbbbbbbw", "bbwwbbwbbbbbb", "bbbbbbbbbbbbb", "bbbbbbbbbbbbb", ".bbbbbbbbbbb."];
    pub const LINUX: Art = &[".bbbbbbbbbbb.", "bbbbbbbbbbbbb", "bbbbbbbbbbbbb", "bbbbbbbbbbbbb", "bbwwbbbwbbbbb", "bwbbwbwbbbbbb", "bwbbbwwbbbbbb", "bbbbbbbbwwwbb", "bbbbbbbbbbbbb", "bbbbbbbbbbbbb", ".bbbbbbbbbbb."];
    pub const GIT: Art = &[".bbbbbbbbbbb.", "bbbbbbbbbbbbb", "bbbwwbbbbbbbb", "bbbwwbbbbbbbb", "bbbbwbbbwwbbb", "bbbbwbbbwwbbb", "bbbbwwwwwbbbb", "bbbbwbbbbbbbb", "bbbwwbbbbbbbb", "bbbwwbbbbbbbb", ".bbbbbbbbbbb."];
    pub const TOOLS: Art = &[".bbbbbbbbbbb.", "bbbbbbbbbbbbb", "bbbbwbbbwbbbb", "bbbwbbbbbwbbb", "bbwbbbwbbbwbb", "bwbbbbwbbbbwb", "bbwbbbwbbbwbb", "bbbwbbbbbwbbb", "bbbbwbbbwbbbb", "bbbbbbbbbbbbb", ".bbbbbbbbbbb."];
    pub const REMOTE: Art = &[".bbbbbbbbbbb.", "bbbbbbbbbbbbb", "bbwwwwwwwwwbb", "bbwbbbbbbbwbb", "bbwbwbwbbbwbb", "bbwbbbbbbbwbb", "bbwwwwwwwwwbb", "bbbbbbwbbbbbb", "bbwwwwwwwwwbb", "bbbbbbbbbbbbb", ".bbbbbbbbbbb."];
    pub const OTHER: Art = &[".bbbbbbbbbbb.", "bbbbbbbbbbbbb", "bbbbbbbbbbbbb", "bbwbbbwbbbbbb", "bbbwbwbbbbbbb", "bbbbwbbbbbbbb", "bbbwbwbbbbbbb", "bbwbbbwbwwwbb", "bbbbbbbbbbbbb", "bbbbbbbbbbbbb", ".bbbbbbbbbbb."];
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
