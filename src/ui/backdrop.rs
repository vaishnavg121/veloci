//! Your own picture behind the text: as it is, or turned into art pixels. There
//! is also a blurred copy, for panels on computers that can't draw real glass.

use std::path::Path;

use eframe::egui::{Color32, ColorImage, Context, Rect, TextureHandle, TextureId, TextureOptions, Vec2};

use crate::config::Backdrop;
use crate::theme::hue_of;

struct Canvas {
    size: [usize; 2],
    pixels: Vec<Color32>,
}

impl Canvas {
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

type Drawn = ([usize; 2], bool, String);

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

    /// Gets the picture ready. `size` is in points and `px` is an art pixel.
    pub fn update(&mut self, ctx: &Context, size: Vec2, px: f32, path: &str, pixelate: bool) {
        let grid = [(size.x / px).ceil().max(8.0) as usize, (size.y / px).ceil().max(8.0) as usize];
        let key = (grid, pixelate, path.to_owned());
        if self.drawn.as_ref() == Some(&key) {
            return;
        }
        self.read(path);
        let Some(picture) = self.picture.as_ref().and_then(|p| p.image.as_ref().ok()) else { return };
        let canvas = Canvas { size: grid, pixels: cover(picture, grid) };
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
        if kind != Backdrop::Picture || self.problem().is_some() {
            return None;
        }
        if !pixelate && let Some(texture) = self.picture.as_ref().and_then(|p| p.texture.as_ref()) {
            let size = texture.resolution_vec2();
            let scale = (window.width() / size.x).max(window.height() / size.y);
            return Some((texture.id(), Rect::from_center_size(window.center(), size * scale)));
        }
        self.sharp.as_ref().map(|t| (t.id(), self.whole(t, window, px)))
    }

    /// The blurred copy that shows through the glass.
    pub fn frost(&self, window: Rect, px: f32, kind: Backdrop) -> Option<(TextureId, Rect)> {
        if kind != Backdrop::Picture || self.problem().is_some() {
            return None;
        }
        self.frost.as_ref().map(|t| (t.id(), self.whole(t, window, px)))
    }

    /// The canvas may be a little larger than the window.
    fn whole(&self, texture: &TextureHandle, window: Rect, px: f32) -> Rect {
        let size = texture.resolution_vec2() * px;
        Rect::from_min_size(eframe::egui::pos2(window.left(), window.bottom() - size.y), size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blur_keeps_a_flat_colour_flat() {
        let canvas = Canvas { size: [20, 10], pixels: vec![Color32::from_rgb(10, 100, 200); 200] };
        assert!(canvas.blurred(3).iter().all(|c| *c == Color32::from_rgb(10, 100, 200)));
    }

    #[test]
    fn the_seed_is_the_main_colour() {
        let picture = image::RgbImage::from_fn(60, 60, |x, _| image::Rgb(if x < 45 { [40, 90, 220] } else { [220, 60, 40] }));
        let seed = seed_of(&picture);
        assert!(seed.b() > seed.r());
    }
}
