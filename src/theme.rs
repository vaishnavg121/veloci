//! Every colour in the app. This is the first file to edit to make Nila yours.

use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};
use eframe::egui::Color32;

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// The window behind the text: deep blue, like a clear night.
pub const NIGHT: Color32 = hex(0x111A26);
/// Buttons under the pointer, and the thin window edge.
pub const RAISED: Color32 = hex(0x223044);
/// Normal text.
pub const TEXT: Color32 = hex(0xD5DEE8);
/// Quiet text, such as the window title.
pub const MUTED: Color32 = hex(0x8496AA);
/// The accent: the cursor and the moon in the title bar.
pub const MOON: Color32 = hex(0xF3DDA6);
/// Background of selected text.
pub const SELECTION: Color32 = hex(0x33486A);
/// The close button under the pointer.
pub const CLOSE: Color32 = hex(0xC4424F);

/// The 16 colours programs ask for by number ("red", "bright blue"...).
/// Order: black, red, green, yellow, blue, magenta, cyan, white, then bright.
const ANSI: [Color32; 16] = [
    hex(0x2A384B),
    hex(0xE8707A),
    hex(0x8CCB92),
    hex(0xE5C07B),
    hex(0x78AEED),
    hex(0xC79BE0),
    hex(0x6CC7CB),
    hex(0xC3CEDA),
    hex(0x70839A),
    hex(0xF58F97),
    hex(0xA9DFAD),
    hex(0xF3D69A),
    hex(0x9CC7FA),
    hex(0xDCB6F0),
    hex(0x91DEE1),
    hex(0xF1F5F9),
];

/// Turns a colour as the terminal core describes it into one we can draw.
///
/// `overrides` holds colours that the running program has redefined.
pub fn resolve(color: Color, overrides: &Colors) -> Color32 {
    let index = match color {
        // "True colour": the program gave us exact red, green and blue values.
        Color::Spec(rgb) => return from_rgb(rgb),
        Color::Indexed(index) => index as usize,
        Color::Named(name) => name as usize,
    };
    overrides[index].map_or_else(|| by_index(index), from_rgb)
}

/// The colour for a slot in the terminal's palette.
pub fn by_index(index: usize) -> Color32 {
    match index {
        0..16 => ANSI[index],
        // A 6 x 6 x 6 cube of colours, fixed by an old xterm convention.
        16..232 => {
            let n = index - 16;
            let level = |v: usize| if v == 0 { 0 } else { (v * 40 + 55) as u8 };
            Color32::from_rgb(level(n / 36), level(n / 6 % 6), level(n % 6))
        }
        // 24 steps of grey.
        232..256 => Color32::from_gray(((index - 232) * 10 + 8) as u8),
        i if i == NamedColor::Background as usize => NIGHT,
        i if i == NamedColor::Cursor as usize => MOON,
        i if (NamedColor::DimBlack as usize..=NamedColor::DimWhite as usize).contains(&i) => {
            dim(ANSI[i - NamedColor::DimBlack as usize])
        }
        i if i == NamedColor::DimForeground as usize => dim(TEXT),
        _ => TEXT,
    }
}

/// Fades a colour towards the background.
pub fn dim(color: Color32) -> Color32 {
    color.lerp_to_gamma(NIGHT, 0.4)
}

pub fn to_rgb(color: Color32) -> Rgb {
    Rgb {
        r: color.r(),
        g: color.g(),
        b: color.b(),
    }
}

fn from_rgb(rgb: Rgb) -> Color32 {
    Color32::from_rgb(rgb.r, rgb.g, rgb.b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colour_cube_matches_xterm() {
        assert_eq!(by_index(16), Color32::from_rgb(0, 0, 0));
        assert_eq!(by_index(196), Color32::from_rgb(255, 0, 0));
        assert_eq!(by_index(231), Color32::from_rgb(255, 255, 255));
        assert_eq!(by_index(255), Color32::from_gray(238));
    }

    #[test]
    fn programs_can_redefine_colours() {
        let mut overrides = Colors::default();
        overrides[NamedColor::Red] = Some(Rgb { r: 1, g: 2, b: 3 });
        let red = Color::Named(NamedColor::Red);
        assert_eq!(resolve(red, &overrides), Color32::from_rgb(1, 2, 3));
        assert_eq!(resolve(red, &Colors::default()), ANSI[1]);
    }
}
