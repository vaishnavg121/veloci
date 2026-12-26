//! Every colour in the app.
//!
//! A `Scheme` is what you pick in Settings: a background, a text colour, the 16
//! terminal colours and an accent. A `Theme` is worked out from it: panels,
//! quiet text, Milo's skin and so on. To add your own, copy one in `SCHEMES`.

use std::sync::RwLock;

use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};
use eframe::egui::Color32;

pub const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

#[derive(Clone)]
pub struct Scheme {
    pub name: &'static str,
    background: u32,
    text: u32,
    /// Three accents: the main one, a quiet one and a contrasting one.
    accents: [u32; 3],
    /// Black, red, green, yellow, blue, magenta, cyan, white, then the same
    /// again but brighter.
    ansi: [u32; 16],
}

#[rustfmt::skip]
pub const SCHEMES: &[Scheme] = &[
    Scheme { name: "Milo", background: 0x14171a, text: 0xe9eee9, accents: [0x6fbf8b, 0x9cc7a4, 0x7dbdd0],
        ansi: [0x2a3033, 0xe98a86, 0x7fcf9a, 0xe3bd6f, 0x90b7e6, 0xc8b2ec, 0x84cdd0, 0xc3cbc6, 0x758079, 0xf5a9a4, 0xa3e2b6, 0xf2d391, 0xb0cef5, 0xdccbf7, 0xa8e2e4, 0xf6faf6] },
    Scheme { name: "Lavender", background: 0x16141d, text: 0xece8f4, accents: [0xc4b1f5, 0xb6a9c9, 0xf0b3cc],
        ansi: [0x302c3b, 0xf09cae, 0xa9d6a4, 0xefd08c, 0xa6bdf7, 0xcfb4f7, 0x9fd6e0, 0xcdc6da, 0x857d96, 0xfbbac6, 0xc4e8c0, 0xf9e0ab, 0xc3d3fc, 0xe1cffc, 0xbfe7ee, 0xfaf7ff] },
    Scheme { name: "Ember", background: 0x1a1513, text: 0xf3e9e2, accents: [0xe6b38c, 0xdfa29e, 0xc7abd3],
        ansi: [0x37302b, 0xec8a7c, 0xb3cb8b, 0xecc077, 0x9bb8dc, 0xd3a5cf, 0x94cbbd, 0xd6c8bd, 0x8d8078, 0xf8ab9e, 0xcbdfa9, 0xf8d79b, 0xb9d0ee, 0xe5c2e2, 0xb5e1d5, 0xfffaf5] },
    Scheme { name: "Tide", background: 0x11171f, text: 0xe5ecf3, accents: [0x90b7e6, 0x8bcdd0, 0xacb8e6],
        ansi: [0x28323e, 0xec8b94, 0x90cfa0, 0xe6c784, 0x8cb8f0, 0xbdaeee, 0x7fd0d5, 0xbfcad6, 0x73828f, 0xf8abb2, 0xb2e3bd, 0xf4dba4, 0xafd0fa, 0xd4c8f9, 0xa6e5e8, 0xf6fafe] },
    Scheme { name: "Campbell", background: 0x0c0c0c, text: 0xcccccc, accents: [0x3b9ede, 0x61d6d6, 0xf9f1a5],
        ansi: [0x0c0c0c, 0xc50f1f, 0x13a10e, 0xc19c00, 0x0037da, 0x881798, 0x3a96dd, 0xcccccc, 0x767676, 0xe74856, 0x16c60c, 0xf9f1a5, 0x3b78ff, 0xb4009e, 0x61d6d6, 0xf2f2f2] },
    Scheme { name: "One Half Dark", background: 0x282c34, text: 0xdcdfe4, accents: [0x61afef, 0x98c379, 0xe5c07b],
        ansi: [0x282c34, 0xe06c75, 0x98c379, 0xe5c07b, 0x61afef, 0xc678dd, 0x56b6c2, 0xdcdfe4, 0x5a6374, 0xe06c75, 0x98c379, 0xe5c07b, 0x61afef, 0xc678dd, 0x56b6c2, 0xdcdfe4] },
    Scheme { name: "Catppuccin Mocha", background: 0x1e1e2e, text: 0xcdd6f4, accents: [0xcba6f7, 0x94e2d5, 0xf5c2e7],
        ansi: [0x45475a, 0xf38ba8, 0xa6e3a1, 0xf9e2af, 0x89b4fa, 0xf5c2e7, 0x94e2d5, 0xbac2de, 0x585b70, 0xf38ba8, 0xa6e3a1, 0xf9e2af, 0x89b4fa, 0xf5c2e7, 0x94e2d5, 0xa6adc8] },
    Scheme { name: "Tokyo Night", background: 0x1a1b26, text: 0xc0caf5, accents: [0x7aa2f7, 0x7dcfff, 0xbb9af7],
        ansi: [0x15161e, 0xf7768e, 0x9ece6a, 0xe0af68, 0x7aa2f7, 0xbb9af7, 0x7dcfff, 0xa9b1d6, 0x414868, 0xf7768e, 0x9ece6a, 0xe0af68, 0x7aa2f7, 0xbb9af7, 0x7dcfff, 0xc0caf5] },
    Scheme { name: "Gruvbox", background: 0x282828, text: 0xebdbb2, accents: [0xfabd2f, 0x8ec07c, 0xfe8019],
        ansi: [0x282828, 0xcc241d, 0x98971a, 0xd79921, 0x458588, 0xb16286, 0x689d6a, 0xa89984, 0x928374, 0xfb4934, 0xb8bb26, 0xfabd2f, 0x83a598, 0xd3869b, 0x8ec07c, 0xebdbb2] },
    Scheme { name: "Nord", background: 0x2e3440, text: 0xd8dee9, accents: [0x88c0d0, 0xa3be8c, 0xb48ead],
        ansi: [0x3b4252, 0xbf616a, 0xa3be8c, 0xebcb8b, 0x81a1c1, 0xb48ead, 0x88c0d0, 0xe5e9f0, 0x4c566a, 0xbf616a, 0xa3be8c, 0xebcb8b, 0x81a1c1, 0xb48ead, 0x8fbcbb, 0xeceff4] },
    Scheme { name: "Rosé Pine", background: 0x191724, text: 0xe0def4, accents: [0xebbcba, 0x9ccfd8, 0xc4a7e7],
        ansi: [0x26233a, 0xeb6f92, 0x31748f, 0xf6c177, 0x9ccfd8, 0xc4a7e7, 0xebbcba, 0xe0def4, 0x6e6a86, 0xeb6f92, 0x31748f, 0xf6c177, 0x9ccfd8, 0xc4a7e7, 0xebbcba, 0xe0def4] },
    Scheme { name: "One Half Light", background: 0xfafafa, text: 0x383a42, accents: [0x0a7ab0, 0x50a14f, 0xa626a4],
        ansi: [0x383a42, 0xe45649, 0x50a14f, 0xc18301, 0x0184bc, 0xa626a4, 0x0997b3, 0xfafafa, 0x4f525d, 0xdf6c75, 0x98c379, 0xe4c07a, 0x61afef, 0xc577dd, 0x56b5c1, 0xffffff] },
];

#[derive(Clone)]
pub struct Theme {
    pub background: Color32,
    pub text: Color32,
    /// Quiet text.
    pub muted: Color32,
    /// The bar, the frame and pop-ups.
    pub surface: Color32,
    /// Buttons and fields on a surface.
    pub raised: Color32,
    /// Thin edges.
    pub line: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub third: Color32,
    pub good: Color32,
    pub warn: Color32,
    pub bad: Color32,
    pub selection: Color32,
    pub ansi: [Color32; 16],
    pub milo: Skin,
    pub light: bool,
}

/// Milo's own colours.
#[derive(Clone, Copy)]
pub struct Skin {
    pub body: Color32,
    pub shade: Color32,
    pub belly: Color32,
    pub spikes: Color32,
}

/// `a` moved towards `b`: 0 is all `a`, 1 is all `b`.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let blend = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(blend(a.r(), b.r()), blend(a.g(), b.g()), blend(a.b(), b.b()))
}

/// The same colour, partly see-through. 1 is solid.
pub fn fade(color: Color32, alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), (alpha.clamp(0.0, 1.0) * 255.0) as u8)
}

fn brightness(color: Color32) -> f32 {
    (0.2126 * color.r() as f32 + 0.7152 * color.g() as f32 + 0.0722 * color.b() as f32) / 255.0
}

impl Theme {
    /// The scheme with this name, or the first one.
    /// The colour of the glass: nearly black, with a trace of the scheme's own.
    pub fn glass(&self) -> Color32 {
        if self.light { self.background } else { mix(self.background, Color32::BLACK, 0.8) }
    }

    pub fn named(name: &str) -> Self {
        let scheme = SCHEMES.iter().find(|s| s.name == name).unwrap_or(&SCHEMES[0]);
        Self::new(hex(scheme.background), hex(scheme.text), scheme.accents.map(hex), scheme.ansi.map(hex))
    }

    fn new(background: Color32, text: Color32, accents: [Color32; 3], ansi: [Color32; 16]) -> Self {
        let light = brightness(background) > 0.5;
        let (hue, chroma) = hue_of(accents[0]);
        let ink = if brightness(accents[0]) > 0.42 { hex(0x10140f) } else { Color32::WHITE };
        Self {
            background,
            text,
            muted: mix(text, background, 0.36),
            surface: mix(background, text, if light { 0.04 } else { 0.055 }),
            raised: mix(background, text, 0.13),
            line: mix(background, text, 0.2),
            accent: accents[0],
            on_accent: ink,
            third: accents[2],
            good: ansi[2],
            warn: ansi[3],
            bad: ansi[1],
            selection: mix(background, accents[0], 0.34),
            ansi,
            milo: Skin {
                body: tone(hue, (0.02 + chroma).min(0.11), 71.0),
                shade: tone(hue, (0.02 + chroma).min(0.11), 56.0),
                belly: tone(hue, (0.01 + chroma).min(0.06), 92.0),
                spikes: tone(hue_of(accents[2]).0, 0.05, if light { 62.0 } else { 78.0 }),
            },
            light,
        }
    }

    /// The same scheme with its accents, panels and Milo in the hue of `seed`.
    /// Used to match a background picture.
    pub fn tinted(&self, seed: Color32) -> Self {
        let (hue, chroma) = hue_of(seed);
        let chroma = chroma.clamp(0.05, 0.13);
        let (main, background) = if self.light { (42.0, 97.0) } else { (76.0, 7.5) };
        let accents = [tone(hue, chroma, main), tone(hue, chroma * 0.45, main), tone(hue + 1.1, chroma * 0.8, main)];
        Self::new(tone(hue, 0.013, background), tone(hue, 0.012, if self.light { 18.0 } else { 93.0 }), accents, self.ansi)
    }

    /// Turns a colour as the terminal core describes it into one we can draw.
    /// `overrides` holds colours that the running program has redefined.
    pub fn resolve(&self, color: Color, overrides: &Colors) -> Color32 {
        let index = match color {
            // "True colour": the program gave exact red, green and blue values.
            Color::Spec(rgb) => return from_rgb(rgb),
            Color::Indexed(index) => index as usize,
            Color::Named(name) => name as usize,
        };
        overrides[index].map_or_else(|| self.by_index(index), from_rgb)
    }

    /// The colour for a slot in the terminal's palette.
    pub fn by_index(&self, index: usize) -> Color32 {
        const DIM: std::ops::RangeInclusive<usize> = NamedColor::DimBlack as usize..=NamedColor::DimWhite as usize;
        match index {
            0..16 => self.ansi[index],
            // A 6 x 6 x 6 cube of colours, fixed by an old xterm convention.
            16..232 => {
                let n = index - 16;
                let level = |v: usize| if v == 0 { 0 } else { (v * 40 + 55) as u8 };
                Color32::from_rgb(level(n / 36), level(n / 6 % 6), level(n % 6))
            }
            // 24 steps of grey.
            232..256 => Color32::from_gray(((index - 232) * 10 + 8) as u8),
            i if i == NamedColor::Background as usize => self.background,
            i if i == NamedColor::Cursor as usize => self.accent,
            i if DIM.contains(&i) => self.dim(self.ansi[i - DIM.start()]),
            i if i == NamedColor::DimForeground as usize => self.dim(self.text),
            _ => self.text,
        }
    }

    /// Fades a colour towards the background.
    pub fn dim(&self, color: Color32) -> Color32 {
        mix(color, self.background, 0.4)
    }

    /// Lets the terminal threads answer programs that ask which colours are in
    /// use. Many ask in order to choose between their light and dark looks.
    pub fn publish(&self) {
        *ANSWERS.write().unwrap() = Some(self.clone());
    }
}

static ANSWERS: RwLock<Option<Theme>> = RwLock::new(None);

/// A palette colour of the current theme, from any thread.
pub fn answer(index: usize) -> Rgb {
    let color = ANSWERS.read().unwrap().as_ref().map_or(Color32::BLACK, |theme| theme.by_index(index));
    Rgb { r: color.r(), g: color.g(), b: color.b() }
}

pub fn from_rgb(rgb: Rgb) -> Color32 {
    Color32::from_rgb(rgb.r, rgb.g, rgb.b)
}

// ---- Tonal colours, in the manner of Material You. Ported from Milo's `tones.ts`. ----
//
// OKLab is a way to describe colours in which equal steps look equal to people.
// That lets us keep a hue while choosing exactly how light it should be.

fn linear(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn gamma(v: f32) -> f32 {
    if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

/// Hue (in radians) and colourfulness of a colour.
pub fn hue_of(color: Color32) -> (f32, f32) {
    let [r, g, b] = [color.r(), color.g(), color.b()].map(|v| linear(v as f32 / 255.0));
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    let a = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
    let b = 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s;
    (b.atan2(a), a.hypot(b))
}

fn oklab(lightness: f32, chroma: f32, hue: f32) -> [f32; 3] {
    let (a, b) = (chroma * hue.cos(), chroma * hue.sin());
    let l = (lightness + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m = (lightness - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s = (lightness - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ]
}

/// The colour of this hue at a chosen lightness, from 0 (black) to 100 (white).
/// Where the screen can't show it that colourful, it is as colourful as it gets.
pub fn tone(hue: f32, chroma: f32, at: f32) -> Color32 {
    let wanted = if at > 8.0 { ((at + 16.0) / 116.0).powi(3) } else { at / 903.3 };
    let find = |chroma: f32| {
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..22 {
            let middle = (low + high) / 2.0;
            let [r, g, b] = oklab(middle, chroma, hue);
            if 0.2126 * r + 0.7152 * g + 0.0722 * b < wanted { low = middle } else { high = middle }
        }
        oklab((low + high) / 2.0, chroma, hue)
    };
    let fits = |c: &[f32; 3]| c.iter().all(|v| (-0.0005..=1.0005).contains(v));
    let mut color = find(chroma);
    if !fits(&color) {
        let (mut low, mut high) = (0.0, chroma);
        for _ in 0..12 {
            let middle = (low + high) / 2.0;
            if fits(&find(middle)) { low = middle } else { high = middle }
        }
        color = find(low);
    }
    let [r, g, b] = color.map(|v| (gamma(v.clamp(0.0, 1.0)) * 255.0).round() as u8);
    Color32::from_rgb(r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colour_cube_matches_xterm() {
        let theme = Theme::named("Milo");
        assert_eq!(theme.by_index(16), Color32::from_rgb(0, 0, 0));
        assert_eq!(theme.by_index(196), Color32::from_rgb(255, 0, 0));
        assert_eq!(theme.by_index(231), Color32::from_rgb(255, 255, 255));
        assert_eq!(theme.by_index(255), Color32::from_gray(238));
    }

    #[test]
    fn programs_can_redefine_colours() {
        let theme = Theme::named("Milo");
        let mut overrides = Colors::default();
        overrides[NamedColor::Red] = Some(Rgb { r: 1, g: 2, b: 3 });
        let red = Color::Named(NamedColor::Red);
        assert_eq!(theme.resolve(red, &overrides), Color32::from_rgb(1, 2, 3));
        assert_eq!(theme.resolve(red, &Colors::default()), theme.ansi[1]);
    }

    /// WCAG contrast: 4.5 is the usual minimum for body text.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let light = |c: Color32| {
            let [r, g, b] = [c.r(), c.g(), c.b()].map(|v| linear(v as f32 / 255.0));
            0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
        };
        let (a, b) = (light(a), light(b));
        a.max(b) / a.min(b)
    }

    #[test]
    fn every_scheme_is_readable() {
        for scheme in SCHEMES {
            let plain = Theme::named(scheme.name);
            for theme in [plain.tinted(hex(0xd04a30)), plain.tinted(hex(0x3060d0)), plain] {
                assert!(contrast(theme.text, theme.surface) > 7.0, "{} text", scheme.name);
                assert!(contrast(theme.muted, theme.surface) > 3.5, "{} quiet text", scheme.name);
                assert!(contrast(theme.on_accent, theme.accent) > 4.0, "{} accent", scheme.name);
            }
        }
    }

    #[test]
    fn tones_keep_their_hue() {
        let (hue, _) = hue_of(tone(1.0, 0.08, 70.0));
        assert!((hue - 1.0).abs() < 0.05);
    }
}
