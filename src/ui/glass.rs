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
//! 3. Edges that face the light shine. The light follows the mouse.
//!
//! On a computer that can't run the shader, panels fall back to a plain tint.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use eframe::egui::{Color32, Id, PaintCallback, Pos2, Rect, Shape};
use eframe::egui_glow::{CallbackFn, ShaderVersion};
use eframe::glow::{self, HasContext};

/// One piece of glass. Sizes are in points.
#[derive(Clone, Copy)]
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
    pub light: Pos2,
}

/// The shader, once it is ready, and one texture for each panel.
struct Renderer {
    program: glow::Program,
    vertices: glow::VertexArray,
    copies: HashMap<Id, (glow::Texture, [i32; 2])>,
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
        let shared = self.0.clone();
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
        Shape::Callback(PaintCallback { rect: slab.rect, callback: Arc::new(paint) })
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
            Ok(Self { program, vertices: gl.create_vertex_array()?, copies: HashMap::new() })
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
                Some(copy) => *copy,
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
            self.copies.insert(id, (texture, region));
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
            two("u_light", slab.light.x * scale - left as f32, height as f32 - slab.light.y * scale - bottom as f32);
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

void main() {
    if (!inside(v_at)) discard;
    float deep = max(depth(v_at), 0.0);
    vec2 e = vec2(1.0, 0.0);
    vec2 out_ = vec2(depth(v_at - e.xy) - depth(v_at + e.xy), depth(v_at - e.yx) - depth(v_at + e.yx));
    vec2 normal = out_ / max(length(out_), 0.001);

    // Steep at the very edge, flat further in.
    float slope = pow(clamp(1.0 - deep / u_bevel, 0.0, 1.0), 2.2);
    vec2 bent = -normal * slope * u_bend;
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
    float light = rim * (0.16 + 0.7 * pow(max(facing, 0.0), 2.0) * (0.45 + near) + 0.22 * pow(max(-facing, 0.0), 3.0));
    light += slope * 0.16 * max(facing, 0.0);
    light += 0.055 * smoothstep(0.0, 1.0, v_at.y / u_size.y) + 0.07 * near;
    light *= u_shine.a;
    // A trace of grain hides the bands that smooth gradients get.
    float grain = fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5453) - 0.5;
    mixed += u_shine.rgb * light + grain * 0.012 * solid;
    solid = clamp(solid + light, 0.0, 1.0);
    color = vec4(clamp(mixed, 0.0, solid), solid);
}
";
