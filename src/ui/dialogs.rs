//! Small things that open on top: the find bar, the list of shells, the tab
//! menu, renaming, and questions before something can't be undone. Also how
//! overlays come and go, and which keys they use.

use eframe::egui::{Align2, Color32, Event, Key, Modifiers, Pos2, Rect, Ui, pos2, vec2};

use super::glass::Sort;
use super::icons;
use super::kit::{Kit, heading};
use super::window::{Layout, find_spot, search_again};
use super::{field, launcher};
use crate::actions::Action;
use crate::app::{App, Overlay};
use crate::panes::{PaneId, Split};
use crate::platform;
use crate::theme::fade;
use crate::view::{Search, search_for};

/// What is about to be closed.
#[derive(Clone, PartialEq, Debug)]
pub enum Closing {
    Pane(PaneId),
    Tab(usize),
    /// Every tab but this one.
    Others(usize),
    Window,
}

pub struct FindBar {
    pub text: String,
    /// The field has the keyboard.
    pub typing: bool,
    pub search: Option<Search>,
    pub pane: Option<PaneId>,
}

impl FindBar {
    pub fn new() -> Self {
        Self { text: String::new(), typing: true, search: None, pane: None }
    }
}

/// Starts fast, goes a little too far and settles, like a spring.
fn springy(t: f32) -> f32 {
    let u = t.clamp(0.0, 1.0) - 1.0;
    1.0 + 1.9 * u.powi(3) + 0.9 * u.powi(2)
}

impl App {
    /// Keys while something is open.
    pub fn overlay_key(&mut self, ui: &mut Ui, key: Key, physical: Option<Key>, mods: Modifiers) {
        let action = self.keymap.find(key, physical, mods);
        if matches!(action, Some(Action::Paste)) {
            if let Some(text) = self.clipboard_text() {
                ui.input_mut(|input| input.events.push(Event::Paste(text)));
            }
            return;
        }
        if self.overlay.is_none() {
            match key {
                Key::Escape => self.find = None,
                Key::Enter => search_again(self, !mods.shift),
                _ if action == Some(Action::Find) => self.find = None,
                _ => {}
            }
            return;
        }
        // The key that opened something closes it again.
        if let Some(action @ (Action::Launcher | Action::Dashboard | Action::Settings | Action::PickProfile)) = action {
            self.run(ui.ctx(), action);
            return;
        }
        if key == Key::Escape {
            self.dismiss();
            return;
        }
        match self.overlay.take() {
            Some(Overlay::Launcher(state)) => self.launcher_key(ui, state, key, mods),
            Some(Overlay::Picker) => {
                self.overlay = Some(Overlay::Picker);
                let digit = Key::ALL.iter().position(|k| *k == key).zip(Key::ALL.iter().position(|k| *k == Key::Num1));
                if let Some((index, _)) = digit
                    .and_then(|(key, one)| key.checked_sub(one))
                    .filter(|n| *n < 9)
                    .and_then(|n| self.visible_profiles().get(n).cloned())
                {
                    self.dismiss();
                    self.open_profile(index, None);
                }
            }
            Some(Overlay::Rename { tab, text }) if key == Key::Enter => {
                self.rename(tab, &text);
                self.overlay = Some(Overlay::Rename { tab, text });
                self.dismiss();
            }
            Some(Overlay::PasteWarning(text)) if key == Key::Enter => {
                self.paste_text(&text);
                self.overlay = Some(Overlay::PasteWarning(text));
                self.dismiss();
            }
            other => self.overlay = other,
        }
    }

    fn rename(&mut self, tab: usize, text: &str) {
        if let Some(tab) = self.tabs.get_mut(tab) {
            // An empty name goes back to the automatic one.
            tab.name = Some(text.trim().to_owned()).filter(|name| !name.is_empty());
        }
    }

    pub fn show_overlay(&mut self, ui: &mut Ui, layout: &Layout) {
        let Some(mut overlay) = self.overlay.take() else { return };
        let seconds = ui.input(|input| input.stable_dt).min(0.1);
        let still = self.config.motion == crate::config::Motion::Off;
        self.shown = match (self.closing, still) {
            (true, true) => 0.0,
            (false, true) => 1.0,
            (true, _) => self.shown - seconds / 0.12,
            (false, _) => self.shown + seconds / 0.2,
        }
        .clamp(0.0, 1.0);
        if self.closing && self.shown <= 0.0 {
            self.closing = false;
            ui.ctx().request_repaint();
            return;
        }
        if self.closing || self.shown < 1.0 {
            ui.ctx().request_repaint();
        }

        // Darkens what is behind, and closes on a click beside the panel.
        let kit_theme = self.theme.clone();
        let kit = Kit::new(ui, &kit_theme);
        kit.pen.fill(layout.window, 0.0, fade(Color32::BLACK, 0.14 * self.shown));
        let beside =
            ui.interact(layout.window, ui.scope_id().with("beside"), eframe::egui::Sense::CLICK | eframe::egui::Sense::DRAG);
        if beside.clicked() || beside.secondary_clicked() {
            self.dismiss();
        }

        let come = if self.closing { self.shown } else { springy(self.shown) };
        match &mut overlay {
            Overlay::Launcher(state) => self.show_launcher(ui, layout, state, come),
            Overlay::Picker => self.show_picker(ui, layout, come),
            Overlay::Dashboard => self.show_dashboard(ui, layout, come),
            Overlay::Settings(section) => self.show_settings(ui, layout, section, come),
            Overlay::TabMenu { tab, at } => self.show_tab_menu(ui, layout, *tab, *at, come),
            Overlay::Rename { tab, text } => {
                let rect = self.dialog(ui, layout, come, 380.0, 128.0, "Rename tab");
                let theme = self.theme.clone();
                let line = Rect::from_min_size(rect.min + vec2(18.0, 48.0), vec2(rect.width() - 36.0, 26.0));
                Kit::new(ui, &theme).glass("rename well", line.expand2(vec2(8.0, 4.0)), 8.0, Sort::Well);
                let font = Kit::new(ui, &theme).font(13.0);
                field(ui, line, "rename", text, "Empty for the automatic name", font, &theme).request_focus();
                let kit = Kit::new(ui, &theme);
                if kit.button(right_button(rect, 0), "rename ok", "Rename", true).clicked() {
                    self.rename(*tab, text);
                    self.dismiss();
                }
            }
            Overlay::PasteWarning(text) => {
                let count = text.lines().count();
                let rect = self.dialog(ui, layout, come, 520.0, 250.0, &format!("Paste {count} lines?"));
                let theme = self.theme.clone();
                let kit = Kit::new(ui, &theme);
                kit.pen.text(
                    rect.min + vec2(18.0, 48.0),
                    Align2::LEFT_TOP,
                    "The shell runs each line as soon as it arrives.",
                    kit.font(12.0),
                    theme.muted,
                );
                let preview = Rect::from_min_max(rect.min + vec2(18.0, 74.0), rect.max - vec2(18.0, 56.0));
                kit.glass("preview", preview, 8.0, Sort::Well);
                for (i, line) in text.lines().take(5).enumerate() {
                    let words = if i == 4 && count > 5 { format!("and {} more", count - 4) } else { line.replace('\t', "  ") };
                    let ink = if i == 4 && count > 5 { theme.muted } else { theme.text };
                    kit.pen.text_within(
                        preview.min + vec2(10.0, 16.0 + i as f32 * 21.0),
                        preview.width() - 20.0,
                        &words,
                        kit.font(12.0),
                        ink,
                    );
                }
                if kit.button(right_button(rect, 0), "paste ok", "Paste", true).clicked() {
                    self.paste_text(text);
                    self.dismiss();
                }
                if kit.button(right_button(rect, 1), "paste no", "Cancel", false).clicked() {
                    self.dismiss();
                }
            }
            Overlay::CloseWarning(closing) => {
                let title = match closing {
                    Closing::Pane(_) => "Close this pane?",
                    Closing::Tab(_) => "Close this tab?",
                    Closing::Others(_) => "Close the other tabs?",
                    Closing::Window => "Close Veloci?",
                };
                let rect = self.dialog(ui, layout, come, 440.0, 128.0, title);
                let all: Vec<PaneId> = match closing {
                    Closing::Pane(id) => vec![*id],
                    Closing::Tab(index) => self.tabs.get(*index).map(|tab| tab.root.leaves()).unwrap_or_default(),
                    Closing::Others(_) | Closing::Window => self.panes.keys().copied().collect(),
                };
                let command = self.busy(&all).filter(|command| !command.is_empty());
                let words = command.map_or_else(
                    || "A command is still running. It will be stopped.".into(),
                    |c| format!("This is still running and will be stopped: {c}"),
                );
                let theme = self.theme.clone();
                let kit = Kit::new(ui, &theme);
                kit.pen.text_within(rect.min + vec2(18.0, 58.0), rect.width() - 36.0, &words, kit.font(12.0), theme.muted);
                if kit.button(right_button(rect, 0), "close ok", "Close", true).clicked() {
                    self.close_now(closing.clone());
                    self.dismiss();
                }
                if kit.button(right_button(rect, 1), "close no", "Keep open", false).clicked() {
                    self.dismiss();
                }
            }
        }
        // Something else may have opened meanwhile. Then that one stays.
        if self.overlay.is_none() {
            self.overlay = Some(overlay);
        }
    }

    /// A panel in the middle with a title. Returns where it is.
    fn dialog(&self, ui: &Ui, layout: &Layout, come: f32, width: f32, height: f32, title: &str) -> Rect {
        let center = layout.window.center() - vec2(0.0, 40.0 * come);
        let rect = Rect::from_center_size(center, vec2(width.min(layout.window.width() - 24.0), height));
        let kit = Kit::new(ui, &self.theme);
        // Clicks on the panel aren't clicks beside it.
        kit.hit(rect, "dialog");
        self.sheet(ui, layout, rect);
        kit.pen.text(rect.min + vec2(18.0, 14.0), Align2::LEFT_TOP, title, heading(20.0), self.theme.text);
        rect
    }

    fn show_picker(&mut self, ui: &Ui, layout: &Layout, come: f32) {
        let theme = self.theme.clone();
        let kit = Kit::new(ui, &theme);
        let shells = self.visible_profiles();
        const ROW: f32 = 42.0;
        let height = shells.len() as f32 * ROW + 56.0;
        let top = (layout.hole.top() + 6.0).min(layout.window.bottom() - height - 12.0).max(layout.window.top() + 8.0);
        let left = self.picker_at.min(layout.window.right() - 412.0).max(layout.window.left() + 8.0);
        let rect = Rect::from_min_size(pos2(left, top - (1.0 - come) * 40.0), vec2(400.0, height));
        kit.hit(rect, "picker");
        self.sheet(ui, layout, rect);
        kit.pen.text(rect.min + vec2(18.0, 12.0), Align2::LEFT_TOP, "New tab", heading(20.0), theme.text);

        let row_at =
            |n: usize| Rect::from_min_size(rect.min + vec2(8.0, 46.0 + n as f32 * ROW), vec2(rect.width() - 16.0, ROW - 2.0));
        let under = (0..shells.len()).map(row_at).find(|row| ui.rect_contains_pointer(*row));
        ui.painter().add(kit.drop("picker drop", under, 8.0, Sort::Lens));
        for (n, (index, profile)) in shells.into_iter().enumerate() {
            let row = row_at(n);
            let response = kit.hit(row, ("shell", index));
            let near = ui.rect_contains_pointer(row);
            kit.pen.tile(row.left_center() + vec2(24.0, 0.0), profile.icon(), 1.0);
            kit.pen.text_within(
                row.left_center() + vec2(48.0, 0.0),
                row.width() - 170.0,
                &profile.name,
                kit.font(13.0),
                theme.text,
            );
            if !near {
                let keys = self.keymap.words(Action::OpenProfile(n));
                kit.pen.text(row.right_center() - vec2(10.0, 0.0), Align2::RIGHT_CENTER, keys, kit.font(11.0), theme.muted);
            } else {
                let mut x = row.right() - 32.0;
                let mut button = |art, tip: &str| {
                    let at = Rect::from_center_size(pos2(x + 14.0, row.center().y), vec2(28.0, 28.0));
                    x -= 30.0;
                    kit.icon_button(at, &format!("{tip} {index}"), art, tip).clicked()
                };
                let down = button(icons::SPLIT_DOWN, "Open below in this tab");
                let right = button(icons::SPLIT_RIGHT, "Open beside in this tab");
                let admin = profile.can_be_admin() && !self.is_admin && button(icons::SHIELD, "Open as administrator");
                if admin {
                    self.dismiss();
                    if !platform::open_as_admin(&["-p".into(), profile.name.clone()]) {
                        self.say("No administrator window was opened.", 5.0);
                    }
                    return;
                }
                if right || down {
                    self.dismiss();
                    self.split(if right { Split::Right } else { Split::Down }, Some(index));
                    return;
                }
            }
            if response.clicked() {
                self.dismiss();
                self.open_profile(index, None);
            }
        }
    }

    fn show_tab_menu(&mut self, ui: &Ui, layout: &Layout, tab: usize, at: Pos2, come: f32) {
        const ITEMS: [(Action, icons::Icon, &str); 8] = [
            (Action::RenameTab, icons::PENCIL, "Rename"),
            (Action::ColorTab, icons::PALETTE, "Change colour"),
            (Action::DuplicateTab, icons::COPY, "Duplicate"),
            (Action::MoveTabLeft, icons::LEFT, "Move left"),
            (Action::MoveTabRight, icons::RIGHT, "Move right"),
            (Action::SaveOutput, icons::FOLDER, "Save the output"),
            (Action::CloseOtherTabs, icons::TRASH, "Close the others"),
            (Action::CloseTab, icons::CLOSE, "Close"),
        ];
        let theme = self.theme.clone();
        let kit = Kit::new(ui, &theme);
        let height = ITEMS.len() as f32 * 32.0 + 16.0;
        let top = (at.y + 8.0).min(layout.window.bottom() - height - 12.0) - (1.0 - come) * 24.0;
        let rect = Rect::from_min_size(pos2(at.x.min(layout.window.right() - 222.0), top), vec2(210.0, height));
        kit.hit(rect, "tab menu");
        self.sheet(ui, layout, rect);
        let row_at = |i: usize| Rect::from_min_size(rect.min + vec2(8.0, 8.0 + i as f32 * 32.0), vec2(rect.width() - 16.0, 32.0));
        let under = (0..ITEMS.len()).map(row_at).find(|row| ui.rect_contains_pointer(*row));
        ui.painter().add(kit.drop("menu drop", under, 8.0, Sort::Lens));
        for (i, (action, art, words)) in ITEMS.into_iter().enumerate() {
            let row = row_at(i);
            let response = kit.hit(row, ("menu", words));
            kit.icon(row.left_center() + vec2(18.0, 0.0), art, if under == Some(row) { theme.text } else { theme.muted });
            kit.pen.text(row.left_center() + vec2(36.0, 0.0), Align2::LEFT_CENTER, words, kit.font(12.0), theme.text);
            if response.clicked() {
                self.active = tab.min(self.tabs.len().saturating_sub(1));
                // The colours are quicker to go through with the menu open.
                if action != Action::ColorTab {
                    self.dismiss();
                }
                self.run(ui.ctx(), action);
            }
        }
    }

    pub fn show_find(&mut self, ui: &mut Ui, layout: &Layout) {
        let Some(mut find) = self.find.take() else { return };
        let theme = self.theme.clone();
        let rect = find_spot(self, layout);
        Kit::new(ui, &theme).hit(rect, "find");
        self.sheet(ui, layout, rect);
        let font = Kit::new(ui, &theme).font(13.0);
        let line = Rect::from_min_max(rect.min + vec2(38.0, 7.0), rect.max - vec2(106.0, 7.0));
        let response = field(ui, line, "find", &mut find.text, "Find", font, &theme);
        if find.typing && self.overlay.is_none() && find.search.is_none() && find.text.is_empty() {
            response.request_focus();
        }
        find.typing = response.has_focus() || response.gained_focus() || find.text.is_empty() && find.typing;
        let changed = response.changed();
        if changed {
            find.search = search_for(&find.text);
        }
        let nothing = !find.text.is_empty() && find.search.as_ref().is_none_or(|search| search.current.is_none()) && !changed;
        self.find = Some(find);
        if changed {
            search_again(self, true);
        }

        let kit = Kit::new(ui, &theme);
        kit.icon(rect.left_center() + vec2(20.0, 0.0), icons::SEARCH, if nothing { theme.bad } else { theme.muted });
        let button = |i: usize| Rect::from_center_size(rect.right_center() - vec2(20.0 + i as f32 * 32.0, 0.0), vec2(28.0, 28.0));
        if kit.icon_button(button(2), "older", icons::UP, "Older  Enter").clicked() {
            search_again(self, true);
        }
        if kit.icon_button(button(1), "newer", icons::DOWN, "Newer  Shift+Enter").clicked() {
            search_again(self, false);
        }
        if kit.icon_button(button(0), "close find", icons::CLOSE, "Close  Esc").clicked() {
            self.find = None;
        }
    }

    fn launcher_key(&mut self, ui: &Ui, mut state: launcher::Launcher, key: Key, mods: Modifiers) {
        let entries = self.launcher_entries(&state.text);
        let count = entries.len().max(1);
        match key {
            Key::ArrowDown | Key::Tab if !mods.shift => state.chosen = (state.chosen + 1) % count,
            Key::ArrowUp | Key::Tab => state.chosen = (state.chosen + count - 1) % count,
            Key::Enter => {
                let entry = entries.into_iter().nth(state.chosen);
                self.overlay = Some(Overlay::Launcher(state));
                if let Some(entry) = entry {
                    self.launch(ui.ctx(), entry, mods.alt);
                }
                return;
            }
            _ => {}
        }
        self.overlay = Some(Overlay::Launcher(state));
    }
}

/// The place of a dialog's button, counted from the right.
fn right_button(rect: Rect, n: usize) -> Rect {
    Rect::from_min_size(rect.max - vec2(18.0 + 112.0 * (n + 1) as f32 - 8.0, 42.0), vec2(104.0, 28.0))
}
