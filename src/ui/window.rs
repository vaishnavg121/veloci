//! The window around the terminal: the scenery behind the text, the bar at the
//! top with your tabs, and Milo's stage at the bottom.
//!
//! The window is "frameless": Windows draws nothing, so dragging, resizing and
//! the three buttons are handled here.

use std::time::Duration;

use alacritty_terminal::grid::{Dimensions, Scroll};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, IconData, Painter, PointerButton, Pos2, Rect, ResizeDirection, Sense, Ui, ViewportCommand,
    pos2, vec2,
};

use super::backdrop::{GROUND, World};
use super::glass::Slab;
use super::pixel::{Kit, Pen, art_pixel, icons};
use crate::actions::Action;
use crate::app::{App, Overlay, Pane};
use crate::config::{Backdrop, MiloSize, Motion};
use crate::milo::mood::{Act, Lasting, Short};
use crate::milo::sprite::{self, HEIGHT, Move, WIDTH, pose};
use crate::panes::PaneId;
use crate::theme::{Theme, fade, hex, mix};
use crate::{platform, view};

/// Height of the bar.
const TOP: f32 = 54.0;
/// Corner size of panels, in art pixels.
pub const ROUND: usize = 6;
/// How close to the window's edge counts as grabbing it to resize.
const GRIP: f32 = 5.0;
/// The widest and the narrowest a tab gets.
const WIDE: f32 = 200.0;
const NARROW: f32 = 44.0;

/// Where everything goes.
pub struct Layout {
    pub window: Rect,
    /// Everything below the bar.
    pub hole: Rect,
    /// The part of it for the panes.
    pub space: Rect,
    pub gap: f32,
    /// Where Milo walks. Empty when he is hidden.
    pub stage: Rect,
    /// An art pixel of the landscape and of Milo.
    pub px: f32,
}

/// What a piece of glass is for. That decides how thick and how clear it is.
#[derive(Clone, Copy, PartialEq)]
pub enum Sort {
    Sheet,
    Bar,
    Bubble,
    Lens,
    /// A split pane, and whether it has the keyboard.
    Pane(bool),
}

/// Milo's way across the stage.
#[derive(Default)]
pub struct Walk {
    /// From 0 (left) to 1 (right). Empty until he first shows up.
    at: Option<f32>,
    pub moving: bool,
    leftwards: bool,
    /// Distance covered on this walk, for the hops.
    gone: f32,
}

impl Walk {
    /// Moves towards a place on a stage of this width. Returns his height above
    /// the ground, because a small dinosaur gets around in hops.
    fn step(&mut self, target: f32, width: f32, seconds: f32, still: bool) -> f32 {
        const SPEED: f32 = 230.0;
        const HOP: f32 = 74.0;
        let at = self.at.get_or_insert(target);
        let left = (target - *at) * width;
        if still || left.abs() < 2.0 {
            *at = if still { target } else { *at };
            (self.moving, self.gone) = (false, 0.0);
            return 0.0;
        }
        let step = (SPEED * seconds).min(left.abs());
        *at += step * left.signum() / width.max(1.0);
        self.gone += step;
        (self.moving, self.leftwards) = (true, left < 0.0);
        // The last hop ends where he stops.
        let hops = ((self.gone + left.abs() - step) / HOP).round().max(1.0);
        let phase = self.gone / (self.gone + left.abs() - step) * hops;
        (phase.fract() * std::f32::consts::PI).sin() * 22.0
    }
}

impl App {
    pub fn layout(&self, ui: &Ui, window: Rect) -> Layout {
        let scale = ui.ctx().pixels_per_point();
        let small = self.config.milo == MiloSize::Small || window.height() < 560.0;
        let px = art_pixel(scale, if small { 2.0 } else { 3.0 });
        let top = if self.focus_mode { 0.0 } else { TOP };
        let hole = Rect::from_min_max(window.min + vec2(0.0, top), window.max);
        let high = if self.config.milo == MiloSize::Off || self.focus_mode { 0.0 } else { (GROUND + 24) as f32 * px };
        let split = self.tabs.get(self.active).is_some_and(|tab| !tab.zoomed && tab.root.leaves().len() > 1);
        // One shell fills the window from edge to edge. Several get some air.
        let gap = if split { 6.0 } else { 0.0 };
        let space = Rect::from_min_max(hole.min + vec2(gap, gap), hole.max - vec2(gap, high.max(gap)));
        let stage = Rect::from_min_max(pos2(hole.left(), hole.bottom() - high), hole.max);
        Layout { window, hole, space, gap, stage, px }
    }

    pub fn paint_backdrop(&mut self, ui: &Ui, layout: &Layout) {
        let scene = layout.window;
        let kind = self.config.backdrop;
        let around = self.around();
        let clock = platform::now();
        let hours = clock.hour as f32 + clock.minute as f32 / 60.0;
        // The moon is highest at midnight, and the sun at noon.
        let way = if self.theme.light { hours / 24.0 } else { ((hours + 12.0) % 24.0) / 24.0 };
        let asleep = self.milo.asleep(self.now);
        let world = World {
            built: self.built,
            building: matches!(around, Lasting::Building),
            testing: matches!(around, Lasting::Testing),
            rain: self.rain,
            night: asleep,
            way,
            lit: self.focused().and_then(Pane::session).map_or(1.0, |session| {
                let term = session.term.lock();
                let (back, history) = (term.grid().display_offset() as f32, term.history_size() as f32);
                // The square root makes the first few screens of scrolling easy to see.
                if history == 0.0 { 1.0 } else { 1.0 - (back / history).sqrt() }
            }),
        };
        let pace = match self.config.motion {
            Motion::Off => u128::MAX,
            Motion::Calm => 880,
            Motion::Full if asleep => 880,
            Motion::Full => 220,
        };
        let beat = ((self.now - self.started).as_millis() / pace) as i32;
        let config = &self.config;
        self.scenery.update(
            ui.ctx(),
            scene.size(),
            layout.px,
            kind,
            &config.picture,
            config.pixelate_picture,
            world,
            &self.theme,
            beat,
        );

        let pen = Pen::new(ui);
        // The body of the glass, in the shell's own colour. What is missing from
        // it is filled in by Windows with your blurred desktop.
        let t = &self.theme;
        let through = config.glass / 100.0 * if t.light { 0.38 } else { 0.75 };
        let plain = mix(t.background, Color32::BLACK, if kind != Backdrop::Plain || t.light { 0.0 } else { 0.2 });
        pen.fill(scene, 0, fade(plain, 1.0 - through));
        if let Some((texture, whole)) = self.scenery.sharp(scene, layout.px, kind, config.pixelate_picture) {
            self.paint_scene(ui, layout, texture, whole);
        }
        let drawn = kind == Backdrop::Landscape || kind == Backdrop::Picture && self.scenery.problem().is_some();
        if !drawn && layout.stage.height() > 0.0 {
            // Something to stand on.
            let ground = layout.stage.bottom() - GROUND as f32 * layout.px;
            let line = |from: f32, rows: f32, color| {
                let top = ground + from * layout.px;
                pen.painter.rect_filled(
                    Rect::from_min_max(pos2(scene.left(), top), pos2(scene.right(), top + rows * layout.px)),
                    0,
                    color,
                );
            };
            let body = self.theme.milo.body;
            line(0.0, 2.0, mix(self.theme.background, body, 0.46));
            line(2.0, 1.0, mix(self.theme.background, body, 0.58));
            line(3.0, GROUND as f32 - 3.0, mix(self.theme.background, body, 0.33));
        }
    }

    /// Lays the scenery over the glass, faint enough to stay behind the text.
    /// Towards the ground, where Milo lives and no text comes, it gets stronger.
    fn paint_scene(&self, ui: &Ui, layout: &Layout, texture: egui::TextureId, whole: Rect) {
        let shown = self.config.scenery / 100.0;
        let color = |shown: f32| Color32::from_white_alpha((shown * 255.0) as u8);
        // Even at 100 it stays see-through, or text would be hard to read.
        let (behind_text, ground) = (color(shown * 0.7), color((shown * 1.7).min(0.92)));
        let window = layout.window;
        let turn = if layout.stage.height() > 0.0 { layout.stage.top() - 90.0 } else { window.bottom() };
        let mut mesh = egui::Mesh::with_texture(texture);
        let lines =
            [(window.top(), behind_text), (turn, behind_text), (layout.stage.top().max(turn), ground), (window.bottom(), ground)];
        for (y, color) in lines {
            for x in [window.left(), window.right()] {
                let pos = pos2(x, y);
                let uv = ((pos - whole.min) / whole.size()).to_pos2();
                mesh.vertices.push(egui::epaint::Vertex { pos, uv, color });
            }
        }
        for i in [0, 2, 4] {
            mesh.add_triangle(i, i + 1, i + 2);
            mesh.add_triangle(i + 1, i + 2, i + 3);
        }
        ui.painter().add(egui::Shape::mesh(mesh));
    }

    /// The light on the glass follows the mouse, a little behind it. Without the
    /// mouse it comes from above.
    pub fn move_light(&mut self, ui: &Ui, layout: &Layout) {
        let rest = layout.window.center_top() + vec2(-layout.window.width() * 0.2, -60.0);
        let still = self.config.motion == Motion::Off;
        let goal = ui.input(|input| input.pointer.latest_pos()).filter(|_| !still).unwrap_or(rest);
        let way = goal - self.light;
        if still || way.length() < 1.0 {
            self.light = goal;
        } else {
            let seconds = ui.input(|input| input.stable_dt).min(0.1);
            self.light += way * (1.0 - (-seconds * 14.0).exp());
            ui.ctx().request_repaint();
        }
    }

    /// A piece of glass with a shadow, as one shape.
    fn slab(&self, ui: &Ui, id: impl egui::AsIdSalt, rect: Rect, round: usize, kind: Sort) -> egui::Shape {
        let pen = Pen::new(ui);
        let t = &self.theme;
        let rect = pen.snap(rect);
        let id = ui.scope_id().with(id);
        let base = Slab {
            rect,
            round,
            px: pen.px,
            tint: t.surface,
            cover: 0.5,
            blur: 18.0,
            bevel: 16.0,
            bend: 22.0,
            shine: if t.light { Color32::WHITE } else { mix(Color32::WHITE, t.accent, 0.12) },
            gleam: 1.0,
            light: self.light,
        };
        let (slab, shadow) = match kind {
            // Holds text over text, so it needs more frost and more tint.
            Sort::Sheet => (
                Slab { tint: t.background, cover: if t.light { 0.6 } else { 0.4 }, blur: 30.0, bevel: 24.0, bend: 40.0, ..base },
                0.1,
            ),
            Sort::Bar => (Slab { cover: 0.24, ..base }, 0.055),
            Sort::Bubble => (Slab { tint: t.background, cover: 0.4, blur: 10.0, bevel: 10.0, bend: 14.0, ..base }, 0.05),
            // A lens that slides over the bar.
            Sort::Lens => (Slab { tint: t.text, cover: 0.09, blur: 0.0, bevel: 12.0, bend: 14.0, gleam: 1.15, ..base }, 0.0),
            Sort::Pane(marked) => {
                let shine = if marked { mix(t.accent, Color32::WHITE, 0.15) } else { base.shine };
                let gleam = if marked { 1.5 } else { 0.7 };
                (Slab { tint: t.background, cover: 0.1, blur: 0.0, bevel: 16.0, bend: 20.0, shine, gleam, ..base }, 0.03)
            }
        };
        let mut shapes = Vec::new();
        if shadow > 0.0 {
            shapes.push(pen.shadow(rect, round, shadow));
        }
        shapes.push(self.glass.shape(id, slab));
        egui::Shape::Vec(shapes)
    }

    /// Puts glass on the screen, or a tint where the graphics card can't.
    pub fn paint_glass(&self, ui: &Ui, layout: &Layout, id: impl egui::AsIdSalt, rect: Rect, round: usize, kind: Sort) {
        if self.glass.works() {
            ui.painter().add(self.slab(ui, id, rect, round, kind));
            return;
        }
        let pen = Pen::new(ui);
        let (tint, alpha) = match kind {
            Sort::Sheet => (self.theme.surface, 0.93),
            Sort::Bar | Sort::Bubble => (self.theme.surface, 0.8),
            Sort::Lens => (self.theme.text, 0.1),
            Sort::Pane(_) => (self.theme.background, 0.25),
        };
        if let Some((texture, whole)) = self.scenery.frost(layout.window, layout.px, self.config.backdrop)
            && kind == Sort::Sheet
        {
            pen.picture(rect, round, texture, whole);
        }
        pen.fill(rect, round, fade(tint, alpha));
        pen.outline(rect, round, if kind == Sort::Pane(true) { self.theme.accent } else { fade(self.theme.text, 0.14) });
    }

    /// The panel that pop-ups are made of.
    pub fn sheet(&self, ui: &Ui, layout: &Layout, rect: Rect) {
        self.paint_glass(ui, layout, "sheet", rect, ROUND, Sort::Sheet);
    }

    /// The edge of a pane in a split tab. The scenery bends along it.
    pub fn pane_edge(&self, ui: &Ui, layout: &Layout, id: PaneId, rect: Rect, marked: bool) {
        self.paint_glass(ui, layout, ("pane", id), rect, ROUND, Sort::Pane(marked));
    }

    /// What is drawn over a pane: its progress, and how far you scrolled back.
    pub fn pane_marks(&mut self, ui: &Ui, rect: Rect, id: PaneId) {
        let theme = self.theme.clone();
        let kit = Kit::new(ui, &theme);
        let Some(session) = self.panes.get(&id).and_then(Pane::session) else { return };
        if let Some(progress) = session.progress {
            let inner = rect.shrink2(vec2(ROUND as f32 * kit.pen.px, 0.0));
            let line = Rect::from_min_size(inner.min, vec2(inner.width() * progress as f32 / 100.0, 2.0 * kit.pen.px));
            kit.pen.fill(line, 0, theme.accent);
        }
        let back = session.term.lock().grid().display_offset();
        if back > 0 {
            let words = if back == 1 { "1 line back".to_owned() } else { format!("{} lines back", thousands(back)) };
            let font = kit.font(12.0);
            let width = kit.pen.painter.layout_no_wrap(words.clone(), font, theme.text).size().x + 44.0;
            let pill = Rect::from_min_size(rect.max - vec2(width + 12.0, 38.0), vec2(width, 26.0));
            let response = kit.hit(pill, ("back", id)).on_hover_text("Go to the newest output");
            kit.pen.fill(pill, 4, if response.hovered() { theme.accent } else { theme.raised });
            let ink = if response.hovered() { theme.on_accent } else { theme.text };
            kit.pen.text(pill.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, words, kit.font(12.0), ink);
            kit.pen.icon(pill.right_center() - vec2(17.0, 0.0), icons::DOWN, ink);
            if response.clicked() {
                session.term.lock().scroll_display(Scroll::Bottom);
            }
        }
        if let Some(at) = self.flash {
            let left = 1.0 - (self.now - at).as_secs_f32() / 0.45;
            if left > 0.0 {
                kit.pen.outline(rect, ROUND, fade(theme.warn, left));
                ui.ctx().request_repaint();
            } else {
                self.flash = None;
            }
        }
    }

    pub fn pane_problem(&self, ui: &Ui, area: Rect, problem: &str) {
        let kit = Kit::new(ui, &self.theme);
        let mut y = area.top() + 4.0;
        for (line, color) in [(problem, self.theme.text), ("Press Enter to try again.", self.theme.muted)] {
            let galley = kit.pen.painter.layout(line.to_owned(), kit.font(14.0), color, area.width());
            let height = galley.size().y;
            kit.pen.painter.galley(pos2(area.left(), y), galley, color);
            y += height + 10.0;
        }
    }

    // ---- The bar at the top ----

    pub fn paint_window(&mut self, ui: &mut Ui, layout: &Layout) {
        if !self.focus_mode {
            self.top_bar(ui, layout);
        }
        self.stage(ui, layout);
    }

    /// Milo's face, your tabs, the tools, the clock and the window's buttons.
    fn top_bar(&mut self, ui: &Ui, layout: &Layout) {
        let theme = self.theme.clone();
        let kit = Kit::new(ui, &theme);
        let bar = Rect::from_min_max(layout.window.min, pos2(layout.window.right(), layout.hole.top()));
        let middle = bar.center().y;
        self.drag_area(ui, bar, "bar");
        // Two pieces of glass float over the scenery. How wide they are is known
        // once their contents are drawn, so keep their places for now.
        let (left_glass, right_glass) = (ui.painter().add(egui::Shape::Noop), ui.painter().add(egui::Shape::Noop));

        // His face opens the dashboard.
        let logo = Rect::from_center_size(pos2(bar.left() + 34.0, middle), vec2(40.0, 32.0));
        let response = kit.hit(logo, "logo").on_hover_text(self.tip("Dashboard", Action::Dashboard));
        kit.pen.fill(logo, 4, fade(theme.raised, kit.ease("logo hover", response.hovered())));
        let blink = (self.now - self.started).as_millis() / 110 % 40 == 39;
        face(&kit.pen, logo.center(), if blink { 6 } else { 0 }, &theme);
        if response.clicked() {
            self.run(ui.ctx(), Action::Dashboard);
        }

        let right = self.window_buttons(ui, &kit, bar);
        let right = self.tools(ui, &kit, pos2(right, middle));
        self.tab_row(ui, layout, &kit, Rect::from_min_max(pos2(logo.right() + 8.0, bar.top()), pos2(right - 24.0, bar.bottom())));

        let (top, bottom) = (middle - 20.0, middle + 20.0);
        let left_side = Rect::from_min_max(pos2(bar.left() + 8.0, top), pos2(self.picker_at + 72.0, bottom));
        let right_side = Rect::from_min_max(pos2(right - 8.0, top), pos2(bar.right() - 8.0, bottom));
        for (place, name, rect) in [(left_glass, "left glass", left_side), (right_glass, "right glass", right_side)] {
            let shape = if self.glass.works() {
                self.slab(ui, name, rect, ROUND, Sort::Bar)
            } else {
                egui::Shape::rect_filled(rect, 0, fade(theme.surface, 0.8))
            };
            ui.painter().set(place, shape);
        }
    }

    /// Minimize, maximize and close. Returns where they start.
    fn window_buttons(&self, ui: &Ui, kit: &Kit, bar: Rect) -> f32 {
        let theme = kit.theme;
        let mut x = bar.right() - 12.0;
        let maximized = ui.input(|input| input.viewport().maximized.unwrap_or(false));
        let middle = if maximized { icons::RESTORE } else { icons::MAXIMIZE };
        let buttons = [
            ("close", icons::CLOSE, ViewportCommand::Close),
            ("maximize", middle, ViewportCommand::Maximized(!maximized)),
            ("minimize", icons::MINIMIZE, ViewportCommand::Minimized(true)),
        ];
        for (name, art, command) in buttons {
            let rect = Rect::from_center_size(pos2(x - 17.0, bar.center().y), vec2(34.0, 28.0));
            let response = kit.hit(rect, name);
            let on = kit.ease((name, "hover"), response.hovered());
            let (fill, ink) = if name == "close" { (hex(0xc4424f), Color32::WHITE) } else { (theme.raised, theme.text) };
            kit.pen.fill(rect, 4, fade(fill, on));
            kit.pen.icon(rect.center(), art, mix(theme.muted, ink, on));
            if response.clicked() {
                ui.ctx().send_viewport_cmd(command);
            }
            x -= 36.0;
        }
        x
    }

    /// The clock, the buttons for find, launcher and settings, and signs for
    /// anything unusual. `at` is their right end. Returns where they start.
    fn tools(&mut self, ui: &Ui, kit: &Kit, at: Pos2) -> f32 {
        let theme = kit.theme;
        let line = Rect::from_center_size(at - vec2(8.0, 0.0), vec2(kit.pen.px, 16.0));
        kit.pen.fill(line, 0, theme.line);
        let clock = platform::now();
        let time = format!("{:02}:{:02}", clock.hour, clock.minute);
        let time = kit.pen.text(at - vec2(22.0, 0.0), Align2::RIGHT_CENTER, time, kit.font(13.0), theme.muted);
        let mut x = time.left() - 10.0;
        let mut spot = || {
            x -= 34.0;
            Rect::from_center_size(pos2(x + 17.0, at.y), vec2(32.0, 28.0))
        };
        let buttons = [
            (icons::GEAR, "Settings", Action::Settings),
            (icons::COMMAND, "Launcher", Action::Launcher),
            (icons::SEARCH, "Find in the output", Action::Find),
        ];
        for (art, tip, action) in buttons {
            if kit.icon_button(spot(), tip, art, &self.tip(tip, action)).clicked() {
                self.run(ui.ctx(), action);
            }
        }
        let zoomed = self.tabs.get(self.active).is_some_and(|tab| tab.zoomed);
        let signs = [
            (self.is_admin, icons::SHIELD, "This window runs as administrator", None),
            (self.broadcast, icons::CAST, "Typing goes to every pane. Click to stop.", Some(Action::Broadcast)),
            (zoomed, icons::MAXIMIZE, "Other panes are hidden. Click to show them.", Some(Action::ZoomPane)),
        ];
        for (_, art, tip, action) in signs.into_iter().filter(|sign| sign.0) {
            let rect = spot();
            let response = kit.hit(rect, tip).on_hover_text(tip);
            kit.pen.icon(rect.center(), art, theme.accent);
            if let (true, Some(action)) = (response.clicked(), action) {
                self.run(ui.ctx(), action);
            }
        }
        x
    }

    /// Moves the window when dragged, and maximizes it when double-clicked.
    fn drag_area(&self, ui: &Ui, rect: Rect, id: &str) {
        let response = ui.interact(rect, ui.scope_id().with((id, "drag")), Sense::CLICK | Sense::DRAG);
        if response.double_clicked() {
            let maximized = ui.input(|input| input.viewport().maximized.unwrap_or(false));
            ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        } else if response.drag_started_by(PointerButton::Primary) {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
    }

    fn tab_row(&mut self, ui: &Ui, layout: &Layout, kit: &Kit, row: Rect) {
        let theme = kit.theme;
        // Tabs get narrower as there are more of them, down to their icon. When
        // even that doesn't fit, a part of them shows, with the active one in it.
        let room = (row.width() - 100.0).max(NARROW);
        let count = self.tabs.len();
        let wide = (room / count.max(1) as f32).clamp(NARROW, WIDE);
        let fitting = ((room / wide) as usize).clamp(1, count.max(1));
        let first = (self.active + 1).saturating_sub(fitting).min(count.saturating_sub(fitting));
        let last = count.min(first + fitting);
        let top = row.center().y - 16.0;
        let cell = |index: usize| Rect::from_min_size(pos2(row.left() + (index - first) as f32 * wide, top), vec2(wide, 32.0));

        // The mark of the active tab stretches as it moves: its front end runs
        // ahead of its back end.
        let x = cell(self.active.max(first)).left();
        let glide = |name: &str, seconds: f32| {
            let seconds = if self.config.motion == Motion::Off { 0.0 } else { seconds };
            ui.ctx().animate_value_with_time(ui.scope_id().with(name), x, seconds)
        };
        let (fast, slow) = (glide("front", 0.11), glide("back", 0.24));
        let mark = Rect::from_min_max(pos2(fast.min(slow), top), pos2(fast.max(slow) + wide - 4.0, top + 32.0));
        self.paint_glass(ui, layout, "active tab", mark, 4, Sort::Lens);
        let line =
            Rect::from_min_max(pos2(mark.left() + 10.0, mark.bottom() - kit.pen.px), pos2(mark.right() - 10.0, mark.bottom()));
        kit.pen.fill(line, 0, theme.accent);

        let mut moved = None;
        for index in first..last {
            if let Some(target) = self.tab_cell(ui, kit, cell(index).with_max_x(cell(index).right() - 4.0), index) {
                let target = ((target - row.left()) / wide).max(0.0) as usize + first;
                moved = Some((index, target.min(count - 1)));
            }
        }
        if let Some((from, to)) = moved {
            self.move_tab(from, to);
        }

        let end = row.left() + (last - first) as f32 * wide;
        let buttons = [(icons::PLUS, "New tab", Action::NewTab), (icons::DOWN, "Choose a shell", Action::PickProfile)];
        for (i, (art, tip, action)) in buttons.into_iter().enumerate() {
            let at = Rect::from_min_size(pos2(end + 2.0 + i as f32 * 32.0, row.center().y - 14.0), vec2(30.0, 28.0));
            if kit.icon_button(at, tip, art, &self.tip(tip, action)).clicked() {
                self.run(ui.ctx(), action);
            }
        }
        self.picker_at = end;
    }

    fn tip(&self, words: &str, action: Action) -> String {
        let keys = self.keymap.words(action);
        if keys.is_empty() { words.to_owned() } else { format!("{words}  {keys}") }
    }

    /// One tab. Returns where it is being dragged to.
    fn tab_cell(&mut self, ui: &Ui, kit: &Kit, cell: Rect, index: usize) -> Option<f32> {
        let theme = kit.theme;
        let active = index == self.active;
        let title = self.tab_title(index);
        let tab = &self.tabs[index];
        let pane = &self.panes[&tab.focus];
        let (color, unseen) = (tab.color, tab.unseen);
        let panes = tab.root.leaves();
        let slow = |run: &crate::session::Running| run.since.elapsed() > Duration::from_millis(600);
        let busy = panes.iter().any(|id| self.panes[id].session().is_some_and(|s| s.running.as_ref().is_some_and(slow)));
        let folder = pane.session().and_then(|session| session.folder.clone()).unwrap_or_default();
        let (art, tile) = pane.profile.icon();

        let response = ui.interact(cell, ui.scope_id().with(("tab", index)), Sense::CLICK | Sense::DRAG);
        // Also true over the tab's own close button.
        let near = ui.rect_contains_pointer(cell) && self.overlay.is_none();
        if !active {
            kit.pen.fill(cell, 4, fade(theme.text, 0.06 * kit.ease(("tab hover", index), near)));
        }
        let center = pos2(cell.left() + if cell.width() < 70.0 { cell.width() / 2.0 } else { 20.0 }, cell.center().y);
        kit.pen.art(center, art, |c| if c == b'b' { hex(tile) } else { Color32::WHITE });
        if let Some(color) = color {
            let line = Rect::from_min_size(cell.min + vec2(10.0, 0.0), vec2(cell.width() - 20.0, kit.pen.px));
            kit.pen.fill(line, 0, theme.ansi[color as usize]);
        }
        // A small light: working, or how it ended while you were away.
        let light = match unseen {
            Some(worked) => Some(if worked { theme.good } else { theme.bad }),
            None if busy && ((self.now - self.started).as_millis() / 440).is_multiple_of(2) => Some(theme.warn),
            None => None,
        };
        if let Some(light) = light {
            let spot = Rect::from_center_size(center + vec2(13.0, 8.0), vec2(8.0, 8.0));
            kit.pen.fill(spot.expand(2.0), 1, theme.surface);
            kit.pen.fill(spot, 1, light);
        }
        let closable = cell.width() > 120.0;
        if cell.width() >= 70.0 {
            let room = cell.width() - if closable { 70.0 } else { 46.0 };
            let ink = if active { theme.text } else { theme.muted };
            kit.pen.text_within(pos2(cell.left() + 40.0, cell.center().y), room, &title, kit.font(12.0), ink);
        }

        let more = if panes.len() > 1 { format!("\n{} panes", panes.len()) } else { String::new() };
        let folder = if folder.is_empty() { folder } else { format!("\n{folder}") };
        let response = response.on_hover_text(format!("{title}{folder}{more}"));
        let mut close = response.middle_clicked();
        if closable && near {
            let cross = Rect::from_center_size(cell.right_center() - vec2(17.0, 0.0), vec2(24.0, 24.0));
            close |= kit.icon_button(cross, &format!("close tab {index}"), icons::CLOSE, "").clicked();
        }
        if response.clicked() {
            self.go_to(index);
        }
        if response.secondary_clicked() {
            self.go_to(index);
            self.open(Overlay::TabMenu { tab: index, at: cell.left_bottom() });
        }
        if close {
            self.close(super::dialogs::Closing::Tab(index));
            return None;
        }
        response.interact_pointer_pos().filter(|_| response.dragged()).map(|at| at.x)
    }

    // ---- Milo's stage ----

    fn stage(&mut self, ui: &Ui, layout: &Layout) {
        let speech = self.speech();
        if layout.stage.height() <= 0.0 {
            // Without Milo, news still needs a place.
            if let Some(words) = speech.filter(|_| self.bubble.is_some() || self.store.problem.is_some()) {
                self.speech_box(ui, layout, layout.space.center_bottom() - vec2(0.0, 28.0), Align2::CENTER_CENTER, &words);
            }
            return;
        }
        let around = self.around();
        let act = self.milo.act(around, self.now);
        let stage = layout.stage;
        let size = vec2(WIDTH as f32, HEIGHT as f32) * layout.px;
        let way = stage.width() - size.x - 24.0;
        let seconds = ui.input(|input| input.stable_dt).min(0.05);
        let still = self.config.motion == Motion::Off;
        // He goes to where the work is, and runs up and down with errands.
        let turn = ((self.now - self.started).as_secs() / 7).is_multiple_of(2);
        let target = match around {
            Lasting::Idle | Lasting::Asking => 0.97,
            Lasting::Sleeping => 1.0,
            Lasting::Testing => 0.1,
            Lasting::Building => 0.45,
            Lasting::Reading => 0.8,
            Lasting::Agent => 0.7,
            Lasting::Remote => 0.6,
            Lasting::Running | Lasting::Fetching => {
                if turn {
                    0.85
                } else {
                    0.35
                }
            }
        };
        let lift = self.walk.step(target, way, seconds, still);
        let at = self.walk.at.unwrap_or(target);
        let ground = stage.bottom() - GROUND as f32 * layout.px;
        let snap = |v: f32| (v / layout.px).round() * layout.px;
        let corner = pos2(stage.left() + 12.0 + snap(at * way), ground - (HEIGHT as f32 - 1.0) * layout.px - snap(lift));
        let body = Rect::from_min_size(corner, size);

        let frame = if still { sprite::STILL } else { ((self.now - self.started).as_millis() / 110) as usize };
        let (act, flip): (Act, bool) = if self.walk.moving { ((Move::Run, act.1), self.walk.leftwards) } else { (act, false) };
        // He may jump out of the stage, in front of the panes.
        dinosaur(ui.painter(), corner, layout.px, act, frame, flip, &self.theme);

        let hit = body.shrink2(size * vec2(0.22, 0.12));
        let response = ui.interact(hit, ui.scope_id().with("milo"), Sense::CLICK);
        if response.hovered() {
            ui.set_cursor_icon(CursorIcon::PointingHand);
        }
        if response.clicked() {
            self.milo.pet(self.now);
            if self.milo.moment() == Some(Short::Dizzy) {
                self.say("Whoa. Everything is spinning.", 2.5);
            }
        }

        if let Some(words) = speech {
            let head = corner.y + size.y * 0.42;
            if body.center().x > stage.center().x {
                self.speech_box(ui, layout, pos2(body.left() + 2.0 * layout.px, head), Align2::RIGHT_CENTER, &words);
            } else {
                self.speech_box(ui, layout, pos2(body.right() - 3.0 * layout.px, head), Align2::LEFT_CENTER, &words);
            }
        }
    }

    /// What there is to say. News comes before the command that is running.
    fn speech(&mut self) -> Option<String> {
        if self.bubble.as_ref().is_some_and(|(_, until)| self.now > *until) {
            self.bubble = None;
        }
        if let Some((words, _)) = &self.bubble {
            return Some(words.clone());
        }
        if let Some(problem) = &self.store.problem {
            return Some(problem.clone());
        }
        if self.config.backdrop == Backdrop::Picture
            && let Some(problem) = self.scenery.problem()
        {
            return Some(format!("The background picture {problem}"));
        }
        let (run, progress) = self.running()?;
        let seconds = run.since.elapsed().as_secs();
        let time = if seconds < 60 { format!("{seconds} s") } else { format!("{} min {} s", seconds / 60, seconds % 60) };
        let far = progress.filter(|p| *p > 0).map_or_else(String::new, |p| format!(", {p}%"));
        Some(if run.command.is_empty() { format!("Working, {time}") } else { format!("{}, {time}{far}", run.command) })
    }

    fn speech_box(&self, ui: &Ui, layout: &Layout, at: Pos2, align: Align2, words: &str) {
        let kit = Kit::new(ui, &self.theme);
        let mut job = egui::text::LayoutJob::simple_singleline(words.to_owned(), kit.font(13.0), self.theme.text);
        job.wrap = egui::text::TextWrapping::truncate_at_width(layout.hole.width() * 0.6);
        let galley = kit.pen.painter.layout_job(job);
        let rect = align.anchor_size(at, galley.size() + vec2(24.0, 14.0));
        self.paint_glass(ui, layout, "bubble", rect, 4, Sort::Bubble);
        // The little tail that points at him.
        let px = kit.pen.px;
        let side = if align == Align2::RIGHT_CENTER { 1.0 } else { -1.0 };
        if align != Align2::CENTER_CENTER {
            let edge = if side > 0.0 { rect.right() } else { rect.left() };
            for (i, tall) in [5.0, 3.0, 1.0].into_iter().enumerate() {
                let center = pos2(edge + side * px * (i as f32 + 0.5 - 1.0), rect.center().y);
                kit.pen.fill(Rect::from_center_size(center, vec2(px, tall * px)), 0, fade(self.theme.text, 0.3));
            }
        }
        kit.pen.painter.galley(rect.min + vec2(12.0, 7.0), galley, self.theme.text);
    }
}

// ---- Milo's picture ----

/// The colour behind each letter of his picture.
fn ink(letter: u8, theme: &Theme) -> Color32 {
    let skin = &theme.milo;
    match letter {
        b'g' => skin.body,
        b'd' => skin.shade,
        b'l' => skin.belly,
        b's' => skin.spikes,
        b'e' => hex(0x14231b),
        b'w' => Color32::WHITE,
        b'c' => hex(0xf2a48f),
        b'm' => hex(0xb4524d),
        b'y' => hex(0xf0bd4a),
        b'b' => hex(0xcfe9f5),
        b'B' => hex(0x79b7df),
        b'p' => hex(0xf6f3e8),
        b'k' => hex(0x8d8f86),
        b't' => hex(0x98a4ad),
        b'T' => hex(0x6f7b84),
        b'r' => hex(0xe0635c),
        b'R' => hex(0xb8453f),
        b'n' => hex(0xa5764c),
        _ => hex(0x9a7be0),
    }
}

/// Draws him with his picture's corner at `corner`, and `px` per art pixel.
pub fn dinosaur(painter: &Painter, corner: Pos2, px: f32, (action, look): Act, frame: usize, flip: bool, theme: &Theme) {
    let grid = pose(action, frame, look);
    for (y, row) in grid.0.iter().enumerate() {
        let mut x = 0;
        while x < WIDTH {
            let start = x;
            while x < WIDTH && row[x] == row[start] {
                x += 1;
            }
            if row[start] != b'.' {
                let left = if flip { WIDTH - x } else { start };
                let min = corner + vec2(left as f32, y as f32) * px;
                painter.rect_filled(Rect::from_min_size(min, vec2((x - start) as f32, 1.0) * px), 0, ink(row[start], theme));
            }
        }
    }
}

/// His face alone, for small places.
fn face(pen: &Pen, center: Pos2, frame: usize, theme: &Theme) {
    let grid = pose(Move::Idle, frame, None);
    let rows: Vec<String> =
        (9..20).map(|y| String::from_utf8_lossy(&grid.0[y][8..24]).replace('s', if y > 17 { "." } else { "s" })).collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    pen.art(center, &rows, |letter| ink(letter, theme));
}

/// The icon in the taskbar and the title of the window.
pub fn app_icon() -> IconData {
    let picture = image::load_from_memory(include_bytes!("../../assets/veloci.png")).map(image::DynamicImage::into_rgba8);
    picture.map_or_else(
        |_| IconData::default(),
        |picture| IconData { width: picture.width(), height: picture.height(), rgba: picture.into_raw() },
    )
}

/// Lets you resize by dragging the window's edges.
pub fn resize_edges(ui: &Ui, window: Rect) {
    let (pointer, pressed, fixed) = ui.input(|input| {
        let viewport = input.viewport();
        let fixed = viewport.maximized.unwrap_or(false) || viewport.fullscreen.unwrap_or(false);
        (input.pointer.latest_pos(), input.pointer.primary_pressed(), fixed)
    });
    let Some(pointer) = pointer.filter(|p| !fixed && window.contains(*p)) else {
        return;
    };
    let left = pointer.x < window.left() + GRIP;
    let right = pointer.x > window.right() - GRIP;
    let top = pointer.y < window.top() + GRIP;
    let bottom = pointer.y > window.bottom() - GRIP;
    let (direction, icon) = match (left, right, top, bottom) {
        (true, _, true, _) => (ResizeDirection::NorthWest, CursorIcon::ResizeNorthWest),
        (_, true, true, _) => (ResizeDirection::NorthEast, CursorIcon::ResizeNorthEast),
        (true, _, _, true) => (ResizeDirection::SouthWest, CursorIcon::ResizeSouthWest),
        (_, true, _, true) => (ResizeDirection::SouthEast, CursorIcon::ResizeSouthEast),
        (true, ..) => (ResizeDirection::West, CursorIcon::ResizeWest),
        (_, true, ..) => (ResizeDirection::East, CursorIcon::ResizeEast),
        (_, _, true, _) => (ResizeDirection::North, CursorIcon::ResizeNorth),
        (.., true) => (ResizeDirection::South, CursorIcon::ResizeSouth),
        _ => return,
    };
    // Covers whatever is under the pointer, so that grabbing an edge doesn't
    // also select text or press a button.
    let cover = Rect::from_center_size(pointer, vec2(GRIP, GRIP) * 2.0);
    ui.interact(cover, ui.scope_id().with("edge"), Sense::CLICK | Sense::DRAG);
    ui.set_cursor_icon(icon);
    if pressed {
        ui.ctx().send_viewport_cmd(ViewportCommand::BeginResize(direction));
    }
}

pub fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// Where the find bar sits: the upper right of the focused pane.
pub fn find_spot(app: &App, layout: &Layout) -> Rect {
    let panes = app.tabs.get(app.active).map(|tab| tab.layout(layout.space, layout.gap).0).unwrap_or_default();
    let pane = panes.iter().find(|(id, _)| Some(*id) == app.focused_id()).map_or(layout.space, |(_, rect)| *rect);
    let width = (pane.width() - 24.0).min(380.0);
    Rect::from_min_size(pos2(pane.right() - width - 12.0, pane.top() + 12.0), vec2(width, 40.0))
}

/// Looks for the words again after they change.
pub fn search_again(app: &mut App, up: bool) {
    let Some(id) = app.focused_id() else { return };
    let Some(find) = &mut app.find else { return };
    find.pane = Some(id);
    if let (Some(search), Some(session)) = (&mut find.search, app.panes.get(&id).and_then(Pane::session)) {
        view::find_next(session, search, up);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_digits() {
        assert_eq!([thousands(7), thousands(1234), thousands(1_234_567)], ["7", "1,234", "1,234,567"]);
    }

    #[test]
    fn a_walk_ends_on_the_ground_at_its_goal() {
        let mut walk = Walk::default();
        walk.step(0.9, 800.0, 0.016, false);
        let mut highest: f32 = 0.0;
        for _ in 0..600 {
            highest = highest.max(walk.step(0.1, 800.0, 0.016, false));
        }
        assert!(highest > 15.0);
        assert!(!walk.moving);
        assert!((walk.at.unwrap() - 0.1).abs() < 0.01);
    }
}
