//! What is behind the text: Milo's pixel landscape or your own picture, drawn
//! small and blown up into art pixels, plus a blurred copy for glass panels.
//!
//! The landscape comes from Milo's `Landscape.tsx`. Here it tells how the
//! terminal is doing: commands that work build a town, a failure brings rain.

use std::path::Path;

use eframe::egui::{Color32, ColorImage, Context, Rect, TextureHandle, TextureId, TextureOptions, Vec2};

use crate::config::Backdrop;
use crate::theme::{Theme, hex, hue_of, mix};

/// How the world looks right now.
#[derive(Clone, PartialEq)]
pub struct World {
    /// Commands that worked. Each one adds a floor to the town.
    pub built: usize,
    /// Something is being built, so there's a crane.
    pub building: bool,
    pub testing: bool,
    pub rain: bool,
    /// Milo is asleep: more stars, and the fire is out.
    pub night: bool,
    /// Where the moon or the sun stands, from 0 to 1.
    pub way: f32,
    /// How much of the moon is lit.
    pub lit: f32,
}

/// Rows of ground under Milo's feet.
pub const GROUND: i32 = 5;
const FLOORS: usize = 3;
const FLOOR: i32 = 6;

struct Canvas {
    size: [usize; 2],
    pixels: Vec<Color32>,
}

impl Canvas {
    fn new(size: [usize; 2]) -> Self {
        Self { size, pixels: vec![Color32::TRANSPARENT; size[0] * size[1]] }
    }

    fn fill(&mut self, color: Color32, x: i32, y: i32, w: i32, h: i32) {
        self.blend(color, 1.0, x, y, w, h);
    }

    fn blend(&mut self, color: Color32, alpha: f32, x: i32, y: i32, w: i32, h: i32) {
        let [width, height] = self.size.map(|v| v as i32);
        for row in y.max(0)..(y + h).min(height) {
            for column in x.max(0)..(x + w).min(width) {
                let pixel = &mut self.pixels[(row * width + column) as usize];
                *pixel = if alpha >= 1.0 { color } else { mix(*pixel, color, alpha) };
            }
        }
    }

    /// Averages each pixel with its neighbours, twice. That is close to the
    /// smooth blur of frosted glass, and cheap at this size.
    fn blurred(&self, reach: usize) -> Vec<Color32> {
        let [width, height] = self.size;
        let mut from: Vec<[u32; 3]> = self.pixels.iter().map(|c| [c.r() as u32, c.g() as u32, c.b() as u32]).collect();
        let mut to = from.clone();
        let pass = |from: &[[u32; 3]], to: &mut [[u32; 3]], lines: usize, length: usize, step: usize, jump: usize| {
            for line in 0..lines {
                let at = |i: isize| line * jump + i.clamp(0, length as isize - 1) as usize * step;
                let reach = reach as isize;
                let mut sum = [0u32; 3];
                for i in -reach..=reach {
                    (0..3).for_each(|k| sum[k] += from[at(i)][k]);
                }
                for i in 0..length as isize {
                    to[at(i)] = sum.map(|v| v / (2 * reach as u32 + 1));
                    (0..3).for_each(|k| sum[k] = sum[k] + from[at(i + reach + 1)][k] - from[at(i - reach)][k]);
                }
            }
        };
        for _ in 0..2 {
            pass(&from, &mut to, height, width, 1, width);
            pass(&to, &mut from, width, height, width, 1);
        }
        from.iter().map(|[r, g, b]| Color32::from_rgb(*r as u8, *g as u8, *b as u8)).collect()
    }
}

/// The same scattered number for the same `i`, from 0 to `n`.
fn strewn(i: i32, n: i32) -> i32 {
    let v = (i as f32 * 127.1 + 3.7).sin() * 43_758.547;
    ((v - v.floor()) * n.max(1) as f32) as i32
}

fn landscape(c: &mut Canvas, world: &World, theme: &Theme, beat: i32) {
    let [w, h] = c.size.map(|v| v as i32);
    let ground = h - GROUND;
    let day = theme.light;
    let body = theme.milo.body;
    let base = |percent: f32| mix(theme.background, body, percent / 100.0);
    let (far, middle, near) = if day { (11.0, 19.0, 32.0) } else { (9.0, 18.0, 33.0) };
    let (far, middle, near) = (base(far), base(middle), base(near));
    let grass = base(if day { 40.0 } else { 46.0 });
    let edge = base(58.0);
    let gold = hex(0xf0bd4a);

    // The sky, a little lighter towards the horizon.
    for y in 0..h {
        let t = (y as f32 / ground.max(1) as f32 * 12.0).floor() / 12.0;
        let sky = if day {
            mix(theme.background, theme.third, 0.34 - t * 0.24)
        } else {
            mix(theme.background, mix(theme.third, hex(0x5a6ad0), 0.45), 0.1 + t * 0.34)
        };
        c.fill(sky, 0, y, w, 1);
    }
    if !world.rain {
        let glow = if day { hex(0xf2a48f) } else { hex(0xe98f5a) };
        for i in 0..6 {
            c.blend(glow, 0.04 + i as f32 * 0.035, 0, ground - 92 + i * 10, w, 10);
        }
    }

    let stars = if day {
        0
    } else if world.rain {
        8
    } else if world.night {
        90
    } else {
        45
    };
    for i in 0..stars {
        // Each star goes out for a moment now and then.
        if (beat + i * 7) % 60 > 4 {
            c.fill(mix(theme.background, theme.muted, 0.75), strewn(i, w), 2 + strewn(i + 500, h * 2 / 3), 1, 1);
        }
    }
    if !world.rain {
        let light = if day { gold } else { mix(theme.milo.belly, theme.background, 0.3) };
        // In the right half, where there is seldom any text.
        let mx = (w as f32 * (0.55 + 0.38 * world.way)) as i32;
        let my = 44 - ((std::f32::consts::PI * (0.2 + world.way * 0.6)).sin() * 14.0) as i32;
        // The dark part of the moon slides in as you scroll back through the output.
        let slide = 6.0 + world.lit * 16.0;
        for (reach, alpha) in [(26, 0.05), (19, 0.07), (13, 0.1)] {
            disc(c, light, alpha, mx, my, reach);
        }
        for y in -9..10 {
            for x in -9..10 {
                let shadow = (x as f32 + slide * 0.95).powi(2) + (y as f32 - slide * 0.4).powi(2) < 90.0;
                if x * x + y * y < 84 && (day || !shadow) {
                    c.fill(light, mx + x, my + y, 1, 1);
                }
            }
        }
    }
    let cloud = if day { Color32::WHITE } else { base(15.0) };
    for i in 0..if world.rain { 7 } else { 3 } {
        let x = (i * 71 + 20 + (beat as f32 * (0.05 + i as f32 * 0.02)) as i32) % (w + 40) - 30;
        let y = 14 + (i * 17) % 30;
        c.fill(cloud, x + 4, y - 3, 11, 3);
        c.fill(cloud, x, y, 22, 4);
    }

    for x in 0..w {
        let wave = |length: f32, shift: f32, tall: f32| ((x as f32 / length + shift).sin() * tall) as i32;
        c.fill(far, x, ground - 46 - wave(29.0, 0.0, 9.0), 1, 60);
        c.fill(middle, x, ground - 24 - wave(37.0, 2.0, 6.0), 1, 40);
    }
    for i in 0..w / 26 + 1 {
        let x = i * 26 + 1 + strewn(i + 90, 8);
        let tall = 11 + (i * 7) % 8;
        for r in 0..tall {
            let wide = 1 + 2 * (((r % 6) as f32 + r as f32 / 3.0) / 1.6) as i32;
            c.fill(near, x - wide / 2, ground - 4 - tall + r, wide, 1);
        }
        c.fill(hex(0x8d6244), x - 1, ground - 4, 2, 4);
    }
    town(c, world, theme, ground, beat);
    if world.testing {
        lab(c, 12, ground, beat);
    } else if !world.rain {
        camp(c, 12, ground, beat, !world.night);
    }

    for i in 0..w / 23 + 1 {
        let flower = [theme.milo.spikes, gold, hex(0xf2a48f)][i as usize % 3];
        c.fill(flower, i * 23 + 6, ground - 2, 2, 2);
    }
    c.fill(grass, 0, ground, w, 2);
    c.fill(edge, 0, ground + 2, w, 1);
    c.fill(near, 0, ground + 3, w, h);
    for i in 0..w / 5 {
        c.fill(grass, strewn(i, w), ground + 3 + strewn(i + 300, GROUND - 3), 2, 1);
    }
    if world.rain {
        let drop = if day { hex(0x8fb4cf) } else { hex(0x58758a) };
        for i in 0..w / 3 {
            c.blend(drop, 0.6, (i * 37 + beat) % w, (i * 23 + beat * 5) % ground.max(1), 1, 3);
        }
    }
}

/// One floor for each command that worked, three to a house.
fn town(c: &mut Canvas, world: &World, theme: &Theme, ground: i32, beat: i32) {
    let day = theme.light;
    let (wall, wall2) = if day { (hex(0xead9bd), hex(0xdcc7a5)) } else { (hex(0x8a7a63), hex(0x7a6b56)) };
    let dim = if day { hex(0xa9b7bd) } else { hex(0x3b4a4d) };
    let wood = hex(0xa5764c);
    let room = ((c.size[0] as i32 - 60) / 36).max(1) as usize;
    let houses = (world.built / FLOORS + 1).min(room);
    // When the street is full, the oldest houses move out of view.
    let first = (world.built / FLOORS + 1).saturating_sub(room);
    for slot in 0..houses {
        let number = first + slot;
        let x = 60 + slot as i32 * 36;
        let floors = world.built.saturating_sub(number * FLOORS).min(FLOORS);
        for i in 0..floors as i32 {
            let y = ground - (i + 1) * FLOOR;
            c.fill(if i % 2 == 1 { wall } else { wall2 }, x, y, 24, FLOOR);
            for k in 0..3 {
                let on = (i * 3 + k + number as i32 * 5 + (beat >> 5)) % 5 < 3;
                c.fill(if on { hex(0xf6cf6a) } else { dim }, x + 3 + k * 7, y + 2, 4, 3);
            }
        }
        if floors > 0 {
            c.fill(hex(0x7b5236), x + 10, ground - 5, 4, 5);
        }
        let top = ground - floors as i32 * FLOOR;
        if floors == FLOORS {
            let roof = [hex(0xc9605a), hex(0x79b7df), hex(0x9a7be0), hex(0x6fbf8b)][number % 4];
            for r in 0..6 {
                c.fill(mix(roof, theme.background, if day { 0.0 } else { 0.2 }), x - 2 + r * 2, top - 1 - r, 28 - r * 4, 1);
            }
        } else if world.building && slot + 1 == houses {
            // A crane puts the next floor on.
            let rows = 1 + (beat / 4) % FLOOR;
            c.fill(wall2, x, top - rows, 24, rows);
            c.fill(wood, x - 2, top - FLOOR, 28, 1);
            let high = ground - FLOORS as i32 * FLOOR - 12;
            c.fill(hex(0xe0a83c), x + 29, high, 2, ground - high);
            c.fill(hex(0xe0a83c), x + 4, high, 32, 2);
            let drop = 4 + (beat >> 1) % 8;
            c.fill(theme.muted, x + 12, high + 2, 1, drop);
            c.fill(hex(0xc9605a), x + 10, high + 2 + drop, 5, 3);
        }
    }
}

/// A soft round light, as rows of pixels.
fn disc(c: &mut Canvas, color: Color32, alpha: f32, x: i32, y: i32, reach: i32) {
    for row in -reach..=reach {
        let half = ((reach * reach - row * row) as f32).sqrt() as i32;
        c.blend(color, alpha, x - half, y + row, 2 * half + 1, 1);
    }
}

/// Two logs to sit on, and a fire between them.
fn camp(c: &mut Canvas, x: i32, ground: i32, beat: i32, burning: bool) {
    let f = (beat % 6) >> 1;
    for (log, end) in [(x, x), (x + 28, x + 35)] {
        c.fill(hex(0x7b5236), log, ground - 4, 9, 4);
        c.fill(hex(0xa5764c), end, ground - 4, 2, 4);
    }
    c.fill(hex(0x8d6244), x + 13, ground - 2, 11, 2);
    if !burning {
        return;
    }
    let gold = hex(0xf0bd4a);
    for (reach, alpha) in [(17 + f, 0.07), (12 + f, 0.09), (8 + f, 0.12)] {
        disc(c, gold, alpha, x + 18, ground - 6, reach);
    }
    c.fill(hex(0xe0635c), x + 14, ground - 7 - f, 9, 5 + f);
    c.fill(gold, x + 15 + f % 2, ground - 10 + f, 6, 7 - f);
    c.fill(hex(0xf6e3a1), x + 17, ground - 5, 3, 3);
    for i in 0..3 {
        c.fill(gold, x + 14 + (i * 5 + beat) % 9, ground - 14 - (beat + i * 6) % 16, 1, 1);
    }
}

/// A bench with bubbling flasks.
fn lab(c: &mut Canvas, x: i32, ground: i32, beat: i32) {
    let wood = hex(0xa5764c);
    c.fill(wood, x, ground - 10, 36, 2);
    c.fill(wood, x + 2, ground - 8, 2, 8);
    c.fill(wood, x + 32, ground - 8, 2, 8);
    for (i, color) in [0xe0635c, 0x79b7df, 0x9a7be0].map(hex).into_iter().enumerate() {
        let i = i as i32;
        let fx = x + 3 + i * 11;
        c.fill(hex(0xcfe9f5), fx + 3, ground - 19, 3, 4);
        c.fill(hex(0xcfe9f5), fx, ground - 15, 9, 5);
        c.fill(color, fx + 1, ground - 13, 7, 3);
        c.fill(color, fx + 3 + (beat + i) % 3, ground - 21 - (beat + i * 4) % 9, 1, 1);
    }
}

/// Your own background picture.
struct Picture {
    path: String,
    /// Small enough to handle quickly, or why it can't be shown.
    image: Result<image::RgbImage, String>,
    seed: Color32,
    texture: Option<TextureHandle>,
}

impl Picture {
    fn load(path: &str) -> Self {
        let image = open_picture(Path::new(path));
        let seed = image.as_ref().map_or(Color32::GRAY, seed_of);
        Self { path: path.to_owned(), image, seed, texture: None }
    }
}

fn open_picture(path: &Path) -> Result<image::RgbImage, String> {
    let picture = image::ImageReader::open(path)
        .and_then(|reader| reader.with_guessed_format())
        .map_err(|error| format!("can't be opened: {error}"))?
        .decode()
        .map_err(|error| format!("can't be read: {error}"))?;
    Ok(picture.thumbnail(1920, 1920).into_rgb8())
}

/// The colour that stands for a picture: the hue that covers most of it,
/// counting colourful parts more than grey ones.
pub fn seed_of(picture: &image::RgbImage) -> Color32 {
    let mut hues = [0.0_f32; 24];
    let mut best = [(0.0, Color32::GRAY); 24];
    let step = ((picture.width() * picture.height()) / 6000).max(1) as usize;
    for pixel in picture.pixels().step_by(step) {
        let color = Color32::from_rgb(pixel[0], pixel[1], pixel[2]);
        let (hue, chroma) = hue_of(color);
        let bucket = ((hue / std::f32::consts::TAU).rem_euclid(1.0) * 24.0) as usize % 24;
        hues[bucket] += chroma;
        if chroma > best[bucket].0 {
            best[bucket] = (chroma, color);
        }
    }
    // Neighbouring hues belong together.
    let weight = |i: usize| hues[i] + 0.5 * (hues[(i + 1) % 24] + hues[(i + 23) % 24]);
    let top = (0..24).max_by(|a, b| weight(*a).total_cmp(&weight(*b))).unwrap_or(0);
    best[top].1
}

/// Scales a picture to cover the canvas and cuts off what sticks out.
fn cover(picture: &image::RgbImage, [w, h]: [usize; 2]) -> Vec<Color32> {
    let (pw, ph) = (picture.width() as f32, picture.height() as f32);
    let scale = (pw / w as f32).min(ph / h as f32);
    let (left, top) = ((pw - w as f32 * scale) / 2.0, (ph - h as f32 * scale) / 2.0);
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            // The average of a few points, so that detail doesn't turn to noise.
            let mut sum = [0u32; 3];
            for k in 0..9 {
                let px = left + (x as f32 + (k % 3) as f32 / 3.0 + 0.17) * scale;
                let py = top + (y as f32 + (k / 3) as f32 / 3.0 + 0.17) * scale;
                let pixel = picture.get_pixel((px as u32).min(picture.width() - 1), (py as u32).min(picture.height() - 1));
                (0..3).for_each(|i| sum[i] += pixel[i] as u32);
            }
            let [r, g, b] = sum.map(|v| (v / 9) as u8);
            out.push(Color32::from_rgb(r, g, b));
        }
    }
    out
}

type Drawn = (World, i32, [usize; 2], Color32, Color32, Backdrop, bool, String);

#[derive(Default)]
pub struct Scenery {
    picture: Option<Picture>,
    sharp: Option<TextureHandle>,
    frost: Option<TextureHandle>,
    /// What the textures show, to know when they are out of date.
    drawn: Option<Drawn>,
}

impl Scenery {
    /// The main colour of the chosen picture, for matching the theme to it.
    pub fn seed(&mut self, path: &str) -> Option<Color32> {
        self.read(path);
        self.picture.as_ref().filter(|p| p.image.is_ok()).map(|p| p.seed)
    }

    /// Why the picture can't be shown, if it can't.
    pub fn problem(&self) -> Option<&str> {
        self.picture.as_ref()?.image.as_ref().err().map(String::as_str)
    }

    fn read(&mut self, path: &str) {
        if self.picture.as_ref().is_none_or(|p| p.path != path) {
            self.picture = Some(Picture::load(path));
        }
    }

    /// Redraws what has changed. `size` is in points and `px` is an art pixel.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        ctx: &Context,
        size: Vec2,
        px: f32,
        kind: Backdrop,
        path: &str,
        pixelate: bool,
        world: World,
        theme: &Theme,
        beat: i32,
    ) {
        if kind == Backdrop::Plain {
            return;
        }
        let grid = [(size.x / px).ceil().max(8.0) as usize, (size.y / px).ceil().max(8.0) as usize];
        // Only the landscape moves.
        let beat = if kind == Backdrop::Landscape { beat } else { 0 };
        let world = if kind == Backdrop::Landscape {
            world
        } else {
            World { way: 0.0, lit: 0.0, built: 0, building: false, testing: false, rain: false, night: false }
        };
        let key = (world, beat, grid, theme.background, theme.accent, kind, pixelate, path.to_owned());
        if self.drawn.as_ref() == Some(&key) {
            return;
        }
        let mut canvas = Canvas::new(grid);
        if kind == Backdrop::Picture {
            self.read(path);
        }
        let picture = self.picture.as_ref().and_then(|p| p.image.as_ref().ok()).filter(|_| kind == Backdrop::Picture);
        match picture {
            Some(picture) => canvas.pixels = cover(picture, grid),
            None => landscape(&mut canvas, &key.0, theme, beat),
        }
        let set = |slot: &mut Option<TextureHandle>, name: &str, pixels: Vec<Color32>, options| {
            let image = ColorImage::new(grid, pixels);
            match slot {
                Some(texture) => texture.set(image, options),
                None => *slot = Some(ctx.load_texture(name, image, options)),
            }
        };
        set(&mut self.frost, "frost", canvas.blurred(3), TextureOptions::LINEAR);
        set(&mut self.sharp, "backdrop", canvas.pixels, TextureOptions::NEAREST);
        if let Some(Picture { image: Ok(image), texture, .. }) = &mut self.picture
            && !pixelate
            && texture.is_none()
        {
            let size = [image.width() as usize, image.height() as usize];
            *texture = Some(ctx.load_texture("picture", ColorImage::from_rgb(size, image.as_raw()), TextureOptions::LINEAR));
        }
        self.drawn = Some(key);
    }

    /// The backdrop itself: the texture, and which part of it to show where.
    pub fn sharp(&self, window: Rect, px: f32, kind: Backdrop, pixelate: bool) -> Option<(TextureId, Rect)> {
        if kind == Backdrop::Plain {
            return None;
        }
        if kind == Backdrop::Picture
            && !pixelate
            && let Some(texture) = self.picture.as_ref().and_then(|p| p.texture.as_ref())
        {
            let size = texture.resolution_vec2();
            let scale = (window.width() / size.x).max(window.height() / size.y);
            return Some((texture.id(), Rect::from_center_size(window.center(), size * scale)));
        }
        self.sharp.as_ref().map(|t| (t.id(), self.whole(t, window, px)))
    }

    /// The blurred copy that shows through the glass.
    pub fn frost(&self, window: Rect, px: f32, kind: Backdrop) -> Option<(TextureId, Rect)> {
        if kind == Backdrop::Plain {
            return None;
        }
        self.frost.as_ref().map(|t| (t.id(), self.whole(t, window, px)))
    }

    /// The canvas may be a little larger than the window. Its lower left corner
    /// is the fixed point, so that the ground stays put.
    fn whole(&self, texture: &TextureHandle, window: Rect, px: f32) -> Rect {
        let size = texture.resolution_vec2() * px;
        Rect::from_min_size(eframe::egui::pos2(window.left(), window.bottom() - size.y), size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> World {
        World { built: 4, building: true, testing: false, rain: false, night: false, way: 0.5, lit: 1.0 }
    }

    #[test]
    fn the_landscape_fills_every_pixel() {
        for name in ["Milo", "One Half Light"] {
            for world in [world(), World { rain: true, testing: true, built: 500, ..world() }] {
                for size in [[8, 8], [400, 200]] {
                    let mut canvas = Canvas::new(size);
                    landscape(&mut canvas, &world, &Theme::named(name), 1234);
                    assert!(canvas.pixels.iter().all(|c| c.a() == 255));
                }
            }
        }
    }

    #[test]
    fn blur_keeps_a_flat_colour_flat() {
        let mut canvas = Canvas::new([20, 10]);
        canvas.fill(Color32::from_rgb(10, 100, 200), 0, 0, 20, 10);
        assert!(canvas.blurred(3).iter().all(|c| *c == Color32::from_rgb(10, 100, 200)));
    }

    #[test]
    fn the_seed_is_the_main_colour() {
        let picture = image::RgbImage::from_fn(60, 60, |x, _| image::Rgb(if x < 45 { [40, 90, 220] } else { [220, 60, 40] }));
        let seed = seed_of(&picture);
        assert!(seed.b() > seed.r());
    }
}
