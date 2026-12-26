//! Real glass: a small program for the graphics card (a "shader") that bends and
//! blurs whatever is already on screen behind a panel.
//!
//! For each panel, it copies that part of the picture into a texture and draws
//! it again pixel by pixel:
//!
//! 1. In the middle it averages many points around each pixel: frosted glass.
//! 2. Near the edge, where glass is rounded, it looks up a point further in
//!    instead, as light bends there. Red, green and blue bend by slightly
//!    different amounts, which gives the faint colour fringes of thick glass.
//! 3. Edges that face the light shine. The light follows the mouse, and the edge
//!    has the faint rainbow of a soap bubble.
//! 4. A click sends a ripple through it, a band of light sweeps over it when
//!    something goes well, and raindrops sit on it after a command failed.
//!
//! On a computer that can't run the shader, panels fall back to a plain tint.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use eframe::egui::{AsIdSalt, Color32, Id, PaintCallback, Pos2, Rect, Shape, vec2};
use eframe::egui_glow::{CallbackFn, ShaderVersion};
use eframe::glow::{self, HasContext};

use super::pixel::Kit;
use crate::theme::{fade, mix};

/// How long a ripple lasts, and how long the band of light takes, in seconds.
pub const RIPPLE: f32 = 0.9;
pub const SWEEP: f32 = 1.1;
const RIPPLES: usize = 3;

/// What a piece of glass is for. That decides how thick and how clear it is.
#[derive(Clone, Copy, PartialEq)]
pub enum Sort {
    /// The window itself.
    Frame,
    /// A panel with text that opens on top.
    Sheet,
    /// A part of the bar.
    Bar,
    /// Milo's words, tips and the like.
    Bubble,
    /// Slides over other glass to mark something.
    Lens,
    /// A part of a panel.
    Card,
    /// A button in some colour. The number says how much colour, from 0 to 1.
    Gel(Color32, f32),
    /// The round part that you move on a switch.
    Bead,
    /// A hollow, for what you type and for what fills up.
    Well,
    /// A split pane, and whether it has the keyboard.
    Pane(bool),
}

/// What all glass in the window has in common right now.
#[derive(Clone, Default)]
pub struct Room {
    pub glass: Glass,
    pub light: Pos2,
    /// Where you clicked, and how many seconds ago.
    pub ripples: Vec<(Pos2, f32)>,
    /// How far the band of light has come, from 0 to 1.
    pub sweep: Option<f32>,
    /// The same, for the panel that is just opening.
    pub opening: Option<f32>,
    /// Raindrops, from 0 (dry) to 1.
    pub wet: f32,
    pub time: f32,
    /// No movement.
    pub still: bool,
}

/// Where a marker is while it slides: its front end runs ahead of its back end.
#[derive(Clone, Copy)]
struct Slide {
    front: Rect,
    back: Rect,
    seen: f64,
}

impl Kit<'_> {
    /// A piece of glass, as a shape. `on` fades it in, from 0 to 1.
    pub fn slab(&self, id: impl AsIdSalt, rect: Rect, round: usize, sort: Sort, on: f32) -> Shape {
        let (t, room) = (self.theme, &self.room);
        let rect = self.pen.snap(rect);
        if on <= 0.01 || rect.width() < 1.0 || rect.height() < 1.0 {
            return Shape::Noop;
        }
        let white = if t.light { Color32::WHITE } else { mix(Color32::WHITE, t.accent, 0.12) };
        let base = Slab {
            rect,
            round,
            px: self.pen.px,
            tint: t.surface,
            cover: 0.5,
            blur: 18.0,
            bevel: 16.0,
            bend: 22.0,
            shine: white,
            gleam: 1.0,
            film: 0.5,
            gloss: 0.0,
            light: room.light,
            ripples: room.ripples.clone(),
            sweep: room.sweep,
            wet: 0.0,
            time: room.time,
        };
        let (slab, shadow) = match sort {
            Sort::Frame => {
                (Slab { tint: t.background, cover: 0.0, blur: 0.0, bevel: 12.0, bend: 12.0, gleam: 0.6, film: 0.8, ..base }, 0.0)
            }
            // Holds text over text, so it needs more frost and more tint.
            Sort::Sheet => (
                Slab {
                    tint: t.background,
                    cover: if t.light { 0.6 } else { 0.42 },
                    blur: 30.0,
                    bevel: 24.0,
                    bend: 40.0,
                    film: 1.0,
                    sweep: room.opening,
                    ..base
                },
                0.1,
            ),
            Sort::Bar => (Slab { cover: 0.24, wet: room.wet, film: 0.8, ..base }, 0.055),
            Sort::Bubble => {
                (Slab { tint: t.background, cover: 0.45, blur: 12.0, bevel: 10.0, bend: 14.0, wet: room.wet * 0.6, ..base }, 0.05)
            }
            Sort::Lens => {
                (Slab { tint: t.text, cover: 0.09, blur: 0.0, bevel: 12.0, bend: 14.0, gleam: 1.15, gloss: 0.5, ..base }, 0.0)
            }
            Sort::Card => {
                (Slab { tint: t.text, cover: 0.05, blur: 0.0, bevel: 12.0, bend: 12.0, gleam: 0.6, sweep: None, ..base }, 0.0)
            }
            Sort::Gel(color, cover) => (
                Slab {
                    tint: color,
                    cover,
                    blur: 0.0,
                    bevel: 9.0,
                    bend: 9.0,
                    shine: mix(white, color, 0.2),
                    gleam: 1.0,
                    gloss: 1.0,
                    film: 0.2,
                    sweep: None,
                    ..base
                },
                0.0,
            ),
            Sort::Bead => (
                Slab { tint: Color32::WHITE, cover: 0.5, blur: 0.0, bevel: 8.0, bend: 10.0, gleam: 1.7, gloss: 1.0, ..base },
                0.03,
            ),
            Sort::Well => (
                Slab {
                    tint: if t.light { t.raised } else { mix(t.background, Color32::BLACK, 0.4) },
                    cover: if t.light { 0.6 } else { 0.38 },
                    blur: 0.0,
                    bevel: 6.0,
                    bend: 5.0,
                    gleam: 0.55,
                    film: 0.2,
                    sweep: None,
                    ..base
                },
                0.0,
            ),
            Sort::Pane(marked) => {
                let shine = if marked { mix(t.accent, Color32::WHITE, 0.15) } else { base.shine };
                let gleam = if marked { 1.5 } else { 0.7 };
                (Slab { tint: t.background, cover: 0.1, blur: 0.0, shine, gleam, bend: 20.0, ..base }, 0.03)
            }
        };
        if !room.glass.works() {
            return self.plain(rect, round, sort, on);
        }
        let slab = Slab { cover: slab.cover * on, blur: slab.blur * on, bend: slab.bend * on, gleam: slab.gleam * on, ..slab };
        let mut shapes = Vec::new();
        if shadow > 0.0 {
            shapes.push(self.pen.shadow(rect, round, shadow * on));
        }
        shapes.push(room.glass.shape(self.ui.scope_id().with(id), slab));
        Shape::Vec(shapes)
    }

    /// The same without the graphics card: a tint and a line around it.
    fn plain(&self, rect: Rect, round: usize, sort: Sort, on: f32) -> Shape {
        let t = self.theme;
        let (fill, line) = match sort {
            Sort::Frame => return Shape::Noop,
            Sort::Sheet => (fade(t.surface, 0.96), 0.16),
            Sort::Bar | Sort::Bubble => (fade(t.surface, 0.85), 0.14),
            Sort::Lens => (fade(t.text, 0.1), 0.0),
            Sort::Card => (fade(t.text, 0.06), 0.0),
            Sort::Gel(color, cover) => (fade(color, cover), 0.0),
            Sort::Bead => (t.text, 0.0),
            Sort::Well => (t.raised, 0.0),
            Sort::Pane(_) => (fade(t.background, 0.25), 0.14),
        };
        let edge = if sort == Sort::Pane(true) { t.accent } else { fade(t.text, line) };
        Shape::Vec(vec![self.pen.filled(rect, round, fade(fill, on)), self.pen.outlined(rect, round, fade(edge, on))])
    }

    pub fn glass(&self, id: impl AsIdSalt, rect: Rect, round: usize, sort: Sort) {
        self.pen.painter.add(self.slab(id, rect, round, sort, 1.0));
    }

    /// Glass that flows to wherever it is wanted, like a drop of water, and
    /// fades out when it isn't wanted anywhere.
    pub fn drop(&self, id: impl AsIdSalt + Copy, to: Option<Rect>, round: usize, sort: Sort) -> Shape {
        let on = self.ease((id, "drop"), to.is_some());
        let key = self.ui.scope_id().with((id, "slide"));
        let ctx = self.ui.ctx();
        let (now, seconds) = ctx.input(|input| (input.time, input.stable_dt.min(0.05)));
        let old = ctx.data(|data| data.get_temp::<Slide>(key)).filter(|old| now - old.seen < 0.3);
        let Some(goal) = to.or(old.map(|old| old.front)) else { return Shape::Noop };
        let mut slide = match old {
            Some(old) if on > 0.05 && !self.room.still => old,
            _ => Slide { front: goal, back: goal, seen: now },
        };
        let near = |from: Rect, speed: f32| {
            let part = 1.0 - (-seconds * speed).exp();
            Rect::from_min_max(from.min + (goal.min - from.min) * part, from.max + (goal.max - from.max) * part)
        };
        (slide.front, slide.back) = (near(slide.front, 34.0), near(slide.back, 15.0));
        let off = |rect: Rect| (rect.min - goal.min).length() + (rect.max - goal.max).length();
        if off(slide.back) < 0.5 {
            (slide.front, slide.back) = (goal, goal);
        } else {
            ctx.request_repaint();
        }
        slide.seen = now;
        ctx.data_mut(|data| data.insert_temp(key, slide));
        // Stretched, it gets thinner, because water doesn't grow.
        let whole = slide.front.union(slide.back);
        let thinner = (vec2(whole.height() - goal.height(), whole.width() - goal.width()) * 0.06).min(goal.size() * 0.16);
        self.slab((id, "glass"), whole.shrink2(thinner.max(vec2(0.0, 0.0))), round, sort, on)
    }
}

/// One piece of glass. Sizes are in points.
#[derive(Clone)]
pub struct Slab {
    pub rect: Rect,
    /// Corner size in art pixels, and the size of one.
    pub round: usize,
    pub px: f32,
    pub tint: Color32,
    /// How much of the tint covers what is behind, from 0 to 1.
    pub cover: f32,
    pub blur: f32,
    /// Width of the rounded edge, and how far it bends the light.
    pub bevel: f32,
    pub bend: f32,
    pub shine: Color32,
    pub gleam: f32,
    /// The rainbow at the edge, and the bright upper half that jelly has.
    pub film: f32,
    pub gloss: f32,
    pub light: Pos2,
    pub ripples: Vec<(Pos2, f32)>,
    pub sweep: Option<f32>,
    pub wet: f32,
    pub time: f32,
}

/// The shader, once it is ready, and one texture for each panel.
struct Renderer {
    program: glow::Program,
    vertices: glow::VertexArray,
    copies: HashMap<Id, Behind>,
    /// Counts panels, to tell which copies are out of use.
    count: u64,
}

/// A copy of what is behind a panel.
struct Behind {
    texture: glow::Texture,
    size: [i32; 2],
    used: u64,
}

#[derive(Default)]
struct Shared {
    renderer: Mutex<Option<Renderer>>,
    broken: AtomicBool,
}

#[derive(Clone, Default)]
pub struct Glass(Arc<Shared>);

impl Glass {
    pub fn works(&self) -> bool {
        !self.0.broken.load(Ordering::Relaxed)
    }

    /// A shape that turns into glass when its turn to be painted comes.
    pub fn shape(&self, id: Id, slab: Slab) -> Shape {
        let (shared, rect) = (self.0.clone(), slab.rect);
        let paint = CallbackFn::new(move |info, painter| {
            if shared.broken.load(Ordering::Relaxed) {
                return;
            }
            let gl = painter.gl();
            let mut renderer = shared.renderer.lock().unwrap();
            if renderer.is_none() {
                match Renderer::new(gl) {
                    Ok(ready) => *renderer = Some(ready),
                    Err(problem) => {
                        eprintln!("No glass on this computer: {problem}");
                        shared.broken.store(true, Ordering::Relaxed);
                        return;
                    }
                }
            }
            if let Some(renderer) = renderer.as_mut() {
                let [width, height] = info.screen_size_px.map(|v| v as i32);
                renderer.paint(gl, id, &slab, info.pixels_per_point, [width, height]);
            }
        });
        Shape::Callback(PaintCallback { rect, callback: Arc::new(paint) })
    }
}

impl Renderer {
    fn new(gl: &glow::Context) -> Result<Self, String> {
        let version = ShaderVersion::get(gl);
        if !version.is_new_shader_interface() {
            return Err("its graphics driver is too old".into());
        }
        // `unsafe` because these calls go straight to the graphics driver, which
        // Rust can't check. All of them are on the thread that owns the window.
        unsafe {
            let program = gl.create_program()?;
            for (kind, source) in [(glow::VERTEX_SHADER, VERTEX), (glow::FRAGMENT_SHADER, FRAGMENT)] {
                let shader = gl.create_shader(kind)?;
                gl.shader_source(shader, &format!("{}{PRECISION}{source}", version.version_declaration()));
                gl.compile_shader(shader);
                if !gl.get_shader_compile_status(shader) {
                    return Err(gl.get_shader_info_log(shader));
                }
                gl.attach_shader(program, shader);
                // Goes away together with the program.
                gl.delete_shader(shader);
            }
            gl.link_program(program);
            if !gl.get_program_link_status(program) {
                return Err(gl.get_program_info_log(program));
            }
            Ok(Self { program, vertices: gl.create_vertex_array()?, copies: HashMap::new(), count: 0 })
        }
    }

    fn paint(&mut self, gl: &glow::Context, id: Id, slab: &Slab, scale: f32, [width, height]: [i32; 2]) {
        // Screen pixels, counted from the lower left as the graphics card does.
        let on = |v: f32| (v * scale).round() as i32;
        let (left, right) = (on(slab.rect.left()), on(slab.rect.right()));
        let (bottom, top) = (height - on(slab.rect.bottom()), height - on(slab.rect.top()));
        let size = [right - left, top - bottom];
        // The blur also needs what is just outside.
        let more = on(slab.blur + slab.bend) + 2;
        let from = [(left - more).clamp(0, width), (bottom - more).clamp(0, height)];
        let region = [(right + more).clamp(0, width) - from[0], (top + more).clamp(0, height) - from[1]];
        if size.iter().chain(&region).any(|v| *v <= 0) {
            return;
        }
        unsafe {
            gl.active_texture(glow::TEXTURE0);
            let (texture, copied) = match self.copies.get(&id) {
                Some(copy) => (copy.texture, copy.size),
                None => {
                    let Ok(texture) = gl.create_texture() else { return };
                    gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                    for (name, value) in [
                        (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                        (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
                        (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                        (glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR),
                    ] {
                        gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
                    }
                    (texture, [0, 0])
                }
            };
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            if copied == region {
                gl.copy_tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, from[0], from[1], region[0], region[1]);
            } else {
                gl.copy_tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA, from[0], from[1], region[0], region[1], 0);
            }
            self.count += 1;
            self.copies.insert(id, Behind { texture, size: region, used: self.count });
            if self.count.is_multiple_of(512) {
                let long_ago = self.count.saturating_sub(2048);
                self.copies.retain(|_, copy| {
                    if copy.used < long_ago {
                        gl.delete_texture(copy.texture);
                    }
                    copy.used >= long_ago
                });
            }
            // Half, quarter, eighth size and so on. Blurring those is cheap.
            gl.generate_mipmap(glow::TEXTURE_2D);

            gl.use_program(Some(self.program));
            let place = |name: &str| gl.get_uniform_location(self.program, name);
            let one = |name: &str, v: f32| gl.uniform_1_f32(place(name).as_ref(), v);
            let two = |name: &str, x: f32, y: f32| gl.uniform_2_f32(place(name).as_ref(), x, y);
            let four = |name: &str, c: Color32, a: f32| {
                let [r, g, b] = [c.r(), c.g(), c.b()].map(|v| v as f32 / 255.0);
                gl.uniform_4_f32(place(name).as_ref(), r, g, b, a);
            };
            gl.uniform_1_i32(place("u_behind").as_ref(), 0);
            two("u_size", size[0] as f32, size[1] as f32);
            two("u_from", (left - from[0]) as f32, (bottom - from[1]) as f32);
            two("u_region", region[0] as f32, region[1] as f32);
            let px = (slab.px * scale).round().max(1.0);
            one("u_px", px);
            one("u_round", (slab.round as f32).min((size[0].min(size[1]) as f32 / 2.0 / px).floor()));
            one("u_blur", slab.blur * scale);
            one("u_bevel", (slab.bevel * scale).max(1.0));
            one("u_bend", slab.bend * scale);
            one("u_scale", scale);
            let inside = |at: Pos2| [at.x * scale - left as f32, height as f32 - at.y * scale - bottom as f32];
            let [x, y] = inside(slab.light);
            two("u_light", x, y);
            let mut ripples = [-1.0; RIPPLES * 3];
            for (i, (at, age)) in slab.ripples.iter().rev().take(RIPPLES).enumerate() {
                let [x, y] = inside(*at);
                ripples[i * 3..][..3].copy_from_slice(&[x, y, age / RIPPLE]);
            }
            gl.uniform_3_f32_slice(place("u_ripples").as_ref(), &ripples);
            // Out of sight when there is none.
            one("u_sweep", slab.sweep.map_or(-9.0, |part| part * 1.6 - 0.3));
            one("u_film", slab.film);
            one("u_gloss", slab.gloss);
            one("u_wet", slab.wet);
            one("u_time", slab.time);
            four("u_tint", slab.tint, slab.cover);
            four("u_shine", slab.shine, slab.gleam);

            // The shader has already mixed in what was there, so it replaces it.
            gl.disable(glow::BLEND);
            gl.viewport(left, bottom, size[0], size[1]);
            gl.bind_vertex_array(Some(self.vertices));
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            gl.bind_vertex_array(None);
        }
    }
}

const PRECISION: &str = "
#ifdef GL_ES
precision highp float;
#endif
";

/// Places the four corners of the panel.
const VERTEX: &str = "
uniform vec2 u_size;
out vec2 v_at;
void main() {
    vec2 corner = vec2(gl_VertexID & 1, gl_VertexID >> 1);
    v_at = corner * u_size;
    gl_Position = vec4(corner * 2.0 - 1.0, 0.0, 1.0);
}
";

/// Works out the colour of each pixel.
const FRAGMENT: &str = "
uniform sampler2D u_behind;
uniform vec2 u_size;
uniform vec2 u_from;
uniform vec2 u_region;
uniform vec2 u_light;
uniform float u_px;
uniform float u_round;
uniform float u_blur;
uniform float u_bevel;
uniform float u_bend;
uniform float u_scale;
uniform vec4 u_tint;
uniform vec4 u_shine;
uniform vec3 u_ripples[3];
uniform float u_sweep;
uniform float u_film;
uniform float u_gloss;
uniform float u_wet;
uniform float u_time;
in vec2 v_at;
out vec4 color;

// Whether a point is inside the panel with its stepped corners.
bool inside(vec2 at) {
    vec2 cell = floor(min(at, u_size - at) / u_px);
    if (cell.x >= u_round || cell.y >= u_round) return true;
    float y = u_round - cell.y - 0.5;
    return cell.x >= floor(u_round - sqrt(max(u_round * u_round - y * y, 0.0)) + 0.5);
}

// Distance to the edge, for the smooth shape of the glass.
float depth(vec2 at) {
    float r = max(u_round * u_px, 1.0);
    vec2 q = abs(at - u_size * 0.5) - u_size * 0.5 + r;
    return r - length(max(q, 0.0)) - min(max(q.x, q.y), 0.0);
}

vec4 behind(vec2 at, float blur) {
    if (blur < 0.75) return textureLod(u_behind, (at + u_from) / u_region, 0.0);
    float level = log2(max(blur * 0.5, 1.0));
    vec4 sum = vec4(0.0);
    // Points in a spiral, evenly spread over a disc.
    for (int i = 0; i < 20; i++) {
        float turn = float(i) * 2.399963;
        vec2 step = vec2(cos(turn), sin(turn)) * sqrt((float(i) + 0.5) / 20.0) * blur;
        sum += textureLod(u_behind, (at + u_from + step) / u_region, level);
    }
    return sum / 20.0;
}

vec3 chance(vec2 cell) {
    vec3 p = fract(vec3(cell.xyx) * vec3(0.1031, 0.1030, 0.0973));
    p += dot(p, p.yxz + 33.33);
    return fract((p.xxy + p.yzz) * p.zyx);
}

// Raindrops: how far each pixel's view moves, and how much light it gets.
vec3 rain(vec2 at) {
    vec3 sum = vec3(0.0);
    for (int i = 0; i < 2; i++) {
        float wide = (i == 0 ? 15.0 : 8.0) * u_scale;
        vec2 cell = floor(at / wide);
        vec3 luck = chance(cell + float(i) * 71.0);
        // Each drop grows, stays a while and dries up.
        float life = fract(u_time * (0.05 + 0.05 * luck.z) + luck.x * 7.0);
        float size = wide * (0.16 + 0.3 * luck.y) * smoothstep(0.0, 0.12, life) * (1.0 - smoothstep(0.7, 1.0, life));
        size *= step(luck.z, 0.42) * u_wet;
        vec2 way = at - (cell + 0.5 + (luck.xy - 0.5) * 0.25) * wide;
        float near = length(way) / max(size, 0.001);
        if (size > 0.6 && near < 1.0) {
            // A drop shows what is behind it upside down.
            sum.xy -= way * near * 2.6;
            float lit = dot(way / size, normalize(vec2(-0.5, 0.86)));
            sum.z += 0.3 * smoothstep(0.35, 0.8, lit) + 0.16 * smoothstep(0.45, 1.0, -lit) - 0.05;
        }
    }
    return sum;
}

void main() {
    if (!inside(v_at)) discard;
    float deep = max(depth(v_at), 0.0);
    vec2 e = vec2(1.0, 0.0);
    vec2 out_ = vec2(depth(v_at - e.xy) - depth(v_at + e.xy), depth(v_at - e.yx) - depth(v_at + e.yx));
    vec2 normal = out_ / max(length(out_), 0.001);

    // Steep at the very edge, flat further in.
    float slope = pow(clamp(1.0 - deep / u_bevel, 0.0, 1.0), 2.2);
    vec2 bent = -normal * slope * u_bend;
    float extra = 0.0;
    for (int i = 0; i < 3; i++) {
        vec3 ripple = u_ripples[i];
        if (ripple.z < 0.0) continue;
        vec2 way = v_at - ripple.xy;
        float far = length(way);
        float wave = (far - ripple.z * 300.0 * u_scale) / (26.0 * u_scale);
        float high = exp(-wave * wave) * (1.0 - ripple.z) * (1.0 - ripple.z);
        bent += way / max(far, 1.0) * high * sin(wave * 3.0) * 16.0 * u_scale;
        extra += high * (0.10 + 0.16 * max(sin(wave * 3.0), 0.0));
    }
    if (u_wet > 0.01) {
        vec3 drops = rain(v_at);
        bent += drops.xy;
        extra += drops.z;
    }
    float blur = u_blur * (1.0 - 0.7 * slope);
    vec4 seen = behind(v_at + bent, blur);
    if (slope > 0.02) {
        seen.r = behind(v_at + bent * 1.22, blur).r;
        seen.b = behind(v_at + bent * 0.78, blur).b;
    }

    // Frosted glass makes colours a little richer.
    float grey = dot(seen.rgb, vec3(0.3, 0.6, 0.1));
    seen.rgb = max(mix(vec3(grey), seen.rgb, u_blur > 1.0 ? 1.45 : 1.0), 0.0);
    vec3 mixed = mix(seen.rgb, u_tint.rgb, u_tint.a);
    float solid = mix(seen.a, 1.0, u_tint.a);

    vec2 toward = u_light - v_at;
    float facing = dot(normal, toward / max(length(toward), 1.0));
    float rim = 1.0 - smoothstep(u_px * 0.9, u_px * 1.1, deep);
    float near = exp(-dot(toward, toward) / (2.0 * pow(170.0 * u_scale, 2.0)));
    float light = rim * (0.22 + 0.7 * pow(max(facing, 0.0), 2.0) * (0.45 + near) + 0.22 * pow(max(-facing, 0.0), 3.0));
    light += slope * (0.05 + 0.2 * max(facing, 0.0));
    light += 0.085 * smoothstep(0.0, 1.0, v_at.y / u_size.y) + 0.08 * near;
    // The band of light, leaning to the right.
    float band = (v_at.x + v_at.y * 0.6) / (u_size.x + u_size.y * 0.6) - u_sweep;
    light += (0.16 + 0.5 * rim) * exp(-band * band / 0.006);
    // Jelly: a bright upper half with a clear end, and a glow at the bottom.
    float up = v_at.y / u_size.y;
    float half_ = smoothstep(0.5, 0.54, up) * smoothstep(u_px * 1.2, u_px * 2.4, deep);
    light += u_gloss * (half_ * (0.05 + 0.13 * (up - 0.5) * 2.0) + 0.09 * smoothstep(0.35, 0.0, up));
    light = max(light + extra, 0.0) * u_shine.a;
    // A soap bubble's colours change with the angle.
    vec3 film = cos(6.2832 * (normal.x * 0.35 - normal.y * 0.3 + slope * 0.8 + vec3(0.0, 0.33, 0.67)));
    vec3 glow = u_shine.rgb * (1.0 + film * u_film * (0.18 * rim + 0.18 * slope));
    // A trace of grain hides the bands that smooth gradients get.
    float grain = fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5453) - 0.5;
    mixed += glow * light + grain * 0.012 * solid;
    solid = clamp(solid + light, 0.0, 1.0);
    color = vec4(clamp(mixed, 0.0, solid), solid);
}
";
