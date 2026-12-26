//! Settings slide in from the right. Every change shows at once and is saved
//! to the settings file.

use eframe::egui::{Align2, Rect, ScrollArea, Ui, UiBuilder, pos2, vec2};

use super::field;
use super::glass::Sort;
use super::icons;
use super::kit::{Kit, Pen, heading};
use super::window::Layout;
use crate::actions::{ACTIONS, Action};
use crate::app::App;
use crate::config::{Backdrop, Bell, Config, Cursor, MiloSize, Motion};
use crate::platform;
use crate::theme::{SCHEMES, Theme, fade, mix};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Section {
    Look,
    Text,
    Terminal,
    Shells,
    Keys,
}

const SECTIONS: [(Section, &str); 5] = [
    (Section::Look, "Look"),
    (Section::Text, "Text"),
    (Section::Terminal, "Terminal"),
    (Section::Shells, "Shells"),
    (Section::Keys, "Keys"),
];

/// A row with a name on the left. Returns the space for its control.
fn row(ui: &mut Ui, theme: &Theme, name: &str, height: f32) -> Rect {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), eframe::egui::Sense::HOVER);
    let kit = Kit::new(ui, theme);
    kit.pen.text(rect.left_center(), Align2::LEFT_CENTER, name, kit.font(12.0), theme.text);
    rect
}

fn title(ui: &mut Ui, theme: &Theme, words: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), eframe::egui::Sense::HOVER);
    Pen::new(ui).text(rect.left_bottom() - vec2(0.0, 6.0), Align2::LEFT_BOTTOM, words, heading(17.0), theme.text);
}

fn toggle(ui: &mut Ui, theme: &Theme, name: &str, value: &mut bool) {
    let rect = row(ui, theme, name, 36.0);
    let spot = Rect::from_center_size(rect.right_center() - vec2(24.0, 0.0), vec2(44.0, 22.0));
    if Kit::new(ui, theme).toggle(spot, name, *value) {
        *value = !*value;
    }
}

fn slider(ui: &mut Ui, theme: &Theme, name: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>, step: f32, unit: &str) {
    let rect = row(ui, theme, name, 36.0);
    let kit = Kit::new(ui, theme);
    let words = if step < 1.0 { format!("{value:.2}{unit}") } else { format!("{value:.0}{unit}") };
    kit.pen.text(rect.right_center(), Align2::RIGHT_CENTER, words, kit.font(12.0), theme.muted);
    let line = Rect::from_min_max(pos2(rect.right() - 224.0, rect.top()), pos2(rect.right() - 60.0, rect.bottom()));
    if let Some(new) = kit.slider(line, name, *value, range) {
        *value = (new / step).round() * step;
    }
}

/// A row of buttons of which one is on.
fn choice<T: Copy + PartialEq>(ui: &mut Ui, theme: &Theme, name: &str, value: &mut T, all: &[(T, &str)]) {
    let words: Vec<(T, String)> = all.iter().map(|(v, w)| (*v, (*w).to_owned())).collect();
    if let Some(new) = chips(ui, theme, name, &words, |v| v == value) {
        *value = new;
    }
}

fn chips<T: Clone>(ui: &mut Ui, theme: &Theme, name: &str, all: &[(T, String)], is_on: impl Fn(&T) -> bool) -> Option<T> {
    if !name.is_empty() {
        row(ui, theme, name, 28.0);
    }
    let mut chosen = None;
    let width = ui.available_width();
    // Break into lines first, to know the height.
    let font = Kit::new(ui, theme).font(12.0);
    let mut spots = Vec::new();
    let (mut x, mut y) = (0.0, 0.0);
    for (_, words) in all {
        let wide = ui.painter().layout_no_wrap(words.clone(), font.clone(), theme.text).size().x + 24.0;
        if x + wide > width && x > 0.0 {
            (x, y) = (0.0, y + 34.0);
        }
        spots.push(Rect::from_min_size(pos2(x, y), vec2(wide, 28.0)));
        x += wide + 6.0;
    }
    let (rect, _) = ui.allocate_exact_size(vec2(width, y + 36.0), eframe::egui::Sense::HOVER);
    let kit = Kit::new(ui, theme);
    for (spot, (value, words)) in spots.iter().zip(all) {
        if kit.button(spot.translate(rect.min.to_vec2()), (name, words), words, is_on(value)).clicked() {
            chosen = Some(value.clone());
        }
    }
    chosen
}

fn note(ui: &mut Ui, theme: &Theme, words: &str) {
    let kit = Kit::new(ui, theme);
    let galley = kit.pen.painter.layout(words.to_owned(), kit.font(11.0), theme.muted, ui.available_width());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), galley.size().y + 10.0), eframe::egui::Sense::HOVER);
    ui.painter().galley(rect.min, galley, theme.muted);
}

fn button(ui: &mut Ui, theme: &Theme, words: &str) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), eframe::egui::Sense::HOVER);
    let kit = Kit::new(ui, theme);
    let wide = kit.pen.painter.layout_no_wrap(words.to_owned(), kit.font(12.0), theme.text).size().x + 28.0;
    kit.button(Rect::from_min_size(rect.min + vec2(0.0, 4.0), vec2(wide, 28.0)), words, words, false).clicked()
}

fn text_line(ui: &mut Ui, theme: &Theme, id: &str, text: &mut String, hint: &str) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), eframe::egui::Sense::HOVER);
    Kit::new(ui, theme).glass((id, "well"), rect.shrink2(vec2(0.0, 3.0)), 8.0, Sort::Well);
    let font = Kit::new(ui, theme).font(12.0);
    field(ui, rect.shrink2(vec2(12.0, 6.0)), id, text, hint, font, theme).changed()
}

impl App {
    pub fn show_settings(&mut self, ui: &mut Ui, layout: &Layout, section: &mut Section, come: f32) {
        let theme = self.theme.clone();
        let width = 470.0_f32.min(layout.window.width() - 24.0);
        let rect = Rect::from_min_max(
            pos2(layout.window.right() - 4.0 - width + (1.0 - come) * (width + 20.0), layout.window.top() + 40.0),
            pos2(layout.window.right() - 4.0 + (1.0 - come) * (width + 20.0), layout.window.bottom()),
        );
        let whole = Rect::from_min_max(pos2(rect.left(), layout.window.top() - 60.0), rect.max + vec2(80.0, 60.0));
        self.attach(whole, 24.0);
        {
            let kit = Kit::new(ui, &theme);
            kit.hit(rect.with_min_y(layout.window.top() + 44.0), "settings");
            kit.pen.text(rect.min + vec2(20.0, 16.0), Align2::LEFT_TOP, "Settings", heading(24.0), theme.text);
            let close = Rect::from_center_size(rect.right_top() + vec2(-28.0, 30.0), vec2(30.0, 28.0));
            if kit.icon_button(close, "close settings", icons::CLOSE, "Close  Esc").clicked() {
                self.dismiss();
            }
            let wide = (rect.width() - 40.0) / SECTIONS.len() as f32;
            let tray = Rect::from_min_size(rect.min + vec2(18.0, 54.0), vec2(rect.width() - 36.0, 34.0));
            kit.glass("sections", tray, 10.0, Sort::Well);
            let section_at = |i: usize| Rect::from_min_size(tray.min + vec2(2.0 + i as f32 * wide, 2.0), vec2(wide, 30.0));
            let chosen = SECTIONS.iter().position(|(which, _)| which == section).unwrap_or(0);
            // Moves along with the panel while that slides in.
            if come < 1.0 - 1e-3 {
                kit.glass("section still", section_at(chosen), 8.0, Sort::Gel(theme.accent, 0.35));
            }
            let place = (come >= 1.0 - 1e-3).then(|| section_at(chosen));
            ui.painter().add(kit.drop("section", place, 8.0, Sort::Gel(theme.accent, 0.35)));
            for (i, (which, words)) in SECTIONS.into_iter().enumerate() {
                let response = kit.hit(section_at(i), ("section", words));
                let near = *section == which || response.hovered();
                let ink = if near { theme.text } else { theme.muted };
                kit.pen.text(section_at(i).center(), Align2::CENTER_CENTER, words, kit.font(12.0), ink);
                if response.clicked() {
                    *section = which;
                }
            }
        }
        let inside = Rect::from_min_max(rect.min + vec2(20.0, 94.0), rect.max - vec2(14.0, 14.0));
        ui.scope_builder(UiBuilder::new().max_rect(inside), |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
            ScrollArea::vertical().id_salt(*section).auto_shrink(false).show(ui, |ui| {
                ui.set_max_width(inside.width() - 14.0);
                match *section {
                    Section::Look => self.look_settings(ui, &theme),
                    Section::Text => self.text_settings(ui, &theme),
                    Section::Terminal => self.terminal_settings(ui, &theme),
                    Section::Shells => self.shell_settings(ui, &theme),
                    Section::Keys => self.key_list(ui, &theme),
                }
                ui.add_space(12.0);
            });
        });
    }

    fn look_settings(&mut self, ui: &mut Ui, theme: &Theme) {
        title(ui, theme, "Background");
        toggle(ui, theme, "Show it", &mut self.config.background);
        // The switch above is there for nothing at all.
        choice(ui, theme, "", &mut self.config.backdrop, &Backdrop::ALL[..2]);
        if self.config.backdrop == Backdrop::Picture {
            text_line(ui, theme, "picture", &mut self.config.picture, "Path of the picture, or drop one here");
            let dropped = ui.input(|input| input.raw.dropped_files.first().map(|file| file.path().to_owned()));
            if let Some(path) = dropped {
                self.config.picture = path.to_string_lossy().into_owned();
            }
            toggle(ui, theme, "Turn it into pixels", &mut self.config.pixelate_picture);
            toggle(ui, theme, "Take the colours from it", &mut self.config.colors_from_picture);
        }
        slider(ui, theme, "Strength", &mut self.config.scenery, 0.0..=100.0, 1.0, "%");

        title(ui, theme, "Glass");
        slider(ui, theme, "See your desktop", &mut self.config.glass, 0.0..=100.0, 1.0, "%");
        note(ui, theme, "Windows 11 frosts what is behind the window. It pauses that while you use another window.");

        title(ui, theme, "Colours");
        self.scheme_cards(ui, theme);

        title(ui, theme, "Milo");
        choice(ui, theme, "", &mut self.config.milo, MiloSize::ALL);
        title(ui, theme, "Commands");
        toggle(ui, theme, "A card around long and failed ones", &mut self.config.cards);
        title(ui, theme, "Movement");
        choice(ui, theme, "", &mut self.config.motion, Motion::ALL);
    }

    fn scheme_cards(&mut self, ui: &mut Ui, theme: &Theme) {
        const COLUMNS: usize = 3;
        let gap = 8.0;
        let size = vec2((ui.available_width() - gap * (COLUMNS - 1) as f32) / COLUMNS as f32, 56.0);
        let lines = SCHEMES.len().div_ceil(COLUMNS);
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), lines as f32 * (size.y + gap)), eframe::egui::Sense::HOVER);
        let kit = Kit::new(ui, theme);
        for (i, scheme) in SCHEMES.iter().enumerate() {
            let corner = rect.min + vec2((i % COLUMNS) as f32 * (size.x + gap), (i / COLUMNS) as f32 * (size.y + gap));
            let card = Rect::from_min_size(corner, size);
            let colors = Theme::named(scheme.name);
            let response = kit.hit(card, ("scheme", i));
            kit.pen.fill(card, 10.0, colors.background);
            let on = self.config.scheme == scheme.name;
            let edge = if on {
                theme.accent
            } else {
                mix(theme.line, theme.text, 0.5 * kit.ease(("scheme hover", i), response.hovered()))
            };
            kit.pen.outline(card, 10.0, edge);
            kit.pen.text_within(card.min + vec2(10.0, 17.0), size.x - 20.0, scheme.name, kit.font(11.0), colors.text);
            for (k, color) in [colors.accent].into_iter().chain((1..7).map(|k| colors.ansi[k])).enumerate() {
                let wide = if k == 0 { 20.0 } else { 10.0 };
                let x = if k == 0 { 0.0 } else { 12.0 + k as f32 * 12.0 };
                kit.pen.fill(Rect::from_min_size(card.min + vec2(10.0 + x, 34.0), vec2(wide, 10.0)), 3.0, color);
            }
            if response.clicked() {
                self.config.scheme = scheme.name.into();
            }
        }
    }

    fn text_settings(&mut self, ui: &mut Ui, theme: &Theme) {
        title(ui, theme, "Font");
        let mut fonts: Vec<(String, String)> = self.fonts.iter().map(|name| ((*name).to_owned(), (*name).to_owned())).collect();
        if !self.fonts.contains(&self.config.font.as_str()) {
            let short = self.config.font.rsplit(['/', '\\']).next().unwrap_or("").to_owned();
            fonts.push((self.config.font.clone(), short));
        }
        let font = self.config.font.clone();
        if let Some(new) = chips(ui, theme, "", &fonts, |name| *name == font) {
            self.config.font = new;
        }
        if self.config.font == crate::config::PIXEL_FONT {
            note(ui, theme, "The pixel font moves to the nearest size at which it is sharp.");
        }
        slider(ui, theme, "Size", &mut self.config.font_size, 8.0..=32.0, 1.0, "");
        slider(ui, theme, "Line height", &mut self.config.line_height, 0.9..=1.8, 0.05, "");
        slider(ui, theme, "Space around the text", &mut self.config.padding, 0.0..=160.0, 1.0, "");
        title(ui, theme, "Cursor");
        choice(ui, theme, "", &mut self.config.cursor, Cursor::ALL);
        toggle(ui, theme, "Blink", &mut self.config.cursor_blink);
    }

    fn terminal_settings(&mut self, ui: &mut Ui, theme: &Theme) {
        title(ui, theme, "Copy and paste");
        toggle(ui, theme, "Copy as soon as you select", &mut self.config.copy_on_select);
        toggle(ui, theme, "Paste with a right-click", &mut self.config.right_click_paste);
        toggle(ui, theme, "Ask before pasting several lines", &mut self.config.warn_multiline_paste);
        title(ui, theme, "Window");
        toggle(ui, theme, "Reopen my tabs at the start", &mut self.config.restore_tabs);
        toggle(ui, theme, "Ask before stopping a command", &mut self.config.confirm_close);
        toggle(ui, theme, "Keep the window on top", &mut self.config.always_on_top);
        toggle(ui, theme, "Start maximized", &mut self.config.start_maximized);
        toggle(ui, theme, "Windows key + ` shows and hides Veloci", &mut self.config.summon_key);
        note(ui, theme, "A change to this key counts from the next start.");
        if cfg!(windows) {
            let there = platform::in_explorer_menu();
            let mut wanted = there;
            toggle(ui, theme, "\"Open in Veloci\" when right-clicking a folder", &mut wanted);
            if wanted != there
                && let Err(error) = platform::set_explorer_menu(wanted)
            {
                self.say(&format!("Windows didn't change the menu: {error}"), 6.0);
            }
        }
        title(ui, theme, "Output");
        let mut lines = self.config.scrollback as f32;
        slider(ui, theme, "Lines to keep", &mut lines, 1000.0..=100_000.0, 1000.0, "");
        self.config.scrollback = lines as usize;
        choice(ui, theme, "When a program rings the bell", &mut self.config.bell, Bell::ALL);
        toggle(ui, theme, "Greet you in new tabs", &mut self.config.greeting);
        if self.config.greeting {
            text_line(ui, theme, "your name", &mut self.config.your_name, "What to call you. Empty for your name in Windows");
        }
        title(ui, theme, "Milo's ears");
        toggle(ui, theme, "Follow what commands do", &mut self.config.shell_integration);
        if self.config.shell_integration {
            toggle(ui, theme, "Short prompt, for new tabs", &mut self.config.short_prompt);
        }
        note(
            ui,
            theme,
            "Adds invisible marks to the prompt, so that Milo knows when a command starts, ends or fails. Counts for new tabs.",
        );
        if button(ui, theme, "Open the settings file") {
            self.run(ui.ctx(), Action::SettingsFile);
        }
        if button(ui, theme, "Back to the original settings") {
            // Your own shells and keys stay.
            self.config = Config { profiles: self.config.profiles.clone(), keys: self.config.keys.clone(), ..Config::default() };
        }
    }

    fn shell_settings(&mut self, ui: &mut Ui, theme: &Theme) {
        title(ui, theme, "Shells on this computer");
        note(ui, theme, "Click a name to open it in new tabs from now on. The eye hides it from the list.");
        let default = self.default_profile();
        for index in 0..self.profiles.len() {
            let profile = self.profiles[index].clone();
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), eframe::egui::Sense::HOVER);
            let kit = Kit::new(ui, theme);
            let hidden = self.config.hidden_profiles.contains(&profile.name);
            let body = Rect::from_min_max(rect.min, rect.max - vec2(42.0, 2.0));
            let response = kit.hit(body, ("shell row", index));
            let on = kit.ease(("shell row hover", index), response.hovered());
            if index == default {
                kit.glass(("default", index), body, 8.0, Sort::Gel(theme.accent, 0.2));
            }
            kit.pen.painter.add(kit.slab(("shell lens", index), body, 8.0, Sort::Lens, on));
            let strength = if hidden { 0.4 } else { 1.0 };
            kit.pen.sign(body.left_center() + vec2(24.0, 0.0), profile.sign(), fade(theme.accent, strength));
            kit.pen.text_within(
                body.left_center() + vec2(48.0, 0.0),
                body.width() - 130.0,
                &profile.name,
                kit.font(12.0),
                fade(theme.text, strength),
            );
            if index == default {
                kit.pen.text(
                    body.right_center() - vec2(12.0, 0.0),
                    Align2::RIGHT_CENTER,
                    "default",
                    kit.font(11.0),
                    theme.accent,
                );
            }
            if response.clicked() {
                self.config.default_profile = profile.name.clone();
                self.config.hidden_profiles.retain(|name| *name != profile.name);
            }
            let eye = Rect::from_center_size(rect.right_center() - vec2(18.0, 0.0), vec2(32.0, 30.0));
            let tip = if hidden { "Show in the list" } else { "Hide from the list" };
            let art = if hidden { icons::EYE_OFF } else { icons::EYE };
            let clicked = kit.icon_button(eye, &format!("eye {index}"), art, tip).clicked();
            if clicked && hidden {
                self.config.hidden_profiles.retain(|name| *name != profile.name);
            } else if clicked && index != default {
                self.config.hidden_profiles.push(profile.name);
            }
        }
        title(ui, theme, "Your own");
        note(
            ui,
            theme,
            "Add any program in the settings file, like this:\n\n[[profiles]]\nname = \"Python\"\ncommand = \"python -i\"\nfolder = 'C:\\code'",
        );
        if button(ui, theme, "Open the settings file") {
            self.run(ui.ctx(), Action::SettingsFile);
        }
    }

    fn key_list(&mut self, ui: &mut Ui, theme: &Theme) {
        note(
            ui,
            theme,
            "Change a key in the settings file. The name for it is on the right.\n\n[keys]\n\"ctrl+shift+m\" = \"zoom-pane\"",
        );
        for (action, name, words, _) in ACTIONS {
            let rect = row(ui, theme, words, 40.0);
            let kit = Kit::new(ui, theme);
            let keys = self.keymap.words(*action);
            let ink = if keys.is_empty() { theme.muted } else { theme.accent };
            let keys = if keys.is_empty() { "no key".to_owned() } else { keys };
            kit.pen.text(rect.right_center() - vec2(0.0, 8.0), Align2::RIGHT_CENTER, keys, kit.font(12.0), ink);
            kit.pen.text(rect.right_center() + vec2(0.0, 9.0), Align2::RIGHT_CENTER, name, kit.font(11.0), theme.muted);
        }
        if button(ui, theme, "Open the settings file ") {
            self.run(ui.ctx(), Action::SettingsFile);
        }
    }
}
