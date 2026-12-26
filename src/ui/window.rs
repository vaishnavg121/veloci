//! The window around the terminal: the scenery behind the text, the bar at the
//! top with your tabs, and Milo's stage at the bottom.
//!
//! The window is "frameless": Windows draws nothing, so dragging, resizing and
//! the three buttons are handled here.

use std::path::Path;
use std::time::{Duration, Instant};

use alacritty_terminal::grid::Scroll;
use eframe::egui::{
    self, Align2, Color32, CursorIcon, IconData, Id, Painter, PointerButton, Pos2, Rect, ResizeDirection, Sense, Ui,
    ViewportCommand, pos2, vec2,
};

use super::backdrop::{GROUND, World};
use super::glass::{RIPPLE, Room, SWEEP, Sort};
use super::icons;
use super::kit::{Kit, Pen, Tip, art_pixel, heading, tip};
use crate::actions::Action;
use crate::app::{App, Overlay, Pane, duration_words};
use crate::config::{Backdrop, MiloSize, Motion};
use crate::milo::mood::{Act, Lasting, Short};
use crate::milo::sprite::{self, HEIGHT, Move, WIDTH, pose};
use crate::milo::walk::{Gait, Whim};
use crate::panes::PaneId;
use crate::theme::{Theme, fade, hex, mix};
use crate::{platform, view};

/// Height of the bar.
const TOP: f32 = 60.0;
/// Corner size of panels.
pub const ROUND: f32 = 14.0;
/// How close to the window's edge counts as grabbing it to resize.
const GRIP: f32 = 5.0;
/// The widest and the narrowest a tab gets.
const WIDE: f32 = 200.0;
const NARROW: f32 = 44.0;
/// Space around the bar, and a button's width.
const EDGE: f32 = 8.0;
const GAP: f32 = 8.0;
const CELL: f32 = 34.0;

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
        let still = self.config.motion == Motion::Off;
        self.scene =
            ui.ctx().animate_bool_with_time(Id::unique("background"), self.config.background, if still { 0.0 } else { 0.4 });
        let kind = self.behind();
        let around = self.around();
        let asleep = self.milo.asleep(self.now);
        let world = World {
            built: self.built,
            building: matches!(around, Lasting::Building),
            testing: matches!(around, Lasting::Testing),
            rain: self.rain,
            night: asleep,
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
        let through = config.glass / 100.0 * if t.light { 0.38 } else { 0.5 };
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
        }
        let drawn = kind == Backdrop::Landscape || kind == Backdrop::Picture && self.scenery.problem().is_some();
        let bare = if drawn { 1.0 - self.scene } else { 1.0 };
        if bare > 0.0 && layout.stage.height() > 0.0 {
            // Something to stand on.
            let ground = layout.stage.bottom() - GROUND as f32 * layout.px;
            let line = |from: f32, rows: f32, color| {
                let top = ground + from * layout.px;
                pen.painter.rect_filled(
                    Rect::from_min_max(pos2(scene.left(), top), pos2(scene.right(), top + rows * layout.px)),
                    0,
                    fade(color, bare),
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
        let shown = self.config.scenery / 100.0 * self.scene;
        let color = |shown: f32| Color32::from_white_alpha((shown.min(1.0) * 255.0) as u8);
        let window = layout.window;
        // The landscape is see-through where there is nothing. A picture isn't,
        // so it has to stay fainter behind the text.
        let (top, ground) = match self.behind() {
            Backdrop::Picture => (color(shown * 0.6), color((shown * 1.5).min(0.92))),
            _ => (color(shown * 1.2), color((shown * 3.2).min(0.96))),
        };
        let behind_text = top;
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

    /// Tells all glass in this frame about the light, the ripples and the rain.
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
            wet: ui.ctx().animate_bool_with_time(Id::unique("rain"), self.rain, if still { 0.0 } else { 1.5 }),
            time: if still { 5.0 } else { (self.now - self.started).as_secs_f32() },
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
        if let Some(progress) = session.progress {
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

    // ---- The bar at the top ----

    pub fn paint_window(&mut self, ui: &mut Ui, layout: &Layout) {
        if !self.focus_mode {
            self.top_bar(ui, layout);
            self.status(ui, layout);
        }
        self.stage(ui, layout);
    }

    /// One strip of glass: the name, your tabs, the tools, the clock and the
    /// window's buttons.
    fn top_bar(&mut self, ui: &Ui, layout: &Layout) {
        let theme = self.theme.clone();
        let kit = Kit::new(ui, &theme);
        let window = layout.window;
        self.drag_area(ui, Rect::from_min_max(window.min, pos2(window.right(), layout.hole.top())), "bar");
        let bar = Rect::from_min_max(window.min + vec2(EDGE, EDGE), pos2(window.right() - EDGE, layout.hole.top() - 6.0));
        kit.glass("bar glass", bar, ROUND, Sort::Bar);
        let middle = bar.center().y;
        let divider = |x: f32| {
            kit.pen.fill(Rect::from_center_size(pos2(x, middle), vec2(kit.pen.px, 16.0)), 0.0, fade(theme.text, 0.12));
        };

        // The name opens the dashboard.
        let mut left = bar.left() + 8.0;
        if bar.width() > 620.0 {
            let words = kit.pen.painter.layout_no_wrap(crate::APP_NAME.into(), heading(16.0), theme.text);
            let name = Rect::from_min_max(pos2(left, bar.top() + 5.0), pos2(left + words.size().x + 20.0, bar.bottom() - 5.0));
            let response = kit.hit(name, "name");
            tip(&response, &self.tip("Dashboard", Action::Dashboard));
            let near = kit.ease("name hover", response.hovered());
            kit.pen.painter.add(kit.slab("name lens", name, 10.0, Sort::Lens, near));
            let ink = mix(theme.accent, theme.text, 0.35 + 0.65 * near);
            kit.pen.painter.galley_with_override_text_color(name.center() - words.size() / 2.0, words, ink);
            if response.clicked() {
                self.run(ui.ctx(), Action::Dashboard);
            }
            divider(name.right() + 6.0);
            left = name.right() + 12.0;
        }

        let mut right = self.window_buttons(ui, &kit, bar);
        divider(right - 6.0);
        right -= 12.0;
        if bar.width() > 760.0 {
            let clock = platform::now();
            let time = format!("{:02}:{:02}", clock.hour, clock.minute);
            let spot = Rect::from_min_max(pos2(right - 52.0, bar.top()), pos2(right, bar.bottom()));
            let response = kit.hit(spot, "clock");
            tip(&response, &clock.date);
            let ink = mix(theme.muted, theme.text, 0.25 + 0.75 * kit.ease("clock hover", response.hovered()));
            kit.pen.text(spot.center(), Align2::CENTER_CENTER, time, kit.font(13.0), ink);
            if response.clicked() {
                self.run(ui.ctx(), Action::Dashboard);
            }
            right = spot.left() - 2.0;
        }
        let right = self.tools(ui, &kit, pos2(right, middle), bar.width() > 640.0);
        self.tab_row(ui, &kit, Rect::from_min_max(pos2(left, bar.top()), pos2(right - 16.0, bar.bottom())));
    }

    /// Minimize, maximize and close. Returns where they start.
    fn window_buttons(&self, ui: &Ui, kit: &Kit, bar: Rect) -> f32 {
        let maximized = ui.input(|input| input.viewport().maximized.unwrap_or(false));
        let (middle, words) = if maximized { (icons::RESTORE, "Restore") } else { (icons::MAXIMIZE, "Maximize") };
        let buttons = [
            ("Minimize", icons::MINIMIZE, ViewportCommand::Minimized(true)),
            (words, middle, ViewportCommand::Maximized(!maximized)),
            ("Close", icons::CLOSE, ViewportCommand::Close),
        ];
        let start = bar.right() - 6.0 - buttons.len() as f32 * CELL;
        let (drop, red) = (ui.painter().add(egui::Shape::Noop), ui.painter().add(egui::Shape::Noop));
        let (mut near, mut closing) = (None, None);
        for (i, (name, art, command)) in buttons.into_iter().enumerate() {
            let rect = Rect::from_min_size(pos2(start + i as f32 * CELL, bar.center().y - 16.0), vec2(CELL, 32.0));
            let response = kit.bare_button(rect, name, art, "");
            if response.hovered() {
                *(if i == 2 { &mut closing } else { &mut near }) = Some(rect.shrink(1.0));
            }
            if response.clicked() {
                ui.ctx().send_viewport_cmd(command);
            }
        }
        ui.painter().set(drop, kit.drop("window drop", near, 9.0, Sort::Lens));
        ui.painter().set(red, kit.drop("close drop", closing, 9.0, Sort::Gel(hex(0xc94a52), 0.85)));
        start
    }

    /// The buttons you use most, and signs for anything unusual. `at` is their
    /// right end. Returns where they start.
    fn tools(&mut self, ui: &Ui, kit: &Kit, at: Pos2, roomy: bool) -> f32 {
        let (scenery, words) = if self.config.background {
            (icons::SCENERY, "Turn the background off")
        } else {
            (icons::SCENERY_OFF, "Turn the background on")
        };
        let zoomed = self.tabs.get(self.active).is_some_and(|tab| tab.zoomed);
        // The signs are only there when they mean something.
        let all = [
            (self.is_admin, true, icons::SHIELD, "This window runs as administrator", None),
            (self.broadcast, true, icons::CAST, "Typing goes to every pane. Click to stop.", Some(Action::Broadcast)),
            (zoomed, true, icons::EYE_OFF, "Other panes are hidden. Click to show them.", Some(Action::ZoomPane)),
            (true, false, icons::SEARCH, "Find in the output", Some(Action::Find)),
            (roomy, false, icons::SPLIT_RIGHT, "Split pane", Some(Action::SplitAuto)),
            (true, false, scenery, words, Some(Action::ToggleScenery)),
            (true, false, icons::LAUNCHER, "Launcher", Some(Action::Launcher)),
            (true, false, icons::SETTINGS, "Settings", Some(Action::Settings)),
        ];
        let shown: Vec<_> = all.into_iter().filter(|button| button.0).collect();
        let start = at.x - shown.len() as f32 * CELL;
        let drop = ui.painter().add(egui::Shape::Noop);
        let mut near = None;
        for (i, (_, sign, art, words, action)) in shown.into_iter().enumerate() {
            let rect = Rect::from_min_size(pos2(start + i as f32 * CELL, at.y - 16.0), vec2(CELL, 32.0));
            let tip = action.map_or_else(|| words.to_owned(), |action| self.tip(words, action));
            let response = kit.bare_button(rect, words, art, &tip);
            if sign {
                kit.pen.painter.circle_filled(rect.right_top() + vec2(-8.0, 8.0), 2.5, kit.theme.warn);
            }
            if response.hovered() {
                near = Some(rect.shrink(1.0));
            }
            if let (true, Some(action)) = (response.clicked(), action) {
                self.run(ui.ctx(), action);
            }
        }
        ui.painter().set(drop, kit.drop("tools drop", near, 9.0, Sort::Lens));
        start
    }

    /// Where you are, on small pieces of glass near the ground: the folder, the
    /// git branch, and how the last command went.
    fn status(&mut self, ui: &Ui, layout: &Layout) {
        self.free_until = layout.stage.right();
        let wanted = layout.stage.height() > 0.0 && layout.window.width() > 700.0;
        let on = ui.ctx().animate_bool_with_time(ui.scope_id().with("status"), wanted, 0.2);
        let Some(folder) = self.focused().and_then(Pane::session).and_then(|session| session.folder.clone()) else { return };
        if on <= 0.01 {
            return;
        }
        if self.branch.0 != folder || self.now - self.branch.1 > Duration::from_secs(2) {
            self.branch = (folder.clone(), self.now, branch_of(&folder));
        }
        let theme = self.theme.clone();
        let kit = Kit::new(ui, &theme);
        let mut pills = vec![(icons::FOLDER, short_path(&folder), format!("{folder}\nClick to copy"), theme.accent)];
        if let Some(branch) = &self.branch.2 {
            pills.push((icons::BRANCH, branch.clone(), format!("On the git branch {branch}\nClick to copy"), theme.accent));
        }
        if let Some(done) = self.recent.front() {
            let (art, color) = match done.code {
                _ if done.stopped => (icons::CROSS, theme.warn),
                None | Some(0) => (icons::CHECK, theme.good),
                Some(_) => (icons::CROSS, theme.bad),
            };
            let words = duration_words(done.took);
            pills.push((art, words, format!("{}\nClick for your latest commands", done.command), color));
        }
        let mut x = layout.stage.right() - 12.0;
        let end = layout.stage.left() + layout.stage.width() * 0.5;
        for (i, (art, words, more, color)) in pills.into_iter().enumerate().rev() {
            let words: String = if words.chars().count() > 30 { words.chars().take(29).chain(['…']).collect() } else { words };
            let galley = kit.pen.painter.layout_no_wrap(words.clone(), kit.font(12.0), theme.text);
            let icon = 16.0;
            let size = vec2(galley.size().x + icon + 26.0, 28.0);
            let rect = Rect::from_min_size(pos2(x - size.x, layout.stage.bottom() - 12.0 - size.y), size);
            if rect.left() < end {
                break;
            }
            let response = kit.hit(rect, ("status", i));
            tip(&response, &more);
            let near = kit.ease(("status hover", i), response.hovered());
            kit.pen.painter.add(kit.slab(("status glass", i), rect, 99.0, Sort::Bubble, on));
            kit.pen.painter.add(kit.slab(("status lens", i), rect.shrink(2.0), 99.0, Sort::Lens, near * on));
            let ink = if matches!(art, icons::CHECK | icons::CROSS) { color } else { mix(theme.muted, theme.text, near) };
            kit.pen.icon(rect.left_center() + vec2(9.0 + icon / 2.0, 0.0), art, icon, fade(ink, on));
            let at = pos2(rect.left() + icon + 14.0, rect.center().y - galley.size().y / 2.0);
            kit.pen.painter.galley_with_override_text_color(at, galley, fade(mix(theme.muted, theme.text, 0.6 + 0.4 * near), on));
            if response.clicked() {
                match i {
                    0 => self.set_clipboard(folder.clone()),
                    _ if art == icons::BRANCH => self.set_clipboard(words),
                    _ => self.run(ui.ctx(), Action::Dashboard),
                }
                if self.overlay.is_none() {
                    self.say("Copied.", 1.5);
                }
            }
            x = rect.left() - GAP;
            self.free_until = x;
        }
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

    fn tab_row(&mut self, ui: &Ui, kit: &Kit, row: Rect) {
        // Tabs get narrower as there are more of them, down to their icon. When
        // even that doesn't fit, a part of them shows, with the active one in it.
        let room = (row.width() - 76.0).max(NARROW);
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
        kit.pen.painter.add(kit.slab("active tab", mark, 10.0, Sort::Lens, 1.0));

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
            let at = Rect::from_min_size(pos2(end + 2.0 + i as f32 * 32.0, row.center().y - 16.0), vec2(32.0, 32.0));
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
        let icon = pane.profile.icon();

        let response = ui.interact(cell, ui.scope_id().with(("tab", index)), Sense::CLICK | Sense::DRAG);
        // Also true over the tab's own close button.
        let near = ui.rect_contains_pointer(cell) && self.overlay.is_none();
        if !active {
            kit.pen.fill(cell, 8.0, fade(theme.text, 0.06 * kit.ease(("tab hover", index), near)));
        }
        let center = pos2(cell.left() + if cell.width() < 70.0 { cell.width() / 2.0 } else { 20.0 }, cell.center().y);
        kit.pen.tile(center, icon, if active || near { 1.0 } else { 0.8 });
        if let Some(color) = color {
            let line = Rect::from_center_size(cell.center_bottom() - vec2(0.0, 1.5), vec2(cell.width().min(60.0) - 20.0, 2.0));
            kit.pen.fill(line, 1.0, theme.ansi[color as usize]);
        }
        // A small light: working, or how it ended while you were away.
        let light = match unseen {
            Some(worked) => Some(if worked { theme.good } else { theme.bad }),
            None if busy && ((self.now - self.started).as_millis() / 440).is_multiple_of(2) => Some(theme.warn),
            None => None,
        };
        if let Some(light) = light {
            let spot = Rect::from_center_size(center + vec2(13.0, 8.0), vec2(8.0, 8.0));
            kit.pen.fill(spot.expand(1.5), 9.0, theme.surface);
            kit.pen.fill(spot, 9.0, light);
        }
        let closable = cell.width() > 120.0;
        if cell.width() >= 70.0 {
            let room = cell.width() - if closable { 70.0 } else { 46.0 };
            let ink = if active { theme.text } else { theme.muted };
            kit.pen.text_within(pos2(cell.left() + 40.0, cell.center().y), room, &title, kit.font(12.0), ink);
        }

        let more = if panes.len() > 1 { format!("\n{} panes", panes.len()) } else { String::new() };
        let folder = if folder.is_empty() { folder } else { format!("\n{folder}") };
        tip(&response, &format!("{title}{folder}{more}"));
        let mut close = response.middle_clicked();
        if closable && near {
            let cross = Rect::from_center_size(cell.right_center() - vec2(18.0, 0.0), vec2(26.0, 24.0));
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
        let way = (stage.width() - size.x - 24.0).max(1.0);
        let seconds = ui.input(|input| input.stable_dt).min(0.1);
        let still = self.config.motion == Motion::Off;
        self.lead_milo(ui, stage, way, size.x, around);
        let lift = self.walk.step(way, seconds, still);
        let at = self.walk.at.unwrap_or(0.5);
        let ground = stage.bottom() - GROUND as f32 * layout.px;
        // He moves by whole screen pixels, so that he stays sharp but glides.
        let scale = ui.ctx().pixels_per_point();
        let snap = |v: f32| (v * scale).round() / scale;
        let corner = pos2(snap(stage.left() + 12.0 + at * way), snap(ground - (HEIGHT as f32 - 1.0) * layout.px - lift));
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
        // A shadow on the ground, smaller while he is in the air.
        let wide = size.x * 0.5 * (1.0 - lift / 90.0).max(0.3);
        let under = Rect::from_center_size(pos2(corner.x + size.x * 0.47, ground + 1.5 * layout.px), vec2(wide, layout.px));
        ui.painter().rect_filled(under, 2.0, fade(Color32::BLACK, 0.28));
        // He may jump out of the stage, in front of the panes.
        dinosaur(ui.painter(), corner, layout.px, act, frame, flip, &self.theme);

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
        match self.walk.whim(self.now, spot(self.free_until - size / 2.0)) {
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

/// The last two parts of a path, which is enough to know where you are.
fn short_path(path: &str) -> String {
    let parts: Vec<&str> = path.split(['/', '\\']).filter(|part| !part.is_empty()).collect();
    let mark = if path.contains('\\') { "\\" } else { "/" };
    match parts.as_slice() {
        [] => path.to_owned(),
        [.., above, last] => format!("{above}{mark}{last}"),
        [only] if path.starts_with('/') => format!("/{only}"),
        [only] => (*only).to_owned(),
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
    fn paths_get_short() {
        let short = [r"C:\Users\me\code\veloci", "/home/me/code", "/tmp", "C:\\", "/"].map(short_path);
        assert_eq!(short, [r"code\veloci", "me/code", "/tmp", "C:", "/"]);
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
