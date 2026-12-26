//! Holds everything together: tabs and panes, what the keys do, and what
//! happens when something happens.

use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::TermMode;
use eframe::egui::{self, Event, ImeEvent, Key, Rect, Ui, UserAttentionType, ViewportCommand, WindowLevel, vec2};
use serde::{Deserialize, Serialize};

use crate::actions::{Action, Keymap};
use crate::config::{self, Backdrop, Bell, Config, MiloSize, Motion, Store};
use crate::greeting;
use crate::milo::mood::{Actor, Lasting, Short, is_job, part_for};
use crate::milo::walk::{HOP, LEAP, Walk};
use crate::panes::{Node, PaneId, Split, Tab, neighbour};
use crate::profiles::{self, Kind, Profile};
use crate::session::{Finished, News, Session, term_config};
use crate::theme::{SCHEMES, Theme};
use crate::ui::backdrop::Scenery;
use crate::ui::dialogs::{Closing, FindBar};
use crate::ui::glass::Glass;
use crate::ui::launcher::Launcher;
use crate::ui::settings::Section;
use crate::ui::window::{Layout, Notice};
use crate::view::{self, Ask, Look, View};
use crate::{Request, fonts, input, platform};

pub struct Pane {
    pub profile: Profile,
    /// Where to start.
    folder: Option<String>,
    /// The running shell, or why there isn't one. Empty until the pane is first
    /// drawn, when we know how many characters fit.
    pub session: Option<Result<Session, String>>,
    view: View,
    opened: Instant,
}

impl Pane {
    pub fn session(&self) -> Option<&Session> {
        self.session.as_ref()?.as_ref().ok()
    }
    pub fn session_mut(&mut self) -> Option<&mut Session> {
        self.session.as_mut()?.as_mut().ok()
    }
    fn saved(&self) -> Saved {
        let folder = self.session().and_then(|s| s.folder.clone()).or_else(|| self.folder.clone());
        Saved { shell: self.profile.name.clone(), folder }
    }
}

/// What it takes to open a pane again.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Saved {
    shell: String,
    folder: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
struct SavedTab {
    name: Option<String>,
    color: Option<u8>,
    root: Node<Saved>,
}

#[derive(Default, Serialize, Deserialize)]
struct SavedTabs {
    active: usize,
    tabs: Vec<SavedTab>,
}

/// What is open on top of the terminal.
pub enum Overlay {
    Launcher(Launcher),
    /// The list of shells, next to the bar.
    Picker,
    Dashboard,
    Settings(Section),
    TabMenu {
        tab: usize,
        at: egui::Pos2,
    },
    Rename {
        tab: usize,
        text: String,
    },
    /// Text with several lines that is about to be pasted.
    PasteWarning(String),
    CloseWarning(Closing),
}

#[derive(Default)]
pub struct Stats {
    pub ran: usize,
    pub worked: usize,
    pub failed: usize,
    pub longest: Option<Finished>,
}

pub struct App {
    pub config: Config,
    saved_config: Config,
    pub store: Store,
    checked: Instant,
    pub theme: Theme,
    pub keymap: Keymap,
    pub profiles: Vec<Profile>,
    pub fonts: Vec<&'static str>,

    pub tabs: Vec<Tab>,
    pub active: usize,
    pub panes: HashMap<PaneId, Pane>,
    next_pane: PaneId,
    closed: Vec<SavedTab>,
    saved_tabs: String,

    pub overlay: Option<Overlay>,
    /// How far the overlay has come in, from 0 to 1, and when it was opened.
    pub shown: f32,
    pub closing: bool,
    pub find: Option<FindBar>,
    pub focus_mode: bool,
    pub broadcast: bool,
    pub fullscreen: bool,

    pub milo: Actor,
    pub walk: Walk,
    /// What Milo says, and until when.
    pub bubble: Option<(String, Instant)>,
    pub stats: Stats,
    pub recent: VecDeque<Finished>,
    /// A shooting star: when it started, and which way it takes.
    pub meteor: Option<(Instant, u32)>,
    pub next_meteor: Instant,
    erased: usize,
    pub flash: Option<Instant>,

    pub scenery: Scenery,
    pub glass: Glass,
    /// Where the light that shines on the glass is.
    pub light: egui::Pos2,
    /// Clicks that still send ripples through the glass.
    pub ripples: Vec<(egui::Pos2, Instant)>,
    /// When a band of light started to sweep over the glass.
    pub sweep: Option<Instant>,
    /// When the overlay opened.
    pub opened: Instant,
    /// How much of the background is there, from 0 to 1, while it comes or goes.
    pub scene: f32,
    /// The panels that the frame has right now, and those of the last picture.
    pub parts: Vec<(Rect, f32)>,
    pub floors: Vec<(Rect, f32)>,
    /// How far the news at the top is out, from 0 to 1, what it says, and until when.
    pub island: f32,
    pub notice: Option<(Notice, Instant)>,
    pub last_news: Option<Notice>,
    /// A folder, when its git branch was read, and that branch.
    pub branch: (String, Instant, Option<String>),
    pub clipboard: Option<arboard::Clipboard>,
    pub gauges: crate::ui::dashboard::Gauges,
    pub window: Option<platform::Window>,
    pub is_admin: bool,
    pub started: Instant,
    pub now: Instant,
    pub quitting: bool,
}

impl App {
    pub fn new(context: &eframe::CreationContext<'_>, store: Store, config: Config, request: Request) -> Self {
        let ctx = &context.egui_ctx;
        ctx.options_mut(|options| options.zoom_with_keyboard = false);
        let window = platform::Window::of(context);
        if config.summon_key
            && let Some(window) = window
        {
            window.listen_for_summon();
        }
        let now = Instant::now();
        let mut app = Self {
            theme: Theme::named(&config.scheme),
            keymap: Keymap::new(&config),
            profiles: profiles::find(&config),
            fonts: fonts::available(),
            saved_config: config.clone(),
            config,
            store,
            checked: now,
            tabs: Vec::new(),
            active: 0,
            panes: HashMap::new(),
            next_pane: 1,
            closed: Vec::new(),
            saved_tabs: String::new(),
            overlay: None,
            shown: 0.0,
            closing: false,
            find: None,
            focus_mode: false,
            broadcast: false,
            fullscreen: false,
            milo: Actor::new(now),
            walk: Walk::new(now),
            bubble: None,
            stats: Stats::default(),
            recent: VecDeque::new(),
            meteor: None,
            next_meteor: now + Duration::from_secs(8),
            erased: 0,
            flash: None,
            scenery: Scenery::default(),
            glass: Glass::default(),
            light: egui::Pos2::ZERO,
            ripples: Vec::new(),
            sweep: Some(now),
            opened: now,
            scene: 1.0,
            parts: Vec::new(),
            floors: Vec::new(),
            island: 0.0,
            notice: None,
            last_news: None,
            branch: (String::new(), now, None),
            clipboard: arboard::Clipboard::new().ok(),
            gauges: Default::default(),
            window,
            is_admin: platform::is_admin(),
            started: now,
            now,
            quitting: false,
        };
        app.apply_looks(ctx, true);
        app.open_first(request);
        app.milo.react(Short::Hello, now);
        let keys = app.keymap.words(Action::Launcher);
        app.say(&format!("Hi! {keys} opens the launcher."), 6.0);
        app
    }

    fn open_first(&mut self, request: Request) {
        if request.is_empty() {
            let saved: Option<SavedTabs> = self.config.restore_tabs.then(|| config::recall("tabs.toml")).flatten();
            let saved = saved.unwrap_or_default();
            for tab in saved.tabs {
                self.reopen(tab);
            }
            self.active = saved.active.min(self.tabs.len().saturating_sub(1));
        } else if let Some(mut profile) = Profile::for_command(&request.command) {
            profile.folder = request.folder.clone().map(Into::into);
            self.open_tab(profile, request.folder);
        } else {
            let wanted = request.profile.unwrap_or_default().to_lowercase();
            let index = self.profiles.iter().position(|p| p.name.to_lowercase() == wanted).unwrap_or(self.default_profile());
            self.open_profile(index, request.folder);
        }
        if self.tabs.is_empty() {
            self.open_profile(self.default_profile(), None);
        }
    }

    // ---- Settings ----

    /// What is behind the text. The picture stays until it has faded out.
    pub fn behind(&self) -> Backdrop {
        if self.config.background || self.scene > 0.0 { self.config.backdrop } else { Backdrop::Plain }
    }

    /// Brings the window in line with the settings.
    fn apply_looks(&mut self, ctx: &egui::Context, everything: bool) {
        let old = &self.saved_config;
        if everything || old.font != self.config.font {
            ctx.set_fonts(fonts::load(&self.config.font));
        }
        self.theme = Theme::named(&self.config.scheme);
        if self.behind() == Backdrop::Picture
            && self.config.colors_from_picture
            && let Some(seed) = self.scenery.seed(&self.config.picture)
        {
            self.theme = self.theme.tinted(seed);
        }
        self.theme.publish();
        self.style_tooltips(ctx);
        if let Some(window) = self.window {
            let edge = crate::theme::mix(self.theme.line, self.theme.text, if self.config.glass > 0.0 { 0.25 } else { 0.0 });
            window.style(edge, !self.theme.light, self.config.glass > 0.0);
        }
        if everything || old.keys != self.config.keys {
            self.keymap = Keymap::new(&self.config);
        }
        if everything || old.profiles != self.config.profiles {
            self.profiles = profiles::find(&self.config);
        }
        if !everything && old.always_on_top != self.config.always_on_top {
            let level = if self.config.always_on_top { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal };
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level));
        }
        for session in self.panes.values().filter_map(Pane::session) {
            session.term.lock().set_options(term_config(&self.config));
        }
    }

    fn style_tooltips(&self, ctx: &egui::Context) {
        let t = &self.theme;
        ctx.set_theme(if t.light { egui::Theme::Light } else { egui::Theme::Dark });
        // Asked for beforehand: inside the closure, `ctx` is locked.
        let font = crate::ui::kit::label(12.0);
        ctx.all_styles_mut(|style| {
            style.visuals.window_fill = t.surface;
            style.visuals.window_stroke = egui::Stroke::new(1.0, t.line);
            style.visuals.window_corner_radius = 0.into();
            style.visuals.menu_corner_radius = 0.into();
            style.visuals.popup_shadow = egui::Shadow::NONE;
            style.visuals.override_text_color = Some(t.text);
            style.visuals.selection.bg_fill = t.selection;
            style.visuals.text_cursor.stroke = egui::Stroke::new(2.0, t.accent);
            for size in style.text_styles.values_mut() {
                *size = font.clone();
            }
        });
    }

    fn watch_settings(&mut self, ctx: &egui::Context) {
        if self.config != self.saved_config {
            self.apply_looks(ctx, false);
            self.saved_config = self.config.clone();
            self.store.save(&self.config);
        }
        if self.now - self.checked > Duration::from_secs(1) {
            self.checked = self.now;
            if let Some(config) = self.store.changed() {
                self.config = config;
                self.apply_looks(ctx, false);
                self.saved_config = self.config.clone();
                self.say("I read your new settings.", 4.0);
            }
            self.save_tabs();
        }
    }

    fn save_tabs(&mut self) {
        let tabs = self.tabs.iter().map(|tab| self.saved_tab(tab)).collect();
        let saved = SavedTabs { active: self.active, tabs };
        let text = toml::to_string(&saved).unwrap_or_default();
        if self.config.restore_tabs && !self.tabs.is_empty() && text != self.saved_tabs {
            config::remember("tabs.toml", &saved);
            self.saved_tabs = text;
        }
    }

    // ---- Tabs and panes ----

    pub fn default_profile(&self) -> usize {
        profiles::default(&self.profiles, &self.config)
    }

    /// The shells to show, with their places in the list.
    pub fn visible_profiles(&self) -> Vec<(usize, Profile)> {
        let hidden = &self.config.hidden_profiles;
        self.profiles.iter().cloned().enumerate().filter(|(_, p)| !hidden.contains(&p.name)).collect()
    }

    fn add_pane(&mut self, profile: Profile, folder: Option<String>) -> PaneId {
        let id = self.next_pane;
        self.next_pane += 1;
        self.panes.insert(id, Pane { profile, folder, session: None, view: View::default(), opened: Instant::now() });
        id
    }

    fn open_tab(&mut self, profile: Profile, folder: Option<String>) {
        let pane = self.add_pane(profile, folder);
        self.tabs.push(Tab::new(pane));
        self.go_to(self.tabs.len() - 1);
        self.milo.react(Short::Hello, self.now);
    }

    pub fn open_profile(&mut self, index: usize, folder: Option<String>) {
        if let Some(profile) = self.profiles.get(index).cloned() {
            self.open_tab(profile, folder);
        }
    }

    pub fn go_to(&mut self, tab: usize) {
        if let Some(tab_there) = self.tabs.get_mut(tab) {
            tab_there.unseen = None;
            self.active = tab;
            self.find = None;
        }
    }

    fn saved_tab(&self, tab: &Tab) -> SavedTab {
        let root = tab.root.map(&mut |id| self.panes[id].saved());
        SavedTab { name: tab.name.clone(), color: tab.color, root }
    }

    fn reopen(&mut self, saved: SavedTab) {
        let root = saved.root.map(&mut |pane| {
            // The shell may be gone by now.
            let index = self.profiles.iter().position(|p| p.name == pane.shell).unwrap_or(self.default_profile());
            let profile = self.profiles[index].clone();
            self.add_pane(profile, pane.folder.clone())
        });
        let mut tab = Tab::new(root.leaves()[0]);
        (tab.root, tab.name, tab.color) = (root, saved.name, saved.color);
        self.tabs.push(tab);
    }

    pub fn focused_id(&self) -> Option<PaneId> {
        self.tabs.get(self.active).map(|tab| tab.focus)
    }

    pub fn focused(&self) -> Option<&Pane> {
        self.panes.get(&self.focused_id()?)
    }

    fn focused_mut(&mut self) -> Option<&mut Pane> {
        self.panes.get_mut(&self.focused_id()?)
    }

    pub fn split(&mut self, split: Split, profile: Option<usize>) {
        let Some(pane) = self.focused() else { return };
        let Saved { folder, .. } = pane.saved();
        let (profile, folder) = match profile.and_then(|index| self.profiles.get(index)) {
            // A folder only makes sense to the same kind of shell.
            Some(new) if new.kind != pane.profile.kind => (new.clone(), None),
            Some(new) => (new.clone(), folder),
            None => (pane.profile.clone(), folder),
        };
        let new = self.add_pane(profile, folder);
        let tab = &mut self.tabs[self.active];
        tab.root.split(&tab.focus, split, new);
        tab.focus = new;
        tab.zoomed = false;
    }

    /// The command that would be cut off by closing these panes.
    pub fn busy(&self, panes: &[PaneId]) -> Option<String> {
        panes.iter().filter_map(|id| self.panes.get(id)?.session()?.running.as_ref()).map(|run| run.command.clone()).next()
    }

    pub fn close_pane(&mut self, id: PaneId) {
        let Some(index) = self.tabs.iter().position(|tab| tab.root.leaves().contains(&id)) else { return };
        if self.tabs[index].root.leaves().len() == 1 {
            self.close_tab(index);
            return;
        }
        let tab = &mut self.tabs[index];
        if let Some(root) = tab.root.clone().without(&id) {
            tab.root = root;
        }
        if tab.focus == id {
            tab.focus = tab.root.leaves()[0];
        }
        tab.zoomed = false;
        self.panes.remove(&id);
    }

    pub fn close_tab(&mut self, index: usize) {
        if index >= self.tabs.len() {
            return;
        }
        self.closed.push(self.saved_tab(&self.tabs[index]));
        let tab = self.tabs.remove(index);
        for pane in tab.root.leaves() {
            self.panes.remove(&pane);
        }
        if self.active > index || self.active == self.tabs.len() {
            self.active = self.active.saturating_sub(1);
        }
        self.milo.react(Short::Goodbye, self.now);
        let active = self.active;
        self.go_to(active);
    }

    /// Asks first if something is still running.
    pub fn close(&mut self, closing: Closing) {
        let panes: Vec<PaneId> = match &closing {
            Closing::Pane(id) => vec![*id],
            Closing::Tab(index) => self.tabs.get(*index).map(|tab| tab.root.leaves()).unwrap_or_default(),
            Closing::Others(index) => {
                self.tabs.iter().enumerate().filter(|(i, _)| i != index).flat_map(|(_, t)| t.root.leaves()).collect()
            }
            Closing::Window => self.panes.keys().copied().collect(),
        };
        if self.config.confirm_close && self.busy(&panes).is_some() {
            self.open(Overlay::CloseWarning(closing));
        } else {
            self.close_now(closing);
        }
    }

    pub fn close_now(&mut self, closing: Closing) {
        match closing {
            Closing::Pane(id) => self.close_pane(id),
            Closing::Tab(index) => self.close_tab(index),
            Closing::Others(index) => {
                for other in (0..self.tabs.len()).rev().filter(|i| *i != index) {
                    self.close_tab(other);
                }
            }
            Closing::Window => self.quitting = true,
        }
    }

    /// What to call a tab.
    pub fn tab_title(&self, index: usize) -> String {
        let Some(tab) = self.tabs.get(index) else { return String::new() };
        if let Some(name) = &tab.name {
            return name.clone();
        }
        let Some(pane) = self.panes.get(&tab.focus) else { return String::new() };
        let session = pane.session();
        let running = session.and_then(|s| s.running.as_ref()).map(|run| run.command.clone()).filter(|c| !c.is_empty());
        let title = session.map(|s| s.title.clone()).filter(|t| !t.is_empty());
        running.or(title).unwrap_or_else(|| pane.profile.name.clone())
    }

    // ---- What happens ----

    pub fn say(&mut self, text: &str, seconds: f32) {
        self.bubble = Some((text.to_owned(), Instant::now() + Duration::from_secs_f32(seconds)));
    }

    fn hear_news(&mut self, ctx: &egui::Context) {
        let mut news = Vec::new();
        for (id, pane) in &mut self.panes {
            if let Some(session) = pane.session_mut() {
                news.extend(session.news().into_iter().map(|item| (*id, item)));
            }
        }
        for (id, item) in news {
            let tab = self.tabs.iter().position(|tab| tab.root.leaves().contains(&id));
            let here = tab == Some(self.active);
            match item {
                News::Title => {}
                News::Clipboard(text) => self.set_clipboard(text),
                News::Bell => {
                    self.milo.react(Short::Bell, self.now);
                    if let (false, Some(tab)) = (here, tab) {
                        self.say(&format!("Tab {} wants you.", tab + 1), 6.0);
                    }
                    match self.config.bell {
                        Bell::Flash => self.flash = Some(self.now),
                        Bell::Taskbar => {
                            ctx.send_viewport_cmd(ViewportCommand::RequestUserAttention(UserAttentionType::Informational))
                        }
                        Bell::Off => {}
                    }
                }
                News::Started(run) => {
                    if here && !run.command.is_empty() {
                        self.bubble = None;
                        self.milo.react(Short::Send, self.now);
                    }
                }
                News::Finished(done) => self.finished(ctx, done, tab, here),
                News::Exited(status) => {
                    // A closing shell reports twice, and the first time closed the pane.
                    let Some(pane) = self.panes.get_mut(&id) else { continue };
                    let died_at_once =
                        pane.session().is_some_and(|s| s.started.elapsed() < Duration::from_secs(2) && s.last.is_none());
                    if died_at_once {
                        // Something is wrong. Closing the pane would hide that.
                        let why = if status.is_empty() { String::new() } else { format!(" ({status})") };
                        pane.session = Some(Err(format!("{} closed as soon as it started{why}.", pane.profile.name)));
                        self.milo.react(Short::Failed, self.now);
                    } else {
                        self.close_pane(id);
                    }
                }
            }
        }
    }

    fn finished(&mut self, ctx: &egui::Context, done: Finished, tab: Option<usize>, here: bool) {
        // Command Prompt doesn't tell how it went. Skip its empty lines.
        if done.code.is_none() && done.took < Duration::from_millis(500) {
            return;
        }
        // Windows and Linux each have their own code for "stopped with Ctrl+C".
        const CTRL_C: [i32; 2] = [-1_073_741_510, 130];
        let stopped = done.stopped || done.code.is_some_and(|code| CTRL_C.contains(&code));
        let worked = matches!(done.code, None | Some(0));
        let took = duration_words(done.took);
        let long = done.took > Duration::from_secs(2) && is_job(&done.command);
        self.stats.ran += 1;
        if stopped {
            if here {
                self.milo.react(Short::Stopped, self.now);
                self.say("Stopped.", 2.5);
            }
        } else if worked {
            self.stats.worked += 1;
            if long {
                self.sweep = Some(self.now);
                self.next_meteor = self.now;
                self.walk.leap(3);
                self.milo.react(Short::Done, self.now);
            }
        } else {
            self.stats.failed += 1;
            self.milo.react(Short::Failed, self.now);
        }
        if let (false, Some(tab)) = (here, tab) {
            self.tabs[tab].unseen = Some(worked);
        }
        // Quick ones speak for themselves, or have a card.
        if long && !stopped {
            let words = match tab {
                Some(tab) if !here => format!("Tab {}: {}", tab + 1, done.command),
                _ if done.command.is_empty() => "Done".to_owned(),
                _ => done.command.clone(),
            };
            let notice = Notice { words, time: took, part: None, ended: Some(worked) };
            self.notice = Some((notice, self.now + Duration::from_secs(if worked { 4 } else { 6 })));
        }
        if done.took > Duration::from_secs(10) && !ctx.input(|input| input.focused) {
            ctx.send_viewport_cmd(ViewportCommand::RequestUserAttention(UserAttentionType::Informational));
        }
        if self.stats.longest.as_ref().is_none_or(|longest| done.took > longest.took) {
            self.stats.longest = Some(done.clone());
        }
        if !done.command.is_empty() {
            self.recent.retain(|other| other.command != done.command);
            self.recent.push_front(done);
            self.recent.truncate(30);
        }
    }

    /// What goes on around Milo.
    pub fn around(&self) -> Lasting {
        if matches!(self.overlay, Some(Overlay::PasteWarning(_) | Overlay::CloseWarning(_))) {
            return Lasting::Asking;
        }
        self.running().map_or(Lasting::Idle, |(run, _)| part_for(&run.command))
    }

    /// The command to show: the one in front, or else one in another pane.
    /// Quick ones don't count, so that Milo doesn't jump at every `ls`.
    pub fn running(&self) -> Option<(crate::session::Running, Option<u8>)> {
        let busy = |id: &PaneId| {
            let session = self.panes.get(id)?.session()?;
            let run = session.running.clone().filter(|run| run.since.elapsed() > Duration::from_millis(600))?;
            Some((run, session.progress))
        };
        self.focused_id().as_ref().and_then(busy).or_else(|| self.panes.keys().find_map(busy))
    }

    // ---- Keyboard ----

    /// Someone types into a field of the interface. What is sliding away no
    /// longer counts.
    fn captured(&self) -> bool {
        self.overlay.is_some() && !self.closing || self.find.as_ref().is_some_and(|find| find.typing)
    }

    fn keyboard(&mut self, ui: &mut Ui) {
        let events = ui.input(|input| input.events.clone());
        for event in events {
            // Asked for each one: Esc may have closed what the next letters
            // would otherwise go to.
            let captured = self.captured();
            match event {
                Event::Key { key, physical_key, pressed: true, modifiers, repeat, .. } => {
                    self.milo.wake(self.now);
                    if captured {
                        self.overlay_key(ui, key, physical_key, modifiers);
                        continue;
                    }
                    // Plain Ctrl+C copies if text is selected. Otherwise it goes
                    // to the shell and stops the running command.
                    if key == Key::C && modifiers.ctrl && !modifiers.alt && !modifiers.shift && self.copy() {
                        continue;
                    }
                    if let Some(action) = self.keymap.find(key, physical_key, modifiers) {
                        // Holding a key a moment too long shouldn't open five tabs.
                        if repeat && !action.repeats() {
                            continue;
                        }
                        self.run(ui.ctx(), action);
                        // The key may have changed where typing goes.
                        if self.overlay.is_some() || self.find.is_some() {
                            return;
                        }
                        continue;
                    }
                    self.press(key, modifiers);
                }
                Event::Text(text) if !captured => {
                    // Alt+B is sent as ESC then B.
                    let alt = ui.input(|input| input.modifiers.alt && !input.modifiers.ctrl);
                    let prefix = if alt { "\x1b" } else { "" };
                    self.erased = 0;
                    self.milo.react(if text == "?" { Short::Wondering } else { Short::Typing }, self.now);
                    // A little hop now and then, and a real one for a "!".
                    if text == "!" {
                        self.walk.jump(LEAP);
                    } else if crate::milo::mood::random().is_multiple_of(9) {
                        self.walk.jump(HOP);
                    }
                    self.type_text(format!("{prefix}{text}").into_bytes());
                }
                Event::Ime(ImeEvent::Commit(text)) if !captured => self.type_text(text.into_bytes()),
                _ => {}
            }
        }
        let dropped: Vec<_> = ui.input(|input| input.raw.dropped_files.iter().map(|file| file.path().to_owned()).collect());
        if !dropped.is_empty() && !self.captured() {
            let linux = self.focused().is_some_and(|pane| matches!(pane.profile.kind, Kind::Wsl(_)));
            let paths: Vec<String> = dropped.iter().map(|path| path_to_type(&path.to_string_lossy(), linux)).collect();
            self.milo.react(Short::Paste, self.now);
            self.type_text(paths.join(" ").into_bytes());
        }
    }

    fn press(&mut self, key: Key, mods: egui::Modifiers) {
        // A pane whose shell has closed starts a new one with Enter.
        if key == Key::Enter && self.focused().is_some_and(|pane| matches!(pane.session, Some(Err(_)))) {
            self.run_restart();
            return;
        }
        let Some(session) = self.focused().and_then(Pane::session) else { return };
        let app_cursor = session.term.lock().mode().contains(TermMode::APP_CURSOR);
        let Some(bytes) = input::encode_key(key, mods, app_cursor) else { return };
        match key {
            Key::Backspace => {
                self.erased += 1;
                self.milo.react(if self.erased >= 12 { Short::Erase } else { Short::Typing }, self.now);
            }
            Key::Enter => self.entered(),
            Key::C if mods.ctrl => {
                if let Some(run) = self.focused_mut().and_then(Pane::session_mut).and_then(|s| s.running.as_mut()) {
                    run.stopped = true;
                }
            }
            _ => {}
        }
        self.type_text(bytes);
    }

    /// Command Prompt can't say when a command starts, so go by the Enter key.
    fn entered(&mut self) {
        self.erased = 0;
        self.walk.jump(LEAP);
        let now = self.now;
        let Some(pane) = self.focused_mut() else { return };
        let (is_cmd, silent) = (pane.profile.kind == Kind::Cmd, matches!(pane.profile.kind, Kind::Other | Kind::Ssh));
        let Some(session) = pane.session_mut() else { return };
        if is_cmd && session.hooked && session.running.is_none() {
            session.running =
                Some(crate::session::Running { command: String::new(), since: now, stopped: false, number: session.number });
        }
        if is_cmd || silent {
            self.milo.react(Short::Send, now);
        }
    }

    /// Types into the focused pane, or into all of them.
    fn type_text(&mut self, bytes: Vec<u8>) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        let targets = if self.broadcast { tab.root.leaves() } else { vec![tab.focus] };
        for session in targets.iter().filter_map(|id| self.panes.get(id)?.session()) {
            view::type_into(session, bytes.clone());
        }
    }

    // ---- Clipboard ----

    pub fn set_clipboard(&mut self, text: String) {
        if let Some(clipboard) = &mut self.clipboard {
            let _ = clipboard.set_text(text);
        }
    }

    pub fn clipboard_text(&mut self) -> Option<String> {
        self.clipboard.as_mut()?.get_text().ok()
    }

    /// Copies the selection. Returns `false` if nothing is selected.
    fn copy(&mut self) -> bool {
        let Some(session) = self.focused().and_then(Pane::session) else { return false };
        let mut term = session.term.lock();
        let Some(text) = term.selection_to_string().filter(|text| !text.is_empty()) else { return false };
        if !self.config.copy_on_select {
            term.selection = None;
        }
        drop(term);
        self.set_clipboard(text);
        true
    }

    fn paste(&mut self) {
        let Some(text) = self.clipboard_text() else { return };
        let Some(session) = self.focused().and_then(Pane::session) else { return };
        let bracketed = session.term.lock().mode().contains(TermMode::BRACKETED_PASTE);
        // The line break at the end of a copied line would run it at once.
        let text = text.trim_end_matches(['\r', '\n']).to_owned();
        if self.config.warn_multiline_paste && !bracketed && text.contains('\n') {
            self.open(Overlay::PasteWarning(text));
        } else {
            self.paste_text(&text);
        }
    }

    pub fn paste_text(&mut self, text: &str) {
        let Some(session) = self.focused().and_then(Pane::session) else { return };
        let bracketed = session.term.lock().mode().contains(TermMode::BRACKETED_PASTE);
        self.milo.react(Short::Paste, self.now);
        self.type_text(input::encode_paste(text, bracketed));
    }

    // ---- Actions ----

    pub fn open(&mut self, overlay: Overlay) {
        self.overlay = Some(overlay);
        self.opened = self.now;
        self.closing = false;
        self.shown = 0.0;
    }

    /// Lets the overlay slide away.
    pub fn dismiss(&mut self) {
        self.closing = true;
    }

    fn toggle(&mut self, open: bool, overlay: Overlay) {
        if open { self.dismiss() } else { self.open(overlay) }
    }

    pub fn run(&mut self, ctx: &egui::Context, action: Action) {
        let count = self.tabs.len().max(1);
        match action {
            Action::NewTab => self.open_profile(self.default_profile(), None),
            Action::OpenProfile(n) => {
                if let Some((index, _)) = self.visible_profiles().get(n) {
                    self.open_profile(*index, None);
                }
            }
            Action::PickProfile => self.toggle(matches!(self.overlay, Some(Overlay::Picker)), Overlay::Picker),
            Action::DuplicateTab => {
                if let Some(pane) = self.focused() {
                    let (profile, saved) = (pane.profile.clone(), pane.saved());
                    self.open_tab(profile, saved.folder);
                }
            }
            Action::ReopenClosed => {
                if let Some(tab) = self.closed.pop() {
                    self.reopen(tab);
                    self.go_to(self.tabs.len() - 1);
                }
            }
            Action::NewWindow => {
                let started =
                    std::env::current_exe().and_then(|program| std::process::Command::new(program).args(self.here()).spawn());
                if let Err(error) = started {
                    self.say(&format!("A new window didn't open: {error}"), 6.0);
                }
            }
            Action::NewAdminWindow => {
                if !platform::open_as_admin(&self.here()) {
                    self.say("No administrator window was opened.", 5.0);
                }
            }
            Action::ClosePane => {
                if let Some(id) = self.focused_id() {
                    self.close(Closing::Pane(id));
                }
            }
            Action::CloseTab => self.close(Closing::Tab(self.active)),
            Action::CloseOtherTabs => self.close(Closing::Others(self.active)),
            Action::NextTab => self.go_to((self.active + 1) % count),
            Action::PreviousTab => self.go_to((self.active + count - 1) % count),
            Action::GoToTab(n) => self.go_to(n),
            Action::LastTab => self.go_to(count - 1),
            Action::MoveTabLeft => self.move_tab(self.active, self.active.saturating_sub(1)),
            Action::MoveTabRight => self.move_tab(self.active, (self.active + 1).min(count - 1)),
            Action::RenameTab => {
                let text = self.tab_title(self.active);
                self.open(Overlay::Rename { tab: self.active, text });
            }
            Action::ColorTab => {
                if let Some(tab) = self.tabs.get_mut(self.active) {
                    // Red to cyan, then none.
                    tab.color = match tab.color {
                        None => Some(1),
                        Some(6) => None,
                        Some(color) => Some(color + 1),
                    };
                }
            }
            Action::SplitPane(split) => self.split(split, None),
            Action::SplitAuto => {
                // Along the longer side, so that panes stay close to square.
                let wide = self.focused().and_then(Pane::session).is_none_or(|session| {
                    let term = session.term.lock();
                    term.columns() > term.screen_lines() * 2
                });
                self.split(if wide { Split::Right } else { Split::Down }, None);
            }
            Action::FocusPane(way) => {
                if let Some(tab) = self.tabs.get_mut(self.active) {
                    let space = Rect::from_min_size(egui::Pos2::ZERO, vec2(1000.0, 700.0));
                    if let Some(next) = neighbour(&tab.root.layout(space, 4.0).0, tab.focus, way) {
                        tab.focus = next;
                    }
                }
            }
            Action::ResizePane(way) => {
                if let Some(tab) = self.tabs.get_mut(self.active) {
                    let focus = tab.focus;
                    tab.root.nudge(&focus, way, 0.03);
                }
            }
            Action::SwapPane => {
                if let Some(tab) = self.tabs.get_mut(self.active) {
                    let panes = tab.root.leaves();
                    let at = panes.iter().position(|id| *id == tab.focus).unwrap_or(0);
                    tab.root.swap(&panes[at], &panes[(at + 1) % panes.len()]);
                }
            }
            Action::ZoomPane => {
                if let Some(tab) = self.tabs.get_mut(self.active) {
                    tab.zoomed = !tab.zoomed && tab.root.leaves().len() > 1;
                }
            }
            Action::Broadcast => {
                self.broadcast = !self.broadcast;
                self.say(
                    if self.broadcast { "Typing now goes to every pane of this tab." } else { "Typing goes to one pane again." },
                    5.0,
                );
            }
            Action::Copy => {
                self.copy();
            }
            Action::Paste => self.paste(),
            Action::SelectAll => {
                if let Some(session) = self.focused().and_then(Pane::session) {
                    let mut term = session.term.lock();
                    let mut all = Selection::new(SelectionType::Simple, Point::new(term.topmost_line(), Column(0)), Side::Left);
                    all.update(Point::new(term.bottommost_line(), term.last_column()), Side::Right);
                    term.selection = Some(all);
                }
            }
            Action::Find => self.find = Some(FindBar::new()),
            Action::ScrollLines(n) => self.scroll(Scroll::Delta(n)),
            Action::ScrollPage(1) => self.scroll(Scroll::PageUp),
            Action::ScrollPage(_) => self.scroll(Scroll::PageDown),
            Action::ScrollTop => self.scroll(Scroll::Top),
            Action::ScrollBottom => self.scroll(Scroll::Bottom),
            Action::ClearBuffer => {
                if let Some(session) = self.focused().and_then(Pane::session) {
                    session.term.lock().grid_mut().clear_history();
                    // Ctrl+L asks the shell to clear the screen and draw its prompt again.
                    view::type_into(session, vec![0x0c]);
                }
                self.milo.react(Short::Erase, self.now);
            }
            Action::SaveOutput => self.save_output(),
            Action::RestartShell => self.run_restart(),
            Action::BiggerText => self.zoom(1.0),
            Action::SmallerText => self.zoom(-1.0),
            Action::ResetText => self.config.font_size = Config::default().font_size,
            Action::ToggleScenery => {
                self.config.background = !self.config.background;
                self.sweep = Some(self.now);
            }
            Action::MoreScenery | Action::LessScenery => {
                let by = if action == Action::MoreScenery { 10.0 } else { -10.0 };
                self.config.scenery = (self.config.scenery + by).clamp(0.0, 100.0);
                self.config.background = true;
            }
            Action::Launcher => {
                self.toggle(matches!(self.overlay, Some(Overlay::Launcher(_))), Overlay::Launcher(Launcher::default()))
            }
            Action::Dashboard => self.toggle(matches!(self.overlay, Some(Overlay::Dashboard)), Overlay::Dashboard),
            Action::Settings => self.toggle(matches!(self.overlay, Some(Overlay::Settings(_))), Overlay::Settings(Section::Look)),
            Action::SettingsFile => {
                self.store.save(&self.config);
                platform::open(&self.store.path.to_string_lossy());
            }
            Action::Fullscreen => {
                self.fullscreen = !self.fullscreen;
                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.fullscreen));
            }
            Action::FocusMode => {
                self.focus_mode = !self.focus_mode;
                if self.focus_mode {
                    self.say("Run \"Hide everything but the panes\" again to bring it all back.", 6.0);
                }
            }
            Action::AlwaysOnTop => self.config.always_on_top = !self.config.always_on_top,
            Action::NextScheme => {
                let at = SCHEMES.iter().position(|s| s.name == self.config.scheme).unwrap_or(0);
                self.config.scheme = SCHEMES[(at + 1) % SCHEMES.len()].name.into();
            }
            Action::ToggleMilo => {
                self.config.milo = if self.config.milo == MiloSize::Off { MiloSize::Big } else { MiloSize::Off }
            }
            Action::PetMilo => self.milo.pet(self.now),
            Action::Quit => ctx.send_viewport_cmd(ViewportCommand::Close),
        }
    }

    /// Arguments that open another Veloci in the same shell and folder.
    fn here(&self) -> Vec<String> {
        let Some(pane) = self.focused() else { return Vec::new() };
        let Saved { shell, folder } = pane.saved();
        let mut arguments = vec!["-p".to_owned(), shell];
        arguments.extend(folder.into_iter().flat_map(|folder| ["-d".to_owned(), folder]));
        arguments
    }

    pub fn move_tab(&mut self, from: usize, to: usize) {
        if from == to || from.max(to) >= self.tabs.len() {
            return;
        }
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        if self.active == from {
            self.active = to;
        } else if from < self.active && self.active <= to {
            self.active -= 1;
        } else if to <= self.active && self.active < from {
            self.active += 1;
        }
    }

    fn zoom(&mut self, steps: f32) {
        // The pixel font is only sharp at some sizes, so go from one to the next.
        let step = if self.config.font == config::PIXEL_FONT { 3.0 } else { 1.0 };
        self.config.font_size = (self.config.font_size + steps * step).clamp(8.0, 40.0);
    }

    fn scroll(&mut self, by: Scroll) {
        if let Some(session) = self.focused().and_then(Pane::session) {
            session.term.lock().scroll_display(by);
        }
    }

    fn run_restart(&mut self) {
        if let Some(pane) = self.focused_mut() {
            pane.folder = pane.saved().folder;
            pane.session = None;
        }
    }

    fn save_output(&mut self) {
        let Some(session) = self.focused().and_then(Pane::session) else { return };
        let text = {
            let term = session.term.lock();
            term.bounds_to_string(
                Point::new(term.topmost_line(), Column(0)),
                Point::new(term.bottommost_line(), term.last_column()),
            )
        };
        let home = std::env::home_dir().unwrap_or_default();
        let folder = Some(home.join("Downloads")).filter(|folder| folder.is_dir()).unwrap_or(home);
        let path = folder.join(format!("Terminal {}.txt", platform::now().stamp));
        match std::fs::write(&path, text.trim_end()) {
            Ok(()) => self.say(&format!("Saved as {}", path.display()), 7.0),
            Err(error) => self.say(&format!("The output wasn't saved: {error}"), 7.0),
        }
    }

    // ---- Panes on screen ----

    fn show_panes(&mut self, ui: &mut Ui, layout: &Layout) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        let (panes, dividers) = tab.layout(layout.space, layout.gap);
        let focus = tab.focus;
        let single = panes.len() == 1;
        let window_focused = ui.input(|input| input.focused);
        let still = self.config.motion == Motion::Off;

        for (id, rect) in panes {
            // A new pane grows into its place.
            let age = self.panes.get(&id).map_or(1.0, |pane| pane.opened.elapsed().as_secs_f32() / 0.16);
            let missing = if still { 0.0 } else { (1.0 - age).max(0.0).powi(2) };
            if missing > 0.0 {
                ui.ctx().request_repaint();
            }
            if !single {
                self.pane_edge(ui, id, rect.shrink(missing * 24.0), id == focus);
            }
            let side = if single { self.config.padding } else { self.config.padding.min(16.0) };
            let text = rect.shrink2(vec2(side, if single { (side * 0.3).min(12.0) } else { 10.0 })).max_size(rect);
            // On whole screen pixels, so that signs that touch leave no gaps.
            let text = crate::ui::kit::Pen::new(ui).snap(text);
            let pane = self.panes.get_mut(&id).expect("every leaf has a pane");
            let session = pane.session.get_or_insert_with(|| {
                let size = view::fit(ui, text, &self.config);
                let name = self.config.greeting && single;
                let greeting = if name {
                    greeting::lines(
                        &pane.profile,
                        &Theme::named(&self.config.scheme),
                        size.num_cols as usize,
                        &self.config.your_name,
                    )
                } else {
                    Vec::new()
                };
                Session::start(ui.ctx().clone(), size, &pane.profile, pane.folder.clone(), &self.config, greeting)
                    .map_err(|error| format!("{} didn't start: {error}", pane.profile.name))
            });
            let session = match session {
                Ok(session) => session,
                Err(problem) => {
                    let problem = problem.clone();
                    self.pane_problem(ui, text, &problem);
                    if ui.interact(rect, ui.scope_id().with(("problem", id)), crate::ui::kit::CLICK).clicked() {
                        self.tabs[self.active].focus = id;
                    }
                    continue;
                }
            };
            let shell = pane.profile.name.clone();
            let look = Look {
                shell: &shell,
                theme: &self.theme,
                config: &self.config,
                blink: still || ((self.now - self.started).as_millis() / 530).is_multiple_of(2),
            };
            let active = id == focus && window_focused && self.overlay.is_none();
            let search = self.find.as_mut().filter(|find| find.pane == Some(id)).and_then(|find| find.search.as_mut());
            let asks = pane.view.show(ui, id, text, rect, session, &look, active, search);
            for ask in asks {
                match ask {
                    Ask::Focus => self.tabs[self.active].focus = id,
                    Ask::Copy => {
                        self.tabs[self.active].focus = id;
                        self.copy();
                    }
                    Ask::Paste => {
                        self.tabs[self.active].focus = id;
                        self.paste();
                    }
                    Ask::Open(address) => platform::open(&address),
                    Ask::Zoom(steps) => self.zoom(steps),
                }
            }
            self.pane_marks(ui, rect, id);
        }

        for divider in dividers {
            let grip = divider.rect.expand(2.0);
            let response =
                ui.interact(grip, ui.scope_id().with(("divider", &divider.path)), egui::Sense::DRAG | egui::Sense::CLICK);
            if response.hovered() || response.dragged() {
                ui.set_cursor_icon(if divider.split == Split::Right {
                    egui::CursorIcon::ResizeHorizontal
                } else {
                    egui::CursorIcon::ResizeVertical
                });
            }
            let share = response.interact_pointer_pos().filter(|_| response.dragged()).map(|at| match divider.split {
                Split::Right => (at.x - divider.space.left()) / divider.space.width(),
                Split::Down => (at.y - divider.space.top()) / divider.space.height(),
            });
            if response.double_clicked() {
                self.tabs[self.active].root.set_share(&divider.path, 0.5);
            } else if let Some(share) = share {
                self.tabs[self.active].root.set_share(&divider.path, share);
            }
        }
    }

    /// Asks for the next frame only when something moves.
    fn schedule(&self, ctx: &egui::Context) {
        let (focused, minimized) = ctx.input(|input| (input.focused, input.viewport().minimized.unwrap_or(false)));
        let busy = self.around() != Lasting::Idle || self.milo.moment().is_some();
        let wait = match self.config.motion {
            _ if minimized => 1000,
            Motion::Off => {
                if self.config.cursor_blink && focused {
                    530
                } else {
                    1000
                }
            }
            _ if self.walk.airborne() || self.walk.moving && self.walk.running() => 16,
            _ if self.walk.moving => 33,
            _ if !focused && !busy => 1000,
            _ if self.milo.asleep(self.now) && !busy => 440,
            Motion::Calm => 220,
            Motion::Full => 110,
        };
        ctx.request_repaint_after(Duration::from_millis(wait));
    }
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if self.config.glass > 0.0 { [0.0; 4] } else { self.theme.glass().to_normalized_gamma_f32() }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.now = Instant::now();
        self.watch_settings(&ctx);
        self.hear_news(&ctx);
        self.keyboard(ui);

        let window = ui.max_rect();
        let layout = self.layout(ui, window);
        self.prepare_glass(ui, &layout);
        self.paint_backdrop(ui, &layout);
        self.show_panes(ui, &layout);
        if self.overlay.is_some() {
            let dark = if self.theme.light { 0.12 } else { 0.32 };
            ui.painter().rect_filled(window, 0, crate::theme::fade(egui::Color32::BLACK, dark * self.shown));
        }
        // The frame comes under everything that follows, but takes its shape
        // from it. So keep its place, and fill that in afterwards.
        let place = ui.painter().add(egui::Shape::Noop);
        self.parts.clear();
        self.paint_window(ui, &layout);
        self.show_find(ui, &layout);
        self.show_overlay(ui, &layout);
        let frame = self.frame_shape(ui, &layout);
        ui.painter().set(place, frame);
        self.show_tip(ui, &layout);
        crate::ui::window::resize_edges(ui, window);

        if ctx.input(|input| input.viewport().close_requested()) && !self.quitting {
            let panes: Vec<PaneId> = self.panes.keys().copied().collect();
            if self.config.confirm_close && self.busy(&panes).is_some() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.open(Overlay::CloseWarning(Closing::Window));
            }
        }
        if self.quitting || self.tabs.is_empty() {
            self.quitting = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        self.schedule(&ctx);
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.save_tabs();
    }
}

/// Keeps a rectangle from turning inside out in a tiny window.
trait Sane {
    fn max_size(self, within: Rect) -> Rect;
}
impl Sane for Rect {
    fn max_size(self, within: Rect) -> Rect {
        if self.width() < 20.0 || self.height() < 20.0 { within } else { self }
    }
}

/// "850 ms", "3.2 s", "4 min 10 s", "2 h 5 min"
pub fn duration_words(time: Duration) -> String {
    let seconds = time.as_secs();
    match seconds {
        0 if time.as_millis() < 1000 => format!("{} ms", time.as_millis()),
        0..60 => format!("{:.1} s", time.as_secs_f32()),
        60..3600 => format!("{} min {} s", seconds / 60, seconds % 60),
        _ => format!("{} h {} min", seconds / 3600, seconds / 60 % 60),
    }
}

/// A dropped file as you would type its path. Linux sees `C:\` as `/mnt/c/`.
fn path_to_type(path: &str, linux: bool) -> String {
    let path = match path.split_once(":\\") {
        Some((drive, rest)) if linux => format!("/mnt/{}/{}", drive.to_lowercase(), rest.replace('\\', "/")),
        _ => path.to_owned(),
    };
    if path.contains([' ', '&', '(', ')', ';', '\'']) { format!("\"{path}\"") } else { path }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_read_naturally() {
        let words = |ms| duration_words(Duration::from_millis(ms));
        assert_eq!([words(850), words(3240), words(250_000), words(7_500_000)], ["850 ms", "3.2 s", "4 min 10 s", "2 h 5 min"]);
    }

    #[test]
    fn dropped_files() {
        assert_eq!(path_to_type(r"C:\my code\a.txt", false), r#""C:\my code\a.txt""#);
        assert_eq!(path_to_type(r"C:\code\a.txt", true), "/mnt/c/code/a.txt");
    }

    #[test]
    fn saved_tabs_survive_a_round_trip() {
        let leaf = |name: &str| Node::Leaf(Saved { shell: name.into(), folder: Some(r"C:\code".into()) });
        let root = Node::Branch {
            split: Split::Down,
            share: 0.3,
            first: Box::new(leaf("Ubuntu")),
            second: Box::new(leaf("PowerShell 7")),
        };
        let saved = SavedTabs { active: 0, tabs: vec![SavedTab { name: None, color: Some(2), root: root.clone() }] };
        let text = toml::to_string(&saved).unwrap();
        assert_eq!(toml::from_str::<SavedTabs>(&text).unwrap().tabs[0].root, root);
    }
}
