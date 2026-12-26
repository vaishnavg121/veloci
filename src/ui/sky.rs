//! The night sky behind the text: stars that twinkle, a faint band of haze, and
//! a shooting star now and then. It is see-through, so the glass and your
//! desktop stay visible between the stars.

use std::f32::consts::TAU;

use eframe::egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Vec2, pos2, vec2};

use crate::theme::{Theme, fade, hex, mix};

/// How long a shooting star takes, in seconds.
pub const METEOR: f32 = 1.1;

/// One star for this many square points.
const SPARSE: f32 = 4600.0;

pub struct Sky<'a> {
    pub theme: &'a Theme,
    /// How strong it is, from 0 to 1.
    pub on: f32,
    pub time: f32,
    /// The view shifts a little with your mouse. Near stars move more.
    pub shift: Vec2,
    /// A shooting star: how far it has come, from 0 to 1, and which way it takes.
    pub meteor: Option<(f32, u32)>,
}

/// The same scattered number from 0 to 1 for the same `i`.
fn strewn(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9e37_79b9) ^ 0x5bd1_e995;
    x = (x ^ (x >> 15)).wrapping_mul(0x85eb_ca6b);
    x = (x ^ (x >> 13)).wrapping_mul(0xc2b2_ae35);
    ((x ^ (x >> 16)) >> 8) as f32 / (1 << 24) as f32
}

/// Smooth hills of scattered numbers, for the haze.
fn cloudy(at: Pos2) -> f32 {
    let (x0, y0) = (at.x.floor(), at.y.floor());
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (tx, ty) = (ease(at.x - x0), ease(at.y - y0));
    let corner = |dx: f32, dy: f32| strewn(((x0 + dx) as i32 as u32).wrapping_mul(7919) ^ ((y0 + dy) as i32 as u32));
    let across = |dy: f32| corner(0.0, dy) * (1.0 - tx) + corner(1.0, dy) * tx;
    across(0.0) * (1.0 - ty) + across(1.0) * ty
}

/// A round glow that fades out towards its edge.
pub fn glow(painter: &Painter, center: Pos2, size: Vec2, color: Color32) {
    const STEPS: u32 = 20;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, color);
    // Half as bright a third of the way out, which looks like light.
    for (far, part) in [(0.36, 0.42), (1.0, 0.0)] {
        for i in 0..STEPS {
            let (sin, cos) = (i as f32 / STEPS as f32 * TAU).sin_cos();
            mesh.colored_vertex(center + vec2(cos * size.x, sin * size.y) * far, color.gamma_multiply(part));
        }
    }
    for i in 0..STEPS {
        let next = (i + 1) % STEPS;
        mesh.add_triangle(0, 1 + i, 1 + next);
        mesh.add_triangle(1 + i, 1 + next, 1 + STEPS + i);
        mesh.add_triangle(1 + next, 1 + STEPS + next, 1 + STEPS + i);
    }
    painter.add(Shape::mesh(mesh));
}

/// A thin streak that is bright at `from` and gone at `to`.
fn streak(painter: &Painter, from: Pos2, to: Pos2, wide: f32, color: Color32) {
    let side = (to - from).normalized().rot90() * wide / 2.0;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(from - side, color);
    mesh.colored_vertex(from + side, color);
    mesh.colored_vertex(to, Color32::TRANSPARENT);
    mesh.add_triangle(0, 1, 2);
    painter.add(Shape::mesh(mesh));
}

impl Sky<'_> {
    pub fn paint(&self, painter: &Painter, window: Rect) {
        if self.on <= 0.01 {
            return;
        }
        let painter = painter.with_clip_rect(window);
        self.haze(&painter, window);
        self.stars(&painter, window);
        if let Some((part, way)) = self.meteor {
            self.shooting_star(&painter, window, part, way);
        }
    }

    /// Midnight blue from above, and a band like the Milky Way across it.
    fn haze(&self, painter: &Painter, window: Rect) {
        const COLUMNS: usize = 36;
        const ROWS: usize = 22;
        let strong = if self.theme.light { 0.35 } else { 1.0 };
        let mut mesh = Mesh::default();
        for row in 0..=ROWS {
            for column in 0..=COLUMNS {
                let part = vec2(column as f32 / COLUMNS as f32, row as f32 / ROWS as f32);
                let at = part * window.size() / 210.0;
                let drift = self.time * 0.006;
                let cloud = cloudy(pos2(at.x + drift, at.y)) * 0.62 + cloudy(pos2(at.x * 2.3 + 40.0, at.y * 2.3 - drift)) * 0.38;
                // The band runs from the lower left to the upper right.
                let off = (part.y - (0.95 - part.x * 0.95) + (cloud - 0.5) * 0.22) / 0.24;
                let band = (-off * off).exp() * (0.25 + cloud);
                let above = (1.0 - part.y * 1.3).max(0.0);
                let color = mix(hex(0x3d52b8), hex(0x8a62c4), (cloud * 1.5 - 0.35).clamp(0.0, 1.0));
                let color = mix(color, self.theme.accent, 0.1);
                mesh.colored_vertex(
                    window.min + part * window.size(),
                    fade(color, (band * 0.2 + above * 0.07) * strong * self.on),
                );
            }
        }
        let wide = COLUMNS as u32 + 1;
        for row in 0..ROWS as u32 {
            for column in 0..COLUMNS as u32 {
                let i = row * wide + column;
                mesh.add_triangle(i, i + 1, i + wide);
                mesh.add_triangle(i + 1, i + wide, i + wide + 1);
            }
        }
        painter.add(Shape::mesh(mesh));
    }

    fn stars(&self, painter: &Painter, window: Rect) {
        let count = (window.area() / SPARSE).clamp(60.0, 700.0) as u32;
        for i in 0..count {
            let luck = |k: u32| strewn(i * 8 + k);
            // Many faint ones and few bright ones, as in the real sky.
            let bright = luck(2).powi(5);
            let near = 0.3 + bright;
            let at = window.min + vec2(luck(0), luck(1).powf(1.15)) * window.size() + self.shift * near;
            let twinkle = 0.78 + 0.22 * (self.time * (0.5 + 1.7 * luck(3)) + luck(4) * TAU).sin();
            let tint = match (luck(5) * 6.0) as u32 {
                0 | 1 => hex(0xa9c4ff),
                2 => hex(0xffe0bf),
                _ => Color32::WHITE,
            };
            let ink = if self.theme.light { mix(self.theme.accent, self.theme.text, 0.4) } else { tint };
            let shown = (0.2 + 0.8 * bright.sqrt()) * twinkle * self.on;
            let size = 0.55 + 0.95 * bright;
            if bright > 0.3 {
                glow(painter, at, Vec2::splat(size * 8.0), fade(ink, 0.2 * shown));
            }
            if bright > 0.72 {
                // The brightest have rays.
                let long = 5.0 + 6.0 * bright * twinkle;
                for way in [vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, 1.0), vec2(0.0, -1.0)] {
                    streak(painter, at, at + way * long, 1.1, fade(ink, 0.55 * shown));
                }
            }
            painter.circle_filled(at, size, fade(ink, shown));
        }
    }

    fn shooting_star(&self, painter: &Painter, window: Rect, part: f32, way: u32) {
        let start = window.min + vec2(0.45 + 0.5 * strewn(way), 0.05 + 0.25 * strewn(way + 1)) * window.size();
        let turn = 2.45 + 0.35 * strewn(way + 2);
        let path = vec2(turn.cos(), turn.sin()) * window.width() * 0.34;
        // Quick at first, then it burns out.
        let gone = 1.0 - (1.0 - part).powi(2);
        let shown = (part * 8.0).min(1.0) * (1.0 - part) * self.on;
        let head = start + path * gone;
        let tail = head - path.normalized() * (40.0 + 130.0 * (1.0 - part)) * (part * 5.0).min(1.0);
        let ink = if self.theme.light { self.theme.accent } else { Color32::WHITE };
        streak(painter, head, tail, 2.0, fade(ink, 0.9 * shown));
        glow(painter, head, Vec2::splat(9.0), fade(ink, 0.6 * shown));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stars_are_spread_evenly() {
        let mut quarters = [0; 4];
        for i in 0..4000 {
            let (x, y) = (strewn(i * 8), strewn(i * 8 + 1));
            assert!((0.0..1.0).contains(&x) && (0.0..1.0).contains(&y));
            quarters[(x * 2.0) as usize + 2 * (y * 2.0) as usize] += 1;
        }
        assert!(quarters.iter().all(|n| (850..1150).contains(n)), "{quarters:?}");
    }

    #[test]
    fn the_haze_has_no_jumps() {
        for i in 0..400 {
            let at = pos2(i as f32 * 0.037, i as f32 * 0.021);
            assert!((cloudy(at) - cloudy(at + vec2(0.001, 0.001))).abs() < 0.01);
        }
    }
}
