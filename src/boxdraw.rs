//! Draws lines and blocks (─ │ ╭ █ ▄ ...) as shapes instead of font characters.
//!
//! Programs build frames and progress bars out of these. Font glyphs leave
//! hairline gaps between rows; shapes that fill the whole cell always join up.

use std::f32::consts::FRAC_PI_2;

use eframe::egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

/// Which edges a line character touches: left, right, up, down.
/// 0 is no line, 1 is a thin line, 2 is a thick one.
fn arms(c: char) -> Option<[u8; 4]> {
    Some(match c {
        '─' => [1, 1, 0, 0],
        '━' => [2, 2, 0, 0],
        '│' => [0, 0, 1, 1],
        '┃' => [0, 0, 2, 2],
        '┌' => [0, 1, 0, 1],
        '┐' => [1, 0, 0, 1],
        '└' => [0, 1, 1, 0],
        '┘' => [1, 0, 1, 0],
        '├' => [0, 1, 1, 1],
        '┤' => [1, 0, 1, 1],
        '┬' => [1, 1, 0, 1],
        '┴' => [1, 1, 1, 0],
        '┼' => [1, 1, 1, 1],
        '┏' => [0, 2, 0, 2],
        '┓' => [2, 0, 0, 2],
        '┗' => [0, 2, 2, 0],
        '┛' => [2, 0, 2, 0],
        '┣' => [0, 2, 2, 2],
        '┫' => [2, 0, 2, 2],
        '┳' => [2, 2, 0, 2],
        '┻' => [2, 2, 2, 0],
        '╋' => [2, 2, 2, 2],
        '╴' => [1, 0, 0, 0],
        '╶' => [0, 1, 0, 0],
        '╵' => [0, 0, 1, 0],
        '╷' => [0, 0, 0, 1],
        _ => return None,
    })
}

/// Part of the cell that a block character fills: left, top, right, bottom,
/// each from 0 to 1.
fn block(c: char) -> Option<[f32; 4]> {
    let eighths = |first: char| (c as u32 - first as u32 + 1) as f32 / 8.0;
    Some(match c {
        // ▁ ▂ ... █ grow up from the bottom.
        '\u{2581}'..='\u{2588}' => [0.0, 1.0 - eighths('\u{2581}'), 1.0, 1.0],
        // ▉ ▊ ... ▏ shrink towards the left.
        '\u{2589}'..='\u{258F}' => [0.0, 0.0, 1.0 - eighths('\u{2589}'), 1.0],
        '▀' => [0.0, 0.0, 1.0, 0.5],
        '▐' => [0.5, 0.0, 1.0, 1.0],
        '▔' => [0.0, 0.0, 1.0, 0.125],
        '▕' => [0.875, 0.0, 1.0, 1.0],
        _ => return None,
    })
}

/// The four quarters of a cell a character fills: top left, top right, bottom
/// left, bottom right.
fn quarters(c: char) -> Option<[bool; 4]> {
    let bits = match c {
        '▖' => 0b0010,
        '▗' => 0b0001,
        '▘' => 0b1000,
        '▙' => 0b1011,
        '▚' => 0b1001,
        '▛' => 0b1110,
        '▜' => 0b1101,
        '▝' => 0b0100,
        '▞' => 0b0110,
        '▟' => 0b0111,
        _ => return None,
    };
    Some([bits & 8 != 0, bits & 4 != 0, bits & 2 != 0, bits & 1 != 0])
}

type Point = (f32, f32);

/// Strokes from edge to edge, which `greeting.rs` writes the name with. In the
/// cell, x goes from 0 to 1 and y from 0 (top) to 1.
fn strokes(c: char) -> Option<&'static [[Point; 2]]> {
    Some(match c {
        '╱' => &[[(0.0, 1.0), (1.0, 0.0)]],
        '╲' => &[[(0.0, 0.0), (1.0, 1.0)]],
        '⎽' => &[[(0.0, 1.0), (1.0, 1.0)]],
        '⎸' => &[[(0.0, 0.0), (0.0, 1.0)]],
        '⎹' => &[[(1.0, 0.0), (1.0, 1.0)]],
        // An angle, and one with a straight side.
        '⦟' => &[[(1.0, 0.0), (0.0, 1.0)], [(0.0, 1.0), (1.0, 1.0)]],
        '⦜' => &[[(0.0, 0.0), (0.0, 1.0)], [(0.0, 1.0), (1.0, 1.0)]],
        _ => return None,
    })
}

/// Half a cell, cut from corner to corner.
fn triangle(c: char) -> Option<[Point; 3]> {
    let (nw, ne, sw, se) = ((0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0));
    Some(match c {
        '◢' => [sw, ne, se],
        '◣' => [nw, sw, se],
        '◤' => [nw, ne, sw],
        '◥' => [nw, ne, se],
        _ => return None,
    })
}

/// Draws `c` into `cell` if it's one of ours. Returns `false` if the font
/// should draw it. `pixel` is the size of one screen pixel.
pub fn draw(painter: &Painter, c: char, cell: Rect, color: Color32, pixel: f32) -> bool {
    // Nearly every character stops here.
    if !('\u{2300}'..='\u{29FF}').contains(&c) {
        return false;
    }
    if let Some(lines) = strokes(c) {
        let at = |(x, y): (f32, f32)| pos2(cell.left() + x * cell.width(), cell.top() + y * cell.height());
        let wide = (cell.width() / 4.6).max(pixel);
        for [from, to] in lines {
            painter.line_segment([at(*from), at(*to)], Stroke::new(wide, color));
            // Round ends, so that strokes of neighbouring cells join smoothly.
            // A little smaller than the stroke, or they would show as beads.
            painter.circle_filled(at(*from), wide / 2.0 - pixel * 0.35, color);
            painter.circle_filled(at(*to), wide / 2.0 - pixel * 0.35, color);
        }
        return true;
    }
    if let Some(corners) = triangle(c) {
        let points = corners.map(|(x, y)| pos2(cell.left() + x * cell.width(), cell.top() + y * cell.height()));
        let mut mesh = Mesh::default();
        points.iter().for_each(|point| mesh.colored_vertex(*point, color));
        mesh.add_triangle(0, 1, 2);
        painter.add(Shape::mesh(mesh));
        // A mesh has jagged edges. A thin line smooths the slanted one.
        let slant = if matches!(c, '◢' | '◤') { [cell.right_top(), cell.left_bottom()] } else { [cell.min, cell.max] };
        painter.line_segment(slant, Stroke::new(pixel, color));
        return true;
    }
    if !('\u{2500}'..='\u{259F}').contains(&c) {
        return false;
    }
    let snap = |v: f32| (v / pixel).round() * pixel;
    let part = |x0: f32, y0: f32, x1: f32, y1: f32| {
        Rect::from_min_max(
            pos2(snap(cell.left() + x0 * cell.width()), snap(cell.top() + y0 * cell.height())),
            pos2(snap(cell.left() + x1 * cell.width()), snap(cell.top() + y1 * cell.height())),
        )
    };
    let fill = |rect: Rect| {
        painter.rect_filled(rect, 0.0, color);
    };

    if let Some([x0, y0, x1, y1]) = block(c) {
        fill(part(x0, y0, x1, y1));
        return true;
    }
    if let Some(filled) = quarters(c) {
        for (i, _) in filled.iter().enumerate().filter(|(_, on)| **on) {
            let (x, y) = ((i % 2) as f32 / 2.0, (i / 2) as f32 / 2.0);
            fill(part(x, y, x + 0.5, y + 0.5));
        }
        return true;
    }
    if let Some(strength) = match c {
        '░' => Some(0.25),
        '▒' => Some(0.5),
        '▓' => Some(0.75),
        _ => None,
    } {
        painter.rect_filled(cell, 0.0, color.gamma_multiply(strength));
        return true;
    }

    let thin = snap(cell.width() / 8.0).max(pixel);
    // Top left corner of the thin line crossing, on whole pixels so it's sharp.
    let origin = pos2(snap(cell.center().x - thin / 2.0), snap(cell.center().y - thin / 2.0));
    let middle = origin + vec2(thin, thin) / 2.0;

    if let Some([left, right, up, down]) = arms(c) {
        let widest = left.max(right).max(up).max(down) as f32 * thin;
        let half = widest / 2.0;
        let bar = |weight: u8| weight as f32 * thin / 2.0;
        if left > 0 {
            let h = bar(left);
            fill(rect(cell.left(), middle.y - h, middle.x + half, middle.y + h));
        }
        if right > 0 {
            let h = bar(right);
            fill(rect(middle.x - half, middle.y - h, cell.right(), middle.y + h));
        }
        if up > 0 {
            let h = bar(up);
            fill(rect(middle.x - h, cell.top(), middle.x + h, middle.y + half));
        }
        if down > 0 {
            let h = bar(down);
            fill(rect(middle.x - h, middle.y - half, middle.x + h, cell.bottom()));
        }
        return true;
    }

    // Rounded corners: a quarter circle, with straight ends out to the edges.
    // `sx` and `sy` point from the crossing to the edges that the line reaches.
    let (sx, sy) = match c {
        '╭' => (1.0, 1.0),
        '╮' => (-1.0, 1.0),
        '╰' => (1.0, -1.0),
        '╯' => (-1.0, -1.0),
        _ => return false,
    };
    let radius = cell.width() / 2.0;
    let center = middle + vec2(sx, sy) * radius;
    let edge_x = if sx > 0.0 { cell.right() } else { cell.left() };
    let edge_y = if sy > 0.0 { cell.bottom() } else { cell.top() };
    let mut points = vec![pos2(edge_x, middle.y)];
    points.extend((0..=8).map(|i| {
        let angle = FRAC_PI_2 * i as f32 / 8.0;
        center - vec2(sx * angle.sin(), sy * angle.cos()) * radius
    }));
    points.push(pos2(middle.x, edge_y));
    painter.line(points, Stroke::new(thin, color));
    true
}

fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
    Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_fill_the_right_part() {
        assert_eq!(block('█'), Some([0.0, 0.0, 1.0, 1.0]));
        assert_eq!(block('▄'), Some([0.0, 0.5, 1.0, 1.0]));
        assert_eq!(block('▌'), Some([0.0, 0.0, 0.5, 1.0]));
        assert_eq!(block('▏'), Some([0.0, 0.0, 0.125, 1.0]));
    }
}
