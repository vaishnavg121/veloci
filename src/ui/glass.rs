//! Real glass: a small program for the graphics card (a "shader") that bends and
//! blurs whatever is already on screen behind a panel.
//!
//! For each panel, it copies that part of the picture into a texture and draws
//! it again pixel by pixel:
//!
//! 1. In the middle it averages many points around each pixel: frosted glass.
//! 2. Near the edge, where glass is rounded, it looks up a point further in
//!    instead, as light bends there.
//! 3. A thin line at the edge shines where it faces the light, and the light
//!    follows the mouse.
//! 4. A click sends a ripple through it, a band of light sweeps over it when
//!    something goes well.
//!
//! On a computer that can't run the shader, panels fall back to a plain tint.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use eframe::egui::{AsIdSalt, Color32, Id, PaintCallback, Pos2, Rect, Shape, vec2};
use eframe::egui_glow::{CallbackFn, ShaderVersion};
use eframe::glow::{self, HasContext};

use super::kit::Kit;
use crate::theme::{fade, mix};

/// How long a ripple lasts, and how long the band of light takes, in seconds.
pub const RIPPLE: f32 = 0.9;
pub const SWEEP: f32 = 1.1;
const RIPPLES: usize = 3;

/// What a piece of glass is for. That decides how thick and how clear it is.
#[derive(Clone, Copy, PartialEq)]
pub enum Sort {
    /// A panel with text that opens on top.
    Sheet,
    /// Milo's words, tips and the like.
    Bubble,
    /// Slides over other glass to mark something.
    Lens,
    /// A part of a panel.
    Card,
    /// A button in some colour. The number says how much colour, from 0 to 1.
    Gel(Color32, f32),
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
    pub fn slab(&self, id: impl AsIdSalt, rect: Rect, round: f32, sort: Sort, on: f32) -> Shape {
        let (t, room) = (self.theme, &self.room);
        let rect = self.pen.snap(rect);
        if on <= 0.01 || rect.width() < 1.0 || rect.height() < 1.0 {
            return Shape::Noop;
        }
        let base = Slab {
            rect,
            round: round.min(rect.width().min(rect.height()) / 2.0),
            tint: t.surface,
            cover: 0.5,
            blur: 18.0,
            bevel: 14.0,
            bend: 12.0,
            shine: Color32::WHITE,
            gleam: 1.0,
            light: room.light,
            ripples: room.ripples.clone(),
            sweep: room.sweep,
            frame: None,
        };
        let deep = if t.light { t.background } else { mix(t.background, Color32::BLACK, 0.6) };
        let (slab, shadow) = match sort {
            // Holds text over text, so it needs more frost and more tint.
            Sort::Sheet => (
                Slab {
                    tint: deep,
                    cover: if t.light { 0.64 } else { 0.56 },
                    blur: 34.0,
                    bevel: 20.0,
                    bend: 24.0,
                    sweep: room.opening,
                    ..base
                },
                0.42,
            ),
            Sort::Bubble => (Slab { tint: deep, cover: 0.55, blur: 14.0, bevel: 8.0, bend: 8.0, ..base }, 0.25),
            Sort::Lens => (Slab { tint: t.text, cover: 0.09, blur: 0.0, bend: 0.0, gleam: 0.7, ..base }, 0.0),
            Sort::Card => (Slab { tint: t.text, cover: 0.045, blur: 0.0, bend: 0.0, gleam: 0.45, sweep: None, ..base }, 0.0),
            Sort::Gel(color, cover) => (Slab { tint: color, cover, blur: 0.0, bend: 0.0, gleam: 0.8, sweep: None, ..base }, 0.0),
            Sort::Well => (
                Slab {
                    tint: if t.light { t.raised } else { Color32::BLACK },
                    cover: if t.light { 0.6 } else { 0.24 },
                    blur: 0.0,
                    bend: 0.0,
                    gleam: 0.35,
                    sweep: None,
                    ..base
                },
                0.0,
            ),
            Sort::Pane(marked) => {
                let shine = if marked { mix(t.accent, Color32::WHITE, 0.35) } else { base.shine };
                let gleam = if marked { 1.3 } else { 0.55 };
                (Slab { tint: t.background, cover: 0.12, blur: 0.0, bend: 0.0, shine, gleam, ..base }, 0.0)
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
    fn plain(&self, rect: Rect, round: f32, sort: Sort, on: f32) -> Shape {
        let t = self.theme;
        let (fill, line) = match sort {
            Sort::Sheet => (fade(t.surface, 0.96), 0.16),
            Sort::Bubble => (fade(t.surface, 0.85), 0.14),
            Sort::Lens => (fade(t.text, 0.1), 0.0),
            Sort::Card => (fade(t.text, 0.06), 0.0),
            Sort::Gel(color, cover) => (fade(color, cover), 0.0),
            Sort::Well => (t.raised, 0.0),
            Sort::Pane(_) => (fade(t.background, 0.25), 0.14),
        };
        let edge = if sort == Sort::Pane(true) { t.accent } else { fade(t.text, line) };
        Shape::Vec(vec![self.pen.filled(rect, round, fade(fill, on)), self.pen.outlined(rect, round, fade(edge, on))])
    }

    pub fn glass(&self, id: impl AsIdSalt, rect: Rect, round: f32, sort: Sort) {
        self.pen.painter.add(self.slab(id, rect, round, sort, 1.0));
    }

    /// Glass that flows to wherever it is wanted, like a drop of water, and
    /// fades out when it isn't wanted anywhere.
    pub fn drop(&self, id: impl AsIdSalt + Copy, to: Option<Rect>, round: f32, sort: Sort) -> Shape {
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

/// The frame around the window. Panels are parts of it: where one touches the
/// edge, the two flow together like drops of water.
#[derive(Clone)]
pub struct Frame {
    /// The opening in the middle, and how round its corners are.
    pub hole: Rect,
    pub round: f32,
    /// Panels that grow out of the edge, each with its own corners.
    pub parts: Vec<(Rect, f32)>,
    /// How dark its shadow is, from 0 to 1.
    pub shade: f32,
}

impl Frame {
    /// Strips along the four edges that hold the frame, its parts and their
    /// shadow. They don't overlap.
    fn strips(&self, window: Rect) -> [Rect; 4] {
        // What the shadow and the round inner corners need.
        const MORE: f32 = 56.0;
        let mut inner = self.hole.intersect(window).shrink(MORE);
        for (part, _) in &self.parts {
            let part = part.expand(MORE);
            // It sticks out from one edge. Go by the one that costs least.
            let costs = [
                (part.bottom() - inner.top()).max(0.0) * inner.width(),
                (inner.bottom() - part.top()).max(0.0) * inner.width(),
                (part.right() - inner.left()).max(0.0) * inner.height(),
                (inner.right() - part.left()).max(0.0) * inner.height(),
            ];
            let least = (0..4).min_by(|a, b| costs[*a].total_cmp(&costs[*b])).unwrap_or(0);
            match least {
                0 => inner.min.y = inner.min.y.max(part.bottom()),
                1 => inner.max.y = inner.max.y.min(part.top()),
                2 => inner.min.x = inner.min.x.max(part.right()),
                _ => inner.max.x = inner.max.x.min(part.left()),
            }
            inner.max = inner.max.max(inner.min);
        }
        [
            window.with_max_y(inner.top()),
            window.with_min_y(inner.bottom()),
            Rect::from_x_y_ranges(window.left()..=inner.left(), inner.y_range()),
            Rect::from_x_y_ranges(inner.right()..=window.right(), inner.y_range()),
        ]
    }
}

/// The shader has room for this many parts.
const PARTS: usize = 8;

impl Kit<'_> {
    pub fn frame(&self, window: Rect, frame: Frame) -> Shape {
        let t = self.theme;
        if !self.room.glass.works() {
            let fill = fade(t.surface, 0.96);
            let sides = [
                window.with_max_y(frame.hole.top()),
                window.with_min_y(frame.hole.bottom()),
                window.with_max_x(frame.hole.left()),
                window.with_min_x(frame.hole.right()),
            ];
            let sides = sides.into_iter().map(|side| self.pen.filled(side, 0.0, fill));
            return Shape::Vec(
                sides.chain(frame.parts.iter().map(|(rect, round)| self.pen.filled(*rect, *round, fill))).collect(),
            );
        }
        let slab = Slab {
            rect: self.pen.snap(window),
            round: 0.0,
            tint: if t.light { t.surface } else { mix(t.glass(), t.text, 0.045) },
            cover: if t.light { 0.6 } else { 0.55 },
            blur: 30.0,
            bevel: 14.0,
            bend: 16.0,
            shine: Color32::WHITE,
            gleam: 1.25,
            light: self.room.light,
            ripples: self.room.ripples.clone(),
            sweep: self.room.sweep,
            frame: Some(frame),
        };
        self.room.glass.shape(self.ui.scope_id().with("frame"), slab)
    }
}

/// One piece of glass. Sizes are in points.
#[derive(Clone)]
pub struct Slab {
    pub rect: Rect,
    pub round: f32,
    pub tint: Color32,
    /// How much of the tint covers what is behind, from 0 to 1.
    pub cover: f32,
    pub blur: f32,
    /// Width of the rounded edge, and how far it bends the light.
    pub bevel: f32,
    pub bend: f32,
    pub shine: Color32,
    pub gleam: f32,
    pub light: Pos2,
    pub ripples: Vec<(Pos2, f32)>,
    pub sweep: Option<f32>,
    /// The piece is a frame. Then `round` doesn't count.
    pub frame: Option<Frame>,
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
            one("u_round", slab.round * scale);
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
            // The frame's opening and its parts, as left, bottom, right and top.
            let sides = |rect: Rect| {
                let ([x0, y1], [x1, y0]) = (inside(rect.min), inside(rect.max));
                [x0, y0, x1, y1]
            };
            let (mut places, mut rounds) = ([0.0; PARTS * 4], [0.0; PARTS]);
            let mut count = -1;
            if let Some(frame) = &slab.frame {
                gl.uniform_4_f32_slice(place("u_hole").as_ref(), &sides(frame.hole));
                one("u_round", frame.round * scale);
                count = frame.parts.len().min(PARTS) as i32;
                for (i, (rect, round)) in frame.parts.iter().take(PARTS).enumerate() {
                    places[i * 4..][..4].copy_from_slice(&sides(*rect));
                    rounds[i] = round * scale;
                }
            }
            gl.uniform_1_i32(place("u_count").as_ref(), count);
            one("u_shade", slab.frame.as_ref().map_or(0.0, |frame| frame.shade));
            gl.uniform_4_f32_slice(place("u_parts").as_ref(), &places);
            gl.uniform_1_f32_slice(place("u_rounds").as_ref(), &rounds);
            // Out of sight when there is none.
            one("u_sweep", slab.sweep.map_or(-9.0, |part| part * 1.6 - 0.3));
            four("u_tint", slab.tint, slab.cover);
            four("u_shine", slab.shine, slab.gleam);

            // The shader has already mixed in what was there, so it replaces it.
            gl.disable(glow::BLEND);
            gl.viewport(left, bottom, size[0], size[1]);
            gl.bind_vertex_array(Some(self.vertices));
            match &slab.frame {
                None => gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4),
                // Most of the opening stays as it is, so leave it out.
                Some(frame) => {
                    gl.enable(glow::SCISSOR_TEST);
                    for strip in frame.strips(slab.rect) {
                        let (x, y) = (on(strip.left()), height - on(strip.bottom()));
                        gl.scissor(x, y, (on(strip.right()) - x).max(0), (height - on(strip.top()) - y).max(0));
                        gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
                    }
                }
            }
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
uniform float u_round;
uniform float u_blur;
uniform float u_bevel;
uniform float u_bend;
uniform float u_scale;
uniform vec4 u_tint;
uniform vec4 u_shine;
uniform vec3 u_ripples[3];
uniform float u_sweep;
uniform int u_count;
uniform float u_shade;
uniform vec4 u_hole;
uniform vec4 u_parts[8];
uniform float u_rounds[8];
in vec2 v_at;
out vec4 color;

// Distance to the edge of a box with round corners, positive inside.
float box(vec2 at, vec4 sides, float r) {
    vec2 q = abs(at - (sides.xy + sides.zw) * 0.5) - (sides.zw - sides.xy) * 0.5 + r;
    return r - length(max(q, 0.0)) - min(max(q.x, q.y), 0.0);
}

// Distance to the edge, for the smooth shape of the glass.
float depth(vec2 at) {
    float r = max(u_round, 0.001);
    if (u_count < 0) return box(at, vec4(0.0, 0.0, u_size), r);
    // A frame is all but its opening. Its parts are joined on with a round
    // inner corner instead of a sharp one.
    float away = box(at, u_hole, r);
    float soft = 16.0 * u_scale;
    for (int i = 0; i < 8; i++) {
        if (i >= u_count) break;
        float part = -box(at, u_parts[i], u_rounds[i]);
        vec2 near = max(vec2(soft - away, soft - part), 0.0);
        away = max(soft, min(away, part)) - length(near);
    }
    return -away;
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

void main() {
    float edge = depth(v_at);
    float deep = max(edge, 0.0);
    vec4 bare = textureLod(u_behind, (v_at + u_from) / u_region, 0.0);
    float cover = u_tint.a;
    if (u_count >= 0) {
        // Its shadow falls into the opening.
        float shade = u_shade * exp(min(edge, 0.0) / (13.0 * u_scale));
        bare = vec4(bare.rgb * (1.0 - shade), mix(bare.a, 1.0, shade));
        if (edge < -1.0) {
            color = bare;
            return;
        }
        // Clear at the edge, and calm where there are words.
        cover = mix(cover, 0.86, smoothstep(6.0, 60.0, edge / u_scale));
    }
    vec2 e = vec2(1.0, 0.0);
    vec2 out_ = vec2(depth(v_at - e.xy) - depth(v_at + e.xy), depth(v_at - e.yx) - depth(v_at + e.yx));
    vec2 normal = out_ / max(length(out_), 0.001);

    // Steep at the very edge, flat further in.
    float slope = pow(clamp(1.0 - deep / u_bevel, 0.0, 1.0), 2.4);
    vec2 bent = -normal * slope * u_bend;
    float extra = 0.0;
    for (int i = 0; i < 3; i++) {
        vec3 ripple = u_ripples[i];
        if (ripple.z < 0.0) continue;
        vec2 way = v_at - ripple.xy;
        float far = length(way);
        float wave = (far - ripple.z * 300.0 * u_scale) / (30.0 * u_scale);
        float high = exp(-wave * wave) * (1.0 - ripple.z) * (1.0 - ripple.z);
        bent += way / max(far, 1.0) * high * sin(wave * 3.0) * 9.0 * u_scale;
        extra += high * 0.09;
    }
    vec4 seen = behind(v_at + bent, u_blur * (1.0 - 0.5 * slope));

    // Frosted glass makes colours a little richer.
    float grey = dot(seen.rgb, vec3(0.3, 0.6, 0.1));
    seen.rgb = max(mix(vec3(grey), seen.rgb, u_blur > 1.0 ? 1.25 : 1.0), 0.0);
    vec3 mixed = mix(seen.rgb, u_tint.rgb, cover);
    float solid = mix(seen.a, 1.0, cover);

    vec2 toward = u_light - v_at;
    float facing = dot(normal, toward / max(length(toward), 1.0));
    float near = exp(-dot(toward, toward) / (2.0 * pow(190.0 * u_scale, 2.0)));
    float up = v_at.y / u_size.y;
    // One thin line, brighter above and towards the light.
    float rim = 1.0 - smoothstep(0.6, 1.6, abs(edge - 0.6 * u_scale) / (0.6 * u_scale));
    float light = rim * (0.07 + 0.11 * max(normal.y, 0.0) + 0.34 * pow(max(facing, 0.0), 2.0) * (0.3 + near));
    light += slope * 0.03 * max(facing, 0.0);
    light += 0.035 * smoothstep(0.2, 1.0, up) + 0.03 * near;
    // The band of light, leaning to the right.
    float band = (v_at.x + v_at.y * 0.6) / (u_size.x + u_size.y * 0.6) - u_sweep;
    light += (0.06 + 0.35 * rim) * exp(-band * band / 0.012);
    light = max(light + extra, 0.0) * u_shine.a;
    // A trace of grain hides the bands that smooth gradients get.
    float grain = fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5453) - 0.5;
    mixed += u_shine.rgb * light + grain * 0.010 * solid;
    solid = clamp(solid + light, 0.0, 1.0);
    vec4 glass = vec4(clamp(mixed, 0.0, solid), solid);
    // Smooth corners: at the border, a part of what is behind stays.
    color = mix(bare, glass, clamp(edge + 0.5, 0.0, 1.0));
}
";

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    #[test]
    fn strips_cover_all_parts_once() {
        let window = Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 800.0));
        let part = |x0, y0, x1, y1| (Rect::from_min_max(pos2(x0, y0), pos2(x1, y1)), 20.0);
        let sets = [
            vec![part(500.0, -60.0, 700.0, 54.0), part(500.0, 748.0, 700.0, 860.0), part(900.0, 760.0, 1260.0, 860.0)],
            vec![part(730.0, -60.0, 1260.0, 860.0), part(400.0, -60.0, 600.0, 300.0)],
            vec![part(300.0, 400.0, 900.0, 860.0), part(-60.0, -60.0, 1260.0, 860.0)],
        ];
        for parts in sets {
            let frame = Frame { hole: window.shrink(9.0), round: 20.0, parts, shade: 0.3 };
            let strips = frame.strips(window);
            for x in (5..1200).step_by(10) {
                for y in (5..800).step_by(10) {
                    let at = pos2(x as f32 + 0.3, y as f32 + 0.3);
                    let count = strips.iter().filter(|strip| strip.contains(at)).count();
                    let needed = frame.parts.iter().any(|(part, _)| part.contains(at)) || !frame.hole.contains(at);
                    assert!(count == 1 || count == 0 && !needed, "{at:?} {count}");
                }
            }
        }
    }
}
