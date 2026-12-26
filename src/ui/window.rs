//! The window around the terminal: the scenery behind the text, and a thin frame
//! of glass. Your tabs, the dock and all panels grow out of that frame, as in
//! Caelestia, and Milo walks along its lower edge.
//!
//! The window is "frameless": Windows draws nothing, so dragging, resizing and
//! the three buttons are handled here.

use std::path::Path;
use std::time::{Duration, Instant};

use alacritty_terminal::grid::Scroll;
use alacritty_terminal::term::TermMode;
use eframe::egui::{
    self, Align2, Color32, CursorIcon, IconData, Id, Painter, PointerButton, Pos2, Rect, ResizeDirection, Sense, Ui, UiBuilder,
    Vec2, ViewportCommand, pos2, vec2,
};

use super::glass::{Frame, RIPPLE, Room, SWEEP, Sort};
use super::icons;
use super::kit::{Kit, Pen, Tip, art_pixel, progress_line, tip};
use super::sky::{METEOR, Sky, glow};
use crate::actions::Action;
use crate::app::{App, Overlay, Pane};
use crate::config::{Backdrop, MiloSize, Motion};
use crate::milo::mood::{Act, Lasting, Short, is_job, random};
use crate::milo::sprite::{self, HEIGHT, Move, WIDTH, pose};
use crate::milo::walk::{Gait, VAULT, Whim};
use crate::panes::PaneId;
use crate::theme::{Theme, fade, hex, mix};
use crate::{platform, view};

/// Thickness of the frame, and how round its opening is.
const FRAME: f32 = 9.0;
const OPENING: f32 = 20.0;
/// Room for the tabs, from the frame's inner edge down.
const TOP: f32 = 54.0;
/// How far the dock and the signs next to it stand up from the bottom.
const DOCK: f32 = 52.0;
const STATUS: f32 = 40.0;
/// Panels go on this far outside the window, so that they never come loose.
const BEYOND: f32 = 60.0;
/// Corner size of panels that float.
pub const ROUND: f32 = 14.0;
/// Rows of art pixels that Milo needs, without his tallest hats.
const MILO: f32 = 23.0;
/// How close to the window's edge counts as grabbing it to resize.
const GRIP: f32 = 5.0;
/// A window button's width.
const CELL: f32 = 36.0;

/// Something to show at the top for a moment.
#[derive(Clone)]
pub struct Notice {
    pub words: String,
    pub time: String,
    /// How far along it is, from 0 to 1, if we know.
    pub part: Option<f32>,
    /// Whether it worked, once it has ended.
    pub ended: Option<bool>,
}

/// Eases in and out.
fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// Where everything goes.
pub struct Layout {
    pub window: Rect,
    /// Everything inside the frame, and how thick that is.
    pub hole: Rect,
    pub frame: f32,
    /// The part of it for the panes.
    pub space: Rect,
    pub gap: f32,
    /// Where Milo walks. Empty when he is hidden.
    pub stage: Rect,
    /// An art pixel of Milo.
    pub px: f32,
}

impl App {
    pub fn layout(&self, ui: &Ui, window: Rect) -> Layout {
        let scale = ui.ctx().pixels_per_point();
        let small = self.config.milo == MiloSize::Small || window.height() < 560.0;
        let px = art_pixel(scale, if small { 2.0 } else { 2.5 });
        let frame = if self.focus_mode { 0.0 } else { FRAME };
        let hole = window.shrink(frame);
        let milo = self.config.milo != MiloSize::Off && !self.focus_mode;
        let (top, bottom) = match (self.focus_mode, milo) {
            (true, _) => (0.0, 0.0),
            (_, true) => (TOP - FRAME, DOCK - FRAME + MILO * px),
            _ => (TOP - FRAME, DOCK - FRAME + 6.0),
        };
        let split = self.tabs.get(self.active).is_some_and(|tab| !tab.zoomed && tab.root.leaves().len() > 1);
        // One shell fills the window from edge to edge. Several get some air.
        let gap = if split { 6.0 } else { 0.0 };
        let space = Rect::from_min_max(hole.min + vec2(gap, top + gap), hole.max - vec2(gap, bottom.max(gap)));
        let high = if milo { DOCK + MILO * px } else { 0.0 };
        let stage = Rect::from_min_max(pos2(window.left(), window.bottom() - high), window.max);
        Layout { window, hole, frame, space, gap, stage, px }
    }

    /// The frame in its final shape, once everything has said where it is.
    pub fn frame_shape(&mut self, ui: &Ui, layout: &Layout) -> egui::Shape {
        let parts = std::mem::take(&mut self.parts);
        self.floors.clone_from(&parts);
        if self.focus_mode && parts.is_empty() {
            return egui::Shape::Noop;
        }
        let (hole, round) = if self.focus_mode { (layout.window.expand(BEYOND), 0.0) } else { (layout.hole, OPENING) };
        Kit::new(ui, &self.theme)
            .frame(layout.window, Frame { hole, round, parts, shade: if self.theme.light { 0.1 } else { 0.3 } })
    }

    pub fn paint_backdrop(&mut self, ui: &Ui, layout: &Layout) {
        let scene = layout.window;
        let still = self.config.motion == Motion::Off;
        self.scene =
            ui.ctx().animate_bool_with_time(Id::unique("background"), self.config.background, if still { 0.0 } else { 0.4 });
        let kind = self.behind();
        if kind == Backdrop::Picture {
            self.scenery.update(ui.ctx(), scene.size(), layout.px, &self.config.picture, self.config.pixelate_picture);
        }
        let config = &self.config;

        let pen = Pen::new(ui);
        // The body of the glass, in the shell's own colour. What is missing from
        // it is filled in by Windows with your blurred desktop.
        let t = &self.theme;
        let through = config.glass / 100.0 * if t.light { 0.38 } else { 0.4 };
        // Clearer towards the top and the bottom edge, and calmest where the text is.
        let mut body = egui::Mesh::default();
        for (part, clear) in [(0.0, 1.3), (0.22, 0.85), (0.7, 0.85), (1.0, 1.15)] {
            let y = scene.top() + scene.height() * part;
            let color = fade(t.glass(), 1.0 - (through * clear).min(1.0));
            for x in [scene.left(), scene.right()] {
                body.colored_vertex(pos2(x, y), color);
            }
        }
        for i in [0, 2, 4] {
            body.add_triangle(i, i + 1, i + 2);
            body.add_triangle(i + 1, i + 2, i + 3);
        }
        pen.painter.add(egui::Shape::mesh(body));
        if let Some((texture, whole)) = self.scenery.sharp(scene, layout.px, kind, config.pixelate_picture) {
            self.paint_scene(ui, layout, texture, whole);
        } else if kind != Backdrop::Plain {
            self.paint_sky(ui, scene);
        }
    }

    fn paint_sky(&mut self, ui: &Ui, scene: Rect) {
        let moving = self.config.motion != Motion::Off;
        let since = |at: Instant| (self.now - at).as_secs_f32() / METEOR;
        self.meteor = self.meteor.filter(|(at, _)| since(*at) < 1.0 && moving);
        if moving && self.now >= self.next_meteor && ui.input(|input| input.focused) {
            let luck = random() as u32;
            self.meteor = Some((self.now, luck >> 8));
            self.next_meteor = self.now + Duration::from_secs(20 + luck as u64 % 40);
        }
        if self.meteor.is_some() {
            ui.ctx().request_repaint();
        }
        let shift = if moving { (self.light - scene.center()) * -0.012 } else { vec2(0.0, 0.0) };
        Sky {
            theme: &self.theme,
            on: (self.config.scenery / 100.0 * 2.6).min(1.0) * self.scene,
            time: if moving { (self.now - self.started).as_secs_f32() } else { 0.0 },
            shift: shift.clamp(vec2(-14.0, -14.0), vec2(14.0, 14.0)),
            meteor: self.meteor.map(|(at, way)| (since(at), way)),
        }
        .paint(ui.painter(), scene);
    }

    /// Lays your picture over the glass, faint enough to stay behind the text.
    /// Towards the bottom, where Milo lives and no text comes, it gets stronger.
    fn paint_scene(&self, ui: &Ui, layout: &Layout, texture: egui::TextureId, whole: Rect) {
        let shown = self.config.scenery / 100.0 * self.scene;
        let color = |shown: f32| Color32::from_white_alpha((shown.min(1.0) * 255.0) as u8);
        let window = layout.window;
        let (behind_text, ground) = (color(shown * 0.6), color((shown * 1.5).min(0.92)));
        let turn = if layout.stage.height() > 0.0 { layout.stage.top() - 110.0 } else { window.bottom() };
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

    /// Tells all glass in this frame about the light and the ripples.
    pub fn prepare_glass(&mut self, ui: &Ui, layout: &Layout) {
        self.move_light(ui, layout);
        let still = self.config.motion == Motion::Off;
        let clicked = ui.input(|input| if input.pointer.any_pressed() { input.pointer.interact_pos() } else { None });
        if let Some(at) = clicked.filter(|_| !still) {
            self.ripples.push((at, self.now));
        }
        let since = |at: Instant| (self.now - at).as_secs_f32();
        self.ripples.retain(|(_, at)| since(*at) < RIPPLE);
        self.sweep = self.sweep.filter(|at| since(*at) < SWEEP && !still);
        let room = Room {
            glass: self.glass.clone(),
            light: self.light,
            ripples: self.ripples.iter().map(|(at, when)| (*at, since(*when))).collect(),
            sweep: self.sweep.map(|at| since(at) / SWEEP),
            opening: (self.overlay.is_some() && !still)
                .then(|| since(self.opened) / SWEEP)
                .filter(|part| *part < 1.0 && !self.closing),
            still,
        };
        if !room.ripples.is_empty() || room.sweep.is_some() || room.opening.is_some() {
            ui.ctx().request_repaint();
        }
        ui.ctx().data_mut(|data| data.insert_temp(Id::NULL, room));
    }

    /// The panel that pop-ups are made of.
    pub fn sheet(&self, ui: &Ui, layout: &Layout, rect: Rect) {
        // Without the graphics card, a picture that was blurred beforehand helps.
        if !self.glass.works()
            && let Some((texture, whole)) = self.scenery.frost(layout.window, layout.px, self.behind())
        {
            Pen::new(ui).picture(rect, ROUND, texture, whole);
        }
        Kit::new(ui, &self.theme).glass("sheet", rect, ROUND, Sort::Sheet);
    }

    /// Words next to whatever the mouse is on.
    pub fn show_tip(&self, ui: &Ui, layout: &Layout) {
        let Some(tip) = Tip::now(ui) else { return };
        let kit = Kit::new(ui, &self.theme);
        let galley = kit.pen.painter.layout(tip.words, kit.font(12.0), self.theme.text, 360.0);
        let size = galley.size() + vec2(22.0, 14.0);
        let window = layout.window.shrink(6.0);
        let below = tip.beside.bottom() + 8.0;
        let top = if below + size.y > window.bottom() { tip.beside.top() - 8.0 - size.y } else { below };
        let left = (tip.beside.center().x - size.x / 2.0).min(window.right() - size.x).max(window.left());
        let rect = Rect::from_min_size(pos2(left, top), size);
        kit.glass("tip", rect, 8.0, Sort::Bubble);
        kit.pen.painter.galley(rect.min + vec2(11.0, 7.0), galley, self.theme.text);
    }

    /// The edge of a pane in a split tab. The scenery bends along it.
    pub fn pane_edge(&self, ui: &Ui, id: PaneId, rect: Rect, marked: bool) {
        Kit::new(ui, &self.theme).glass(("pane", id), rect, ROUND, Sort::Pane(marked));
    }

    /// What is drawn over a pane: its progress, and how far you scrolled back.
    pub fn pane_marks(&mut self, ui: &Ui, rect: Rect, id: PaneId) {
        let theme = self.theme.clone();
        let kit = Kit::new(ui, &theme);
        let Some(session) = self.panes.get(&id).and_then(Pane::session) else { return };
        // With cards, the command's own card shows this.
        if let Some(progress) = session.progress.filter(|_| !self.config.cards) {
            let inner = rect.shrink2(vec2(ROUND, 0.0));
            let line = Rect::from_min_size(inner.min, vec2(inner.width() * progress as f32 / 100.0, 2.0));
            kit.pen.fill(line, 0.0, theme.accent);
        }
        let back = session.term.lock().grid().display_offset();
        if back > 0 {
            let words = if back == 1 { "1 line back".to_owned() } else { format!("{} lines back", thousands(back)) };
            let font = kit.font(12.0);
            let width = kit.pen.painter.layout_no_wrap(words.clone(), font, theme.text).size().x + 44.0;
            let pill = Rect::from_min_size(rect.max - vec2(width + 12.0, 38.0), vec2(width, 26.0));
            let response = kit.hit(pill, ("back", id));
            tip(&response, "Go to the newest output");
            kit.glass(("back glass", id), pill, 8.0, Sort::Bubble);
            let on = kit.ease(("back hover", id), response.hovered());
            kit.pen.painter.add(kit.slab(("back gel", id), pill, 8.0, Sort::Gel(theme.accent, 0.85), on));
            let ink = mix(theme.text, theme.on_accent, on);
            kit.pen.text(pill.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, words, kit.font(12.0), ink);
            kit.pen.icon(pill.right_center() - vec2(17.0, 0.0), icons::DOWN, 18.0, ink);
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

    // ---- The frame, and what grows out of it ----

    /// A panel that is part of the frame. The part of it beyond the window's
    /// edge isn't seen.
    pub fn attach(&mut self, rect: Rect, round: f32) {
        self.parts.push((rect, round));
    }

    /// A panel that drops from the middle of the top edge. Returns where its
    /// content goes.
    pub fn drop_down(&mut self, ui: &Ui, layout: &Layout, size: Vec2, come: f32, name: &str) -> Rect {
        let size = vec2(size.x.min(layout.window.width() - 2.0 * FRAME), size.y + layout.frame);
        let corner = pos2(layout.window.center().x - size.x / 2.0, layout.window.top() - (1.0 - come) * (size.y + 30.0));
        let rect = Rect::from_min_size(corner, size);
        // Clicks on the panel aren't clicks beside it.
        Kit::new(ui, &self.theme).hit(rect, name);
        self.attach(rect.with_min_y(rect.top() - BEYOND), 24.0);
        rect.with_min_y(rect.top() + layout.frame * 0.4)
    }

    /// How far a panel has come that takes the place of the tabs, the dock or
    /// the signs at the lower right.
    fn covered(&self, by: fn(&Overlay) -> bool) -> f32 {
        if self.overlay.as_ref().is_some_and(by) { self.shown } else { 0.0 }
    }

    pub fn paint_window(&mut self, ui: &mut Ui, layout: &Layout) {
        if self.focus_mode {
            return;
        }
        self.drag_area(ui, layout.window.with_max_y(layout.hole.top() + TOP), "top");
        let part = |ui: &mut Ui, name: &str, gone: f32| {
            let mut part = ui.new_child(UiBuilder::new().id_salt(name).max_rect(layout.window));
            part.multiply_opacity((1.0 - gone * 3.0).max(0.0));
            part
        };
        self.corners(ui, layout);
        let tabs = self.covered(|o| !matches!(o, Overlay::Launcher(_) | Overlay::Settings(_) | Overlay::TabMenu { .. }));
        if tabs < 0.34 {
            self.top_part(&mut part(ui, "tabs", tabs), layout, tabs);
        }
        let dock = self.covered(|o| matches!(o, Overlay::Launcher(_)));
        if dock < 0.34 {
            self.dock(&part(ui, "dock", dock), layout, dock);
        }
        let status = self.covered(|o| matches!(o, Overlay::Settings(_)));
        // The launcher needs all of a narrow window.
        let status = if layout.window.width() < 940.0 { status.max(dock) } else { status };
        if status < 0.34 {
            self.status(&part(ui, "status", status), layout, status);
        }
        self.stage(ui, layout);
    }

    /// The clock at the left, and the window's buttons at the right.
    fn corners(&mut self, ui: &Ui, layout: &Layout) {
        let theme = self.theme.clone();
        let kit = Kit::new(ui, &theme);
        let window = layout.window;
        let clock = platform::now();
        let time = format!("{:02}:{:02}", clock.hour, clock.minute);
        let spot = Rect::from_min_size(window.min + vec2(FRAME + 6.0, FRAME), vec2(58.0, 38.0));
        let response = kit.hit(spot, "clock");
        tip(&response, &format!("{}\n{}", clock.date, self.tip("Dashboard", Action::Dashboard)));
        let ink = mix(theme.muted, theme.text, kit.ease("clock hover", response.hovered()));
        kit.pen.text(spot.center(), Align2::CENTER_CENTER, time, kit.font(14.0), ink);
        if response.clicked() {
            self.run(ui.ctx(), Action::Dashboard);
        }

        let maximized = ui.input(|input| input.viewport().maximized.unwrap_or(false));
        let (middle, words) = if maximized { (icons::RESTORE, "Restore") } else { (icons::MAXIMIZE, "Maximize") };
        let buttons = [
            ("Minimize", icons::MINIMIZE, ViewportCommand::Minimized(true)),
            (words, middle, ViewportCommand::Maximized(!maximized)),
            ("Close", icons::CLOSE, ViewportCommand::Close),
        ];
        let start = window.right() - 8.0 - buttons.len() as f32 * CELL;
        self.attach(
            Rect::from_min_max(pos2(start - 8.0, window.top() - BEYOND), pos2(window.right() + BEYOND, window.top() + 44.0)),
            16.0,
        );
        let (drop, red) = (ui.painter().add(egui::Shape::Noop), ui.painter().add(egui::Shape::Noop));
        let (mut near, mut closing) = (None, None);
        for (i, (name, art, command)) in buttons.into_iter().enumerate() {
            let rect = Rect::from_min_size(pos2(start + i as f32 * CELL, window.top() + 6.0), vec2(CELL, 32.0));
            let response = kit.bare_button(rect, name, art, "");
            if response.hovered() {
                *(if i == 2 { &mut closing } else { &mut near }) = Some(rect.shrink(1.0));
            }
            if response.clicked() {
                ui.ctx().send_viewport_cmd(command);
            }
        }
        ui.painter().set(drop, kit.drop("window drop", near, 10.0, Sort::Lens));
        ui.painter().set(red, kit.drop("close drop", closing, 10.0, Sort::Gel(hex(0xc94a52), 0.85)));
    }

    /// The buttons you use most, and signs for anything unusual, where Milo walks.
    fn dock(&mut self, ui: &Ui, layout: &Layout, gone: f32) {
        let theme = self.theme.clone();
        let kit = Kit::new(ui, &theme);
        let (scenery, words) = if self.config.background {
            (icons::SCENERY, "Turn the background off")
        } else {
            (icons::SCENERY_OFF, "Turn the background on")
        };
        let zoomed = self.tabs.get(self.active).is_some_and(|tab| tab.zoomed);
        // The signs are only there when they mean something.
        let all = [
            (true, false, icons::LAUNCHER, "Launcher", Some(Action::Launcher)),
            (true, false, icons::SPLIT_RIGHT, "Split pane", Some(Action::SplitAuto)),
            (true, false, icons::SEARCH, "Find in the output", Some(Action::Find)),
            (true, false, scenery, words, Some(Action::ToggleScenery)),
            (true, false, icons::SETTINGS, "Settings", Some(Action::Settings)),
            (self.is_admin, true, icons::SHIELD, "This window runs as administrator", None),
            (self.broadcast, true, icons::CAST, "Typing goes to every pane. Click to stop.", Some(Action::Broadcast)),
            (zoomed, true, icons::EYE_OFF, "Other panes are hidden. Click to show them.", Some(Action::ZoomPane)),
        ];
        let shown: Vec<_> = all.into_iter().filter(|button| button.0).collect();
        const WIDE: f32 = 46.0;
        let width = self.glide(ui, "dock width", shown.len() as f32 * WIDE + 14.0);
        let bottom = layout.window.bottom();
        let top = bottom - DOCK * (1.0 - gone);
        let center = layout.window.center().x;
        self.attach(Rect::from_min_max(pos2(center - width / 2.0, top), pos2(center + width / 2.0, bottom + BEYOND)), 20.0);

        let start = center - shown.len() as f32 * WIDE / 2.0;
        let drop = ui.painter().add(egui::Shape::Noop);
        let mut near = None;
        for (i, (_, sign, art, words, action)) in shown.into_iter().enumerate() {
            let rect = Rect::from_min_size(pos2(start + i as f32 * WIDE, top + 7.0), vec2(WIDE, 38.0)).shrink2(vec2(2.0, 0.0));
            let tip = action.map_or_else(|| words.to_owned(), |action| self.tip(words, action));
            let response = kit.bare_button(rect, words, art, &tip);
            if sign {
                kit.pen.painter.circle_filled(rect.right_top() + vec2(-9.0, 9.0), 2.5, theme.warn);
            }
            if response.hovered() {
                near = Some(rect);
            }
            if let (true, Some(action)) = (response.clicked(), action) {
                self.run(ui.ctx(), action);
            }
        }
        ui.painter().set(drop, kit.drop("dock drop", near, 13.0, Sort::Lens));
    }

    /// Where you are: the folder and the git branch.
    fn status(&mut self, ui: &Ui, layout: &Layout, gone: f32) {
        let folder = self.focused().and_then(Pane::session).and_then(|session| session.folder.clone()).unwrap_or_default();
        if self.branch.0 != folder || self.now - self.branch.1 > Duration::from_secs(2) {
            self.branch = (folder.clone(), self.now, branch_of(&folder));
        }
        let theme = self.theme.clone();
        let kit = Kit::new(ui, &theme);
        let mut signs = Vec::new();
        if !folder.is_empty() {
            let name = folder.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or("").to_owned();
            let name = if name.is_empty() { folder.clone() } else { name };
            signs.push((icons::FOLDER, name, folder.clone(), format!("{folder}\nClick to copy")));
        }
        if let Some(branch) = self.branch.2.as_ref().filter(|_| !folder.is_empty()) {
            signs.push((icons::BRANCH, branch.clone(), branch.clone(), format!("On the git branch {branch}\nClick to copy")));
        }
        const ICON: f32 = 17.0;
        let short = |words: String| {
            if words.chars().count() > 26 { words.chars().take(25).chain(['…']).collect() } else { words }
        };
        let mut all: Vec<_> = signs
            .into_iter()
            .map(|(art, words, whole, more)| {
                (art, kit.pen.painter.layout_no_wrap(short(words), kit.font(13.5), theme.text), whole, more)
            })
            .collect();
        // Only as much as fits beside the dock.
        let room = layout.window.width() / 2.0 - 190.0;
        let needed = |all: &[(icons::Icon, _, _, _)]| {
            all.iter().map(|sign: &(_, std::sync::Arc<egui::Galley>, String, String)| sign.1.size().x + ICON + 27.0).sum::<f32>()
        };
        while needed(&all) > room && !all.is_empty() {
            all.pop();
        }
        let width = self.glide(ui, "status width", if all.is_empty() { 0.0 } else { needed(&all) + 20.0 }) * (1.0 - gone);
        if width < 2.0 {
            return;
        }
        let (right, bottom) = (layout.window.right(), layout.window.bottom());
        self.attach(Rect::from_min_max(pos2(right - width, bottom - STATUS), pos2(right + BEYOND, bottom + BEYOND)), 18.0);
        let mut x = right - width + 12.0;
        for (i, (art, galley, whole, more)) in all.into_iter().enumerate() {
            let rect = Rect::from_min_size(pos2(x, bottom - STATUS + 5.0), vec2(galley.size().x + ICON + 27.0, 30.0));
            let response = kit.hit(rect, ("status", i));
            tip(&response, &more);
            let near = kit.ease(("status hover", i), response.hovered());
            let ink = mix(mix(theme.muted, theme.text, 0.5), theme.text, near);
            kit.pen.icon(rect.left_center() + vec2(8.0 + ICON / 2.0, 0.0), art, ICON, ink);
            let at = pos2(rect.left() + ICON + 15.0, rect.center().y - galley.size().y / 2.0);
            kit.pen.painter.galley_with_override_text_color(at, galley, ink);
            if response.clicked() {
                self.set_clipboard(whole);
                self.say("Copied.", 1.5);
            }
            x = rect.right();
        }
    }

    /// Moves the window when dragged, and maximizes it when double-clicked.
    fn drag_area(&self, ui: &Ui, rect: Rect, id: &str) {
        let response = ui.interact(rect, ui.scope_id().with(id), Sense::CLICK | Sense::DRAG);
        if response.drag_started_by(PointerButton::Primary) {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if response.double_clicked() {
            let maximized = ui.input(|input| input.viewport().maximized.unwrap_or(false));
            ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        }
    }

    /// Follows `value`, a moment behind.
    fn glide(&self, ui: &Ui, name: &str, value: f32) -> f32 {
        let seconds = if self.config.motion == Motion::Off { 0.0 } else { 0.16 };
        ui.ctx().animate_value_with_time(ui.scope_id().with(name), value, seconds)
    }

    // ---- The part at the top: your tabs, or news ----

    fn top_part(&mut self, ui: &mut Ui, layout: &Layout, gone: f32) {
        // How big the tabs are. The active one has its name, the others only
        // their sign. When that doesn't fit, some of them wait out of sight.
        let kit_theme = self.theme.clone();
        let kit = Kit::new(ui, &kit_theme);
        const SMALL: f32 = 42.0;
        const ENDS: f32 = 78.0;
        let window = layout.window;
        let room = (window.width() - 2.0 * (3.0 * CELL + 34.0) - ENDS).max(120.0);
        let count = self.tabs.len();
        let title = self.tab_title(self.active);
        let words = kit.pen.painter.layout_no_wrap(title, kit.font(14.0), kit_theme.text).size().x.min(230.0);
        let near = ui.input(|input| input.pointer.latest_pos()).is_some_and(|at| at.y < window.top() + TOP + 40.0);
        let wide = (words + 56.0).min(room - if count > 1 { SMALL } else { 0.0 }).max(SMALL);
        let wide = self.glide(ui, "active width", wide);
        let others = (((room - wide) / SMALL) as usize).min(count.saturating_sub(1));
        let first = (self.active + 1).saturating_sub(others + 1).min(count.saturating_sub(others + 1));
        let last = (first + others + 1).min(count);
        let row = wide + others as f32 * SMALL;

        let news = self.news();
        let wanted = news.is_some() && !(near && ui.input(|input| input.pointer.has_pointer())) && gone == 0.0;
        self.island = ui.ctx().animate_bool_with_time(
            Id::unique("island"),
            wanted,
            if self.config.motion == Motion::Off { 0.0 } else { 0.28 },
        );
        let on = smooth(self.island);
        let width = self.glide(ui, "tabs width", row + ENDS);
        let size = vec2(width, TOP - 6.0) * (1.0 - on) + vec2(430.0_f32.min(window.width() - 40.0), 98.0) * on;
        let center = window.center().x;
        let top = window.top() - gone * TOP;
        let rect = Rect::from_min_size(pos2(center - size.x / 2.0, top), size);
        self.attach(rect.with_min_y(rect.top() - BEYOND), 20.0 + 4.0 * on);
        if let (true, Some(news)) = (on > 0.02, news.or_else(|| self.last_news.clone())) {
            self.show_news(ui, rect, &news, on);
            self.last_news = Some(news);
        }
        if on > 0.4 {
            return;
        }

        let mut ui = ui.new_child(UiBuilder::new().id_salt("row").max_rect(window));
        ui.multiply_opacity(1.0 - on * 2.5);
        // While the glass still grows, nothing sticks out of it.
        ui.set_clip_rect(rect.shrink2(vec2(6.0, 0.0)));
        let kit = Kit::new(&ui, &kit_theme);
        let left = center - (row + ENDS) / 2.0 + 8.0;
        let cell = |index: usize| {
            let before = (index - first) as f32 * SMALL + if index > self.active { wide - SMALL } else { 0.0 };
            let width = if index == self.active { wide } else { SMALL };
            Rect::from_min_size(pos2(left + before, top + 8.0), vec2(width - 2.0, 36.0))
        };
        let cells: Vec<Rect> = (first..last).map(cell).collect();
        kit.pen.painter.add(kit.drop("active tab", cells.get(self.active - first).copied(), 12.0, Sort::Lens));
        let mut moved = None;
        for (rect, index) in cells.iter().zip(first..last) {
            if let Some(x) = self.tab_cell(&ui, &kit, *rect, index) {
                // Past the middle of its neighbour, they change places.
                let beside = |other: usize| other.checked_sub(first).and_then(|i| cells.get(i)).map(|cell| cell.center().x);
                if beside(index + 1).is_some_and(|middle| x > middle) {
                    moved = Some((index, index + 1));
                } else if index > 0 && beside(index - 1).is_some_and(|middle| x < middle) {
                    moved = Some((index, index - 1));
                }
            }
        }
        if let Some((from, to)) = moved {
            self.move_tab(from, to);
        }
        let end = left + row;
        let buttons =
            [(icons::PLUS, "New tab", Action::NewTab, 34.0), (icons::DOWN, "Choose a shell", Action::PickProfile, 26.0)];
        let mut x = end + 1.0;
        for (art, words, action, wide) in buttons {
            let at = Rect::from_min_size(pos2(x, top + 9.0), vec2(wide, 34.0));
            if kit.icon_button(at, words, art, &self.tip(words, action)).clicked() {
                self.run(ui.ctx(), action);
            }
            x += wide;
        }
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
        let sign = pane.profile.sign();

        let response = ui.interact(cell, ui.scope_id().with(("tab", index)), Sense::CLICK | Sense::DRAG);
        // Also true over the tab's own close button.
        let near = ui.rect_contains_pointer(cell) && self.overlay.is_none();
        let over = kit.ease(("tab hover", index), near);
        if !active {
            kit.pen.fill(cell, 12.0, fade(theme.text, 0.06 * over));
        }
        let named = active && cell.width() >= 70.0;
        let center = pos2(if named { cell.left() + 23.0 } else { cell.center().x }, cell.center().y);
        let ink = if active { theme.accent } else { mix(theme.muted, theme.text, over) };
        kit.pen.sign(center, sign, ink);
        if let Some(color) = color {
            let line = Rect::from_center_size(cell.center_bottom() - vec2(0.0, 3.0), vec2(cell.width().min(60.0) - 22.0, 2.0));
            kit.pen.fill(line, 1.0, theme.ansi[color as usize]);
        }
        // A small light: working, or how it ended while you were away.
        let light = match unseen {
            Some(worked) => Some(if worked { theme.good } else { theme.bad }),
            None if busy && !active => Some(theme.warn),
            None => None,
        };
        if let Some(light) = light {
            let pulse = if unseen.is_some() { 1.0 } else { 0.65 + 0.35 * ((self.now - self.started).as_secs_f32() * 4.0).sin() };
            kit.pen.painter.circle_filled(cell.right_top() + vec2(-9.0, 9.0), 3.0, fade(light, pulse));
        }
        if named {
            let room = cell.width() - 52.0 - 14.0 * over;
            kit.pen.text_within(pos2(cell.left() + 41.0, cell.center().y), room, &title, kit.font(14.0), theme.text);
        }

        let more = if panes.len() > 1 { format!("\n{} panes", panes.len()) } else { String::new() };
        let folder = if folder.is_empty() { folder } else { format!("\n{folder}") };
        tip(&response, &format!("{title}{folder}{more}"));
        let mut close = response.middle_clicked();
        if named && near && cell.width() > 90.0 {
            let cross = Rect::from_center_size(cell.right_center() - vec2(16.0, 0.0), vec2(24.0, 24.0));
            close |= kit.icon_button(cross, "close tab", icons::CLOSE, "").clicked();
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

    /// What takes the place of the tabs for a moment: a long command in front of
    /// you, or how one ended.
    fn news(&mut self) -> Option<Notice> {
        self.notice = self.notice.take().filter(|(_, until)| self.now < *until);
        if let Some((notice, _)) = &self.notice {
            return Some(notice.clone());
        }
        let session = self.focused()?.session()?;
        let run = session.running.as_ref()?;
        let since = run.since.elapsed();
        // With several tabs, those are more use up there. Without knowing how far
        // it is, there is soon nothing new to see.
        let worth_it = self.tabs.len() == 1 && (session.progress.is_some() || since < Duration::from_secs(12));
        let full_screen = session.term.lock().mode().contains(TermMode::ALT_SCREEN);
        (worth_it && is_job(&run.command) && !full_screen && since > Duration::from_secs(2) && !run.command.is_empty()).then(
            || Notice {
                words: run.command.clone(),
                time: view::clock_words(since),
                part: session.progress.map(|percent| percent as f32 / 100.0),
                ended: None,
            },
        )
    }

    fn show_news(&mut self, ui: &mut Ui, rect: Rect, news: &Notice, on: f32) {
        let mut ui = ui.new_child(UiBuilder::new().id_salt("news").max_rect(rect));
        ui.set_clip_rect(rect.shrink(2.0));
        ui.multiply_opacity((on * 2.0 - 1.0).max(0.0));
        let theme = self.theme.clone();
        let kit = Kit::new(&ui, &theme);
        let color = match news.ended {
            Some(false) => theme.bad,
            _ => theme.accent,
        };
        let left = if self.config.milo == MiloSize::Off { rect.left() + 28.0 } else { rect.left() + 152.0 };
        let right = rect.right() - 30.0;
        let time = kit.pen.text(pos2(right, rect.top() + 42.0), Align2::RIGHT_CENTER, &news.time, kit.font(14.0), theme.muted);
        kit.pen.text_within(pos2(left, rect.top() + 42.0), time.left() - left - 16.0, &news.words, kit.font(16.0), theme.text);
        let line = Rect::from_min_max(pos2(left, rect.top() + 63.0), pos2(right, rect.top() + 67.0));
        progress_line(&ui, line, news.ended.map_or(news.part, |_| Some(1.0)), color, &theme);
        if self.config.milo == MiloSize::Off {
            return;
        }
        // Milo has come up to look after it, landing from above.
        let px = art_pixel(ui.ctx().pixels_per_point(), 3.0);
        let around = self.around();
        let (act, look) = self.milo.act(around, self.now);
        let still = self.config.motion == Motion::Off;
        let frame = if still { sprite::STILL } else { ((self.now - self.started).as_millis() / 110) as usize };
        let act = match (news.ended, act) {
            (None, Move::Idle) => Move::Run,
            (_, act) => act,
        };
        let size = vec2(WIDTH as f32, HEIGHT as f32) * px;
        let corner = pos2(rect.left() + 34.0, rect.top() + 82.0 - size.y - (1.0 - on) * 60.0);
        dinosaur(ui.painter(), corner, px, (act, look), frame, false, &theme);
    }

    // ---- Milo's stage ----

    /// How high the frame is at `x`: the edge itself, the dock, the signs, or
    /// whatever has risen from the bottom.
    fn floor(&self, layout: &Layout, x: f32) -> f32 {
        let bottom = layout.window.bottom();
        let tops = self
            .floors
            .iter()
            .filter(|(rect, _)| rect.bottom() > bottom && rect.top() > layout.window.top() && rect.x_range().contains(x));
        // The panel at the right goes up all the way, and he can't.
        tops.map(|(rect, _)| bottom - rect.top()).filter(|high| *high < layout.window.height() * 0.8).fold(layout.frame, f32::max)
    }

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
        let way = (stage.width() - size.x - 24.0).max(1.0);
        let seconds = ui.input(|input| input.stable_dt).min(0.1);
        let still = self.config.motion == Motion::Off;
        self.lead_milo(ui, stage, way, size.x, around);
        let feet = |at: f32| stage.left() + 12.0 + at * way + size.x * 0.47;
        let at = self.walk.at.unwrap_or(0.5);
        // He sees a step coming, and jumps up to it.
        if let Some(ahead) = self.walk.ahead() {
            let next = self.floor(layout, feet(at) + ahead + 16.0 * ahead.signum());
            if next > self.floor(layout, feet(at)) + 6.0 && next < 80.0 {
                self.walk.jump(VAULT);
            }
        }
        let floor = self.floor(layout, feet(at));
        let lift = self.walk.step(way, seconds, still, floor);
        let at = self.walk.at.unwrap_or(0.5);
        let ground = stage.bottom() - floor;
        // He moves by whole screen pixels, so that he stays sharp but glides.
        let scale = ui.ctx().pixels_per_point();
        let snap = |v: f32| (v * scale).round() / scale;
        let corner = pos2(snap(stage.left() + 12.0 + at * way), snap(ground - (HEIGHT as f32 - 1.0) * layout.px - lift));
        // While there is news at the top, he is up there.
        let away = smooth(self.island);
        let corner = corner - vec2(0.0, away * 60.0);
        let body = Rect::from_min_size(corner, size);

        let time = if still { sprite::STILL } else { ((self.now - self.started).as_millis() / 110) as usize };
        let celebrates = matches!(self.milo.moment(), Some(Short::Done | Short::Petted));
        let (act, frame): (Act, usize) = if self.walk.airborne() && !celebrates {
            ((Move::Jump, act.1), time)
        } else if self.walk.moving {
            ((if self.walk.running() { Move::Run } else { Move::Walk }, act.1), self.walk.frame())
        } else {
            (act, time)
        };
        // Most acts have things in his hands or signs that only work one way.
        let turns = matches!(act.0, Move::Idle | Move::Walk | Move::Run | Move::Jump | Move::Yay);
        let flip = turns && self.walk.leftwards;
        let mut painter = ui.painter().clone();
        painter.multiply_opacity((1.0 - away * 1.8).max(0.0));
        if away < 0.55 {
            // A little light where he stands.
            let close = 1.0 - (lift / 70.0).min(0.75);
            let feet = pos2(corner.x + size.x * 0.47, ground + 1.0);
            glow(&painter, feet, vec2(size.x * 0.75, 6.0), fade(self.theme.accent, 0.3 * close));
            // He may jump out of the stage, in front of the panes.
            dinosaur(&painter, corner, layout.px, act, frame, flip, &self.theme);
        }

        let hit = body.shrink2(size * vec2(0.22, 0.12));
        let response = ui.interact(hit, ui.scope_id().with("milo"), Sense::CLICK);
        if response.hovered() {
            ui.set_cursor_icon(CursorIcon::PointingHand);
        }
        if response.clicked() {
            self.milo.pet(self.now);
            self.walk.leap(2);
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

    /// Decides where Milo goes: to his work, along with your typing, after your
    /// mouse, or wherever he likes.
    fn lead_milo(&mut self, ui: &Ui, stage: Rect, way: f32, size: f32, around: Lasting) {
        let spot = |x: f32| ((x - stage.left() - 12.0 - size / 2.0) / way).clamp(0.0, 1.0);
        let at = self.walk.at.unwrap_or(0.5);
        let turn = ((self.now - self.started).as_secs() / 4).is_multiple_of(2);
        if self.overlay.is_some() && !self.closing || self.island > 0.0 {
            self.walk.stay();
            return;
        }
        let work = match around {
            Lasting::Idle => None,
            Lasting::Sleeping => Some((0.16, Gait::Stroll)),
            Lasting::Asking => Some((0.5, Gait::Run)),
            Lasting::Testing => Some((0.1, Gait::Run)),
            Lasting::Building => Some((0.45, Gait::Trot)),
            Lasting::Reading => Some((0.35, Gait::Stroll)),
            Lasting::Agent => Some((0.5, Gait::Stroll)),
            Lasting::Remote => Some((0.6, Gait::Trot)),
            Lasting::Running | Lasting::Fetching => Some((if turn { 0.62 } else { 0.25 }, Gait::Run)),
        };
        if let Some((goal, gait)) = work {
            self.walk.head_for(goal, gait);
            return;
        }
        // Your mouse, when it comes down to him.
        let (pointer, quiet) = ui.input(|input| (input.pointer.latest_pos(), input.pointer.time_since_last_movement()));
        if let Some(pointer) = pointer.filter(|p| stage.contains(*p) && quiet < 1.0 && self.overlay.is_none()) {
            self.walk.put_off(self.now);
            if (spot(pointer.x) - at).abs() * way > size * 0.6 {
                self.walk.head_for(spot(pointer.x), Gait::Run);
            }
            return;
        }
        if self.milo.moment() == Some(Short::Typing) {
            self.walk.put_off(self.now);
            // He keeps up with the cursor, in short dashes.
            let cursor = ui.ctx().output(|output| output.ime.map(|ime| ime.cursor_rect.center().x));
            if let Some(goal) = cursor.map(spot) {
                let far = (goal - at).abs() * way;
                if far > 30.0 || self.walk.moving {
                    self.walk.head_for(goal, if far > 260.0 { Gait::Run } else { Gait::Trot });
                }
            }
            return;
        }
        if self.milo.moment().is_some() {
            // One thing at a time.
            self.walk.put_off(self.now);
            if !self.walk.running() {
                self.walk.stay();
            }
            return;
        }
        if self.milo.asleep(self.now) {
            self.walk.head_for(0.16, Gait::Stroll);
            return;
        }
        // Left alone, he wanders about, but not while you work elsewhere.
        if self.config.motion != Motion::Full || !ui.input(|input| input.focused) {
            return;
        }
        match self.walk.whim(self.now, 1.0) {
            Some(Whim::Go(goal, gait)) => self.walk.head_for(goal, gait),
            Some(Whim::Jump(times)) => self.walk.leap(times),
            Some(Whim::Act) => self.milo.react(Short::Alone, self.now),
            Some(Whim::Rest) | None => {}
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
        if self.behind() == Backdrop::Picture
            && let Some(problem) = self.scenery.problem()
        {
            return Some(format!("The background picture {problem}"));
        }
        // Its card says the same, and so does the news at the top.
        if self.config.cards || self.island > 0.0 {
            return None;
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
        kit.glass("bubble", rect, 8.0, Sort::Bubble);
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

/// The branch that a folder is on, if git looks after it.
fn branch_of(folder: &str) -> Option<String> {
    let git = Path::new(folder).ancestors().map(|above| above.join(".git")).find(|git| git.exists())?;
    // In a worktree, `.git` is a file that says where the real folder is.
    let git = match std::fs::read_to_string(&git) {
        Ok(text) => git.parent()?.join(text.strip_prefix("gitdir:")?.trim()),
        Err(_) => git,
    };
    let head = std::fs::read_to_string(git.join("HEAD")).ok()?;
    let head = head.trim();
    // Without a branch it is the long number of a commit.
    Some(head.strip_prefix("ref: refs/heads/").map_or_else(|| head.chars().take(7).collect(), str::to_owned))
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
    fn finds_the_branch() {
        let folder = std::env::temp_dir().join(format!("veloci-git-{}", std::process::id()));
        let inside = folder.join("src/deep");
        std::fs::create_dir_all(&inside).unwrap();
        std::fs::create_dir_all(folder.join(".git")).unwrap();
        std::fs::write(folder.join(".git/HEAD"), "ref: refs/heads/feature/glass\n").unwrap();
        assert_eq!(branch_of(&inside.to_string_lossy()).as_deref(), Some("feature/glass"));
        std::fs::write(folder.join(".git/HEAD"), "0123456789abcdef\n").unwrap();
        assert_eq!(branch_of(&inside.to_string_lossy()).as_deref(), Some("0123456"));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
