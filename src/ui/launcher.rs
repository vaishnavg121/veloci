//! The launcher rises from the bottom, as in Caelestia. Type to find a shell,
//! a tab, an action or a colour scheme. `>` shows only actions.

use eframe::egui::{Rect, Ui, pos2, vec2};

use super::field;
use super::glass::Sort;
use super::icons;
use super::kit::Kit;
use super::window::Layout;
use crate::actions::{ACTIONS, Action};
use crate::app::App;
use crate::panes::Split;
use crate::theme::{SCHEMES, mix};

#[derive(Default)]
pub struct Launcher {
    pub text: String,
    pub chosen: usize,
}

#[derive(Clone)]
enum Does {
    Open(usize),
    Tab(usize),
    Act(Action),
    Scheme(&'static str),
    Type(String),
}

#[derive(Clone)]
pub struct Entry {
    words: String,
    keys: String,
    does: Does,
}

const ROW: f32 = 38.0;
const ROWS: usize = 8;

/// How well `words` fits what was typed: lower is better, `None` is not at all.
fn fit(words: &str, typed: &str) -> Option<usize> {
    let (words, typed) = (words.to_lowercase(), typed.trim().to_lowercase());
    if words.starts_with(&typed) {
        return Some(0);
    }
    if typed.split_whitespace().all(|part| words.split_whitespace().any(|word| word.starts_with(part))) {
        return Some(1);
    }
    if typed.split_whitespace().all(|part| words.contains(part)) {
        return Some(2);
    }
    // The letters in the right order, such as "wps" for Windows PowerShell.
    let mut letters = words.chars();
    typed.chars().filter(|c| !c.is_whitespace()).all(|c| letters.any(|l| l == c)).then_some(3)
}

impl App {
    pub fn launcher_entries(&self, typed: &str) -> Vec<Entry> {
        let (only_actions, typed) = typed.trim_start().strip_prefix('>').map_or((false, typed), |rest| (true, rest));
        let mut all = Vec::new();
        if !only_actions {
            for (n, (index, profile)) in self.visible_profiles().into_iter().enumerate() {
                all.push(Entry { words: profile.name, keys: self.keymap.words(Action::OpenProfile(n)), does: Does::Open(index) });
            }
            if self.tabs.len() > 1 {
                for index in 0..self.tabs.len() {
                    all.push(Entry {
                        words: format!("Tab {}: {}", index + 1, self.tab_title(index)),
                        keys: self.keymap.words(Action::GoToTab(index)),
                        does: Does::Tab(index),
                    });
                }
            }
        }
        all.extend(ACTIONS.iter().filter(|row| row.0 != Action::Launcher).map(|(action, _, words, _)| Entry {
            words: (*words).to_owned(),
            keys: self.keymap.words(*action),
            does: Does::Act(*action),
        }));
        if typed.trim().is_empty() {
            return all;
        }
        all.extend(SCHEMES.iter().map(|scheme| Entry {
            words: format!("Colours: {}", scheme.name),
            keys: String::new(),
            does: Does::Scheme(scheme.name),
        }));
        let mut found: Vec<(usize, Entry)> =
            all.into_iter().filter_map(|entry| Some((fit(&entry.words, typed)?, entry))).collect();
        found.sort_by_key(|(rank, _)| *rank);
        let mut found: Vec<Entry> = found.into_iter().map(|(_, entry)| entry).collect();
        if !only_actions {
            found.push(Entry {
                words: format!("Type it into the shell: {typed}"),
                keys: String::new(),
                does: Does::Type(typed.to_owned()),
            });
        }
        found
    }

    /// `beside` opens a shell in a split pane instead of a new tab.
    pub fn launch(&mut self, ctx: &eframe::egui::Context, entry: Entry, beside: bool) {
        self.dismiss();
        match entry.does {
            Does::Open(index) if beside => self.split(Split::Right, Some(index)),
            Does::Open(index) => self.open_profile(index, None),
            Does::Tab(index) => self.go_to(index),
            Does::Act(action) => self.run(ctx, action),
            Does::Scheme(name) => self.config.scheme = name.into(),
            Does::Type(text) => self.paste_text(&text),
        }
    }

    pub fn show_launcher(&mut self, ui: &mut Ui, layout: &Layout, state: &mut Launcher, come: f32) {
        let theme = self.theme.clone();
        let entries = self.launcher_entries(&state.text);
        state.chosen = state.chosen.min(entries.len().saturating_sub(1));
        let rows = ROWS.min(((layout.window.height() - 150.0) / ROW) as usize).max(2);
        let shown = entries.len().min(rows);
        let first = (state.chosen + 1).saturating_sub(shown);

        let width = 600.0_f32.min(layout.window.width() - 32.0);
        let height = shown as f32 * ROW + 74.0;
        let bottom = layout.window.bottom() - 4.0 + (1.0 - come) * (height + 20.0);
        let rect = Rect::from_min_size(pos2(layout.hole.center().x - width / 2.0, bottom - height), vec2(width, height));
        let rect = rect.translate(vec2((layout.window.left() + 16.0 - rect.left()).max(0.0), 0.0));
        Kit::new(ui, &theme).hit(rect, "launcher");
        self.attach(rect.with_max_y(rect.bottom() + 60.0), 24.0);

        let pointer_moved = ui.input(|input| input.pointer.delta() != vec2(0.0, 0.0));
        let mut launched = None;
        {
            let kit = Kit::new(ui, &theme);
            let row_at = |slot: usize| {
                Rect::from_min_size(rect.min + vec2(12.0, 12.0 + slot as f32 * ROW), vec2(rect.width() - 24.0, ROW))
            };
            // Moves along with the panel while that rises.
            let chosen = (shown > 0 && come >= 1.0 - 1e-3).then(|| row_at(state.chosen - first));
            if come < 1.0 - 1e-3 && shown > 0 {
                kit.glass("chosen still", row_at(state.chosen - first), 12.0, Sort::Gel(theme.accent, 0.3));
            }
            ui.painter().add(kit.drop("chosen", chosen, 12.0, Sort::Gel(theme.accent, 0.3)));
            for (slot, index) in (first..first + shown).enumerate() {
                let entry = &entries[index];
                let row = row_at(slot);
                let response = kit.hit(row, ("entry", slot));
                if response.hovered() && pointer_moved {
                    state.chosen = index;
                }
                let on = index == state.chosen;
                let ink = if on { theme.text } else { mix(theme.muted, theme.text, 0.75) };
                let quiet = if on { theme.text } else { theme.muted };
                let spot = row.left_center() + vec2(24.0, 0.0);
                match &entry.does {
                    Does::Open(index) => {
                        kit.pen.sign(spot, self.profiles[*index].sign(), if on { theme.accent } else { quiet });
                    }
                    Does::Scheme(name) => {
                        let scheme = crate::theme::Theme::named(name);
                        for (i, color) in [scheme.background, scheme.accent, scheme.third].into_iter().enumerate() {
                            kit.pen.fill(
                                Rect::from_center_size(spot + vec2(i as f32 * 7.0 - 7.0, 0.0), vec2(11.0, 11.0)),
                                9.0,
                                color,
                            );
                        }
                    }
                    Does::Tab(_) => kit.icon(spot, icons::WINDOW, quiet),
                    Does::Type(_) => kit.icon(spot, icons::LAUNCHER, quiet),
                    Does::Act(action) => kit.icon(spot, action_icon(*action), quiet),
                }
                let keys = kit.pen.text(
                    row.right_center() - vec2(12.0, 0.0),
                    eframe::egui::Align2::RIGHT_CENTER,
                    &entry.keys,
                    kit.font(11.0),
                    quiet,
                );
                kit.pen.text_within(
                    row.left_center() + vec2(48.0, 0.0),
                    keys.left() - row.left() - 60.0,
                    &entry.words,
                    kit.font(13.0),
                    ink,
                );
                if response.clicked() {
                    launched = Some(entry.clone());
                }
            }
            let input = Rect::from_min_max(pos2(rect.left() + 12.0, rect.bottom() - 50.0), rect.max - vec2(12.0, 12.0));
            kit.glass("launcher well", input, 12.0, Sort::Well);
            kit.icon(input.left_center() + vec2(22.0, 0.0), icons::SEARCH, theme.muted);
        }
        let line = Rect::from_min_max(pos2(rect.left() + 58.0, rect.bottom() - 44.0), rect.max - vec2(24.0, 18.0));
        let font = Kit::new(ui, &theme).font(13.0);
        let response = field(ui, line, "launcher", &mut state.text, "Search, or > for actions", font, &theme);
        if !self.closing {
            response.request_focus();
        }
        if response.changed() {
            state.chosen = 0;
        }
        if let Some(entry) = launched {
            self.launch(ui.ctx(), entry, false);
        }
    }
}

fn action_icon(action: Action) -> icons::Icon {
    match action {
        Action::NewTab | Action::PickProfile | Action::ReopenClosed => icons::PLUS,
        Action::SplitPane(Split::Down) => icons::SPLIT_DOWN,
        Action::SplitPane(_) | Action::SplitAuto | Action::SwapPane | Action::FocusPane(_) | Action::ResizePane(_) => {
            icons::SPLIT_RIGHT
        }
        Action::ClosePane | Action::CloseTab | Action::CloseOtherTabs | Action::Quit => icons::CLOSE,
        Action::Find => icons::SEARCH,
        Action::Settings | Action::SettingsFile => icons::SETTINGS,
        Action::NewAdminWindow => icons::SHIELD,
        Action::NewWindow | Action::Dashboard | Action::NextTab | Action::PreviousTab | Action::LastTab => icons::WINDOW,
        Action::Copy | Action::Paste | Action::SelectAll | Action::DuplicateTab => icons::COPY,
        Action::RenameTab => icons::PENCIL,
        Action::ColorTab | Action::NextScheme => icons::PALETTE,
        Action::ClearBuffer => icons::TRASH,
        Action::SaveOutput => icons::FOLDER,
        Action::RestartShell => icons::REFRESH,
        Action::Broadcast => icons::CAST,
        Action::AlwaysOnTop => icons::PIN,
        Action::ToggleMilo | Action::PetMilo => icons::HEART,
        Action::ToggleScenery | Action::MoreScenery | Action::LessScenery => icons::SCENERY,
        Action::FocusMode => icons::EYE,
        Action::Fullscreen | Action::ZoomPane => icons::FULLSCREEN,
        Action::BiggerText | Action::SmallerText | Action::ResetText => icons::TEXT,
        _ => icons::RIGHT,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_finds_what_you_mean() {
        assert_eq!(fit("Windows PowerShell", "win"), Some(0));
        assert_eq!(fit("Windows PowerShell", "power"), Some(1));
        assert_eq!(fit("Windows PowerShell", "shell"), Some(2));
        assert_eq!(fit("Windows PowerShell", "wps"), Some(3));
        assert_eq!(fit("Windows PowerShell", "ubuntu"), None);
    }
}
