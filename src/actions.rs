//! Everything you can do, with its name and default keys. The launcher, the
//! shortcuts list and the settings file all use this one table. The keys are
//! those of Windows Terminal where it has the same action.

use eframe::egui::{Key, Modifiers};

use crate::config::Config;
use crate::panes::{Split, Way};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    NewTab,
    /// Opens the shell at this place in the list.
    OpenProfile(usize),
    PickProfile,
    DuplicateTab,
    ReopenClosed,
    NewWindow,
    NewAdminWindow,
    ClosePane,
    CloseTab,
    CloseOtherTabs,
    NextTab,
    PreviousTab,
    GoToTab(usize),
    LastTab,
    MoveTabLeft,
    MoveTabRight,
    RenameTab,
    ColorTab,
    SplitPane(Split),
    SplitAuto,
    FocusPane(Way),
    ResizePane(Way),
    SwapPane,
    ZoomPane,
    Broadcast,
    Copy,
    Paste,
    SelectAll,
    Find,
    ScrollLines(i32),
    ScrollPage(i32),
    ScrollTop,
    ScrollBottom,
    ClearBuffer,
    SaveOutput,
    RestartShell,
    BiggerText,
    SmallerText,
    ResetText,
    ToggleScenery,
    MoreScenery,
    LessScenery,
    Launcher,
    Dashboard,
    Settings,
    SettingsFile,
    Fullscreen,
    FocusMode,
    AlwaysOnTop,
    NextScheme,
    ToggleMilo,
    PetMilo,
    Quit,
}

impl Action {
    /// Goes on for as long as you hold the key.
    pub fn repeats(self) -> bool {
        use Action::*;
        matches!(
            self,
            ScrollLines(_)
                | ScrollPage(_)
                | ResizePane(_)
                | FocusPane(_)
                | BiggerText
                | SmallerText
                | NextTab
                | PreviousTab
                | Paste
        )
    }
}

/// Action, name in the settings file, words in the launcher, default keys.
type Row = (Action, &'static str, &'static str, &'static [&'static str]);

#[rustfmt::skip]
pub const ACTIONS: &[Row] = &[
    (Action::NewTab, "new-tab", "New tab", &["ctrl+shift+t"]),
    (Action::PickProfile, "pick-shell", "New tab with another shell", &["ctrl+shift+space"]),
    (Action::SplitAuto, "split", "Split pane", &["alt+shift+d"]),
    (Action::SplitPane(Split::Right), "split-right", "Split pane to the right", &["alt+shift+plus", "alt+shift+equals"]),
    (Action::SplitPane(Split::Down), "split-down", "Split pane downwards", &["alt+shift+minus"]),
    (Action::ClosePane, "close-pane", "Close pane", &["ctrl+shift+w"]),
    (Action::Find, "find", "Find in the output", &["ctrl+shift+f"]),
    (Action::Launcher, "launcher", "Launcher", &["ctrl+shift+p"]),
    (Action::Settings, "settings", "Settings", &["ctrl+comma"]),
    (Action::Dashboard, "dashboard", "Dashboard", &["ctrl+shift+b"]),
    (Action::DuplicateTab, "duplicate-tab", "Duplicate tab", &["ctrl+shift+d"]),
    (Action::ReopenClosed, "reopen-tab", "Reopen the last closed tab", &["ctrl+shift+z"]),
    (Action::CloseTab, "close-tab", "Close tab", &[]),
    (Action::CloseOtherTabs, "close-other-tabs", "Close the other tabs", &[]),
    (Action::NextTab, "next-tab", "Next tab", &["ctrl+tab"]),
    (Action::PreviousTab, "previous-tab", "Previous tab", &["ctrl+shift+tab"]),
    (Action::LastTab, "last-tab", "Last tab", &["ctrl+alt+9"]),
    (Action::MoveTabLeft, "move-tab-left", "Move tab to the left", &[]),
    (Action::MoveTabRight, "move-tab-right", "Move tab to the right", &[]),
    (Action::RenameTab, "rename-tab", "Rename tab", &[]),
    (Action::ColorTab, "color-tab", "Change the tab's colour", &[]),
    (Action::FocusPane(Way::Left), "focus-left", "Go to the pane on the left", &["alt+left"]),
    (Action::FocusPane(Way::Right), "focus-right", "Go to the pane on the right", &["alt+right"]),
    (Action::FocusPane(Way::Up), "focus-up", "Go to the pane above", &["alt+up"]),
    (Action::FocusPane(Way::Down), "focus-down", "Go to the pane below", &["alt+down"]),
    (Action::ResizePane(Way::Left), "resize-left", "Move the pane's edge left", &["alt+shift+left"]),
    (Action::ResizePane(Way::Right), "resize-right", "Move the pane's edge right", &["alt+shift+right"]),
    (Action::ResizePane(Way::Up), "resize-up", "Move the pane's edge up", &["alt+shift+up"]),
    (Action::ResizePane(Way::Down), "resize-down", "Move the pane's edge down", &["alt+shift+down"]),
    (Action::SwapPane, "swap-pane", "Swap with the next pane", &[]),
    (Action::ZoomPane, "zoom-pane", "Show only this pane", &["alt+shift+z"]),
    (Action::Broadcast, "broadcast", "Type in all panes at once", &[]),
    (Action::Copy, "copy", "Copy", &["ctrl+shift+c", "ctrl+insert"]),
    (Action::Paste, "paste", "Paste", &["ctrl+v", "ctrl+shift+v", "shift+insert"]),
    (Action::SelectAll, "select-all", "Select all", &["ctrl+shift+a"]),
    (Action::ClearBuffer, "clear", "Clear the output", &["ctrl+shift+k"]),
    (Action::SaveOutput, "save-output", "Save the output as a text file", &[]),
    (Action::RestartShell, "restart-shell", "Restart the shell", &[]),
    (Action::ScrollLines(1), "scroll-up", "Scroll up", &["ctrl+shift+up"]),
    (Action::ScrollLines(-1), "scroll-down", "Scroll down", &["ctrl+shift+down"]),
    (Action::ScrollPage(1), "page-up", "Scroll up a page", &["ctrl+shift+pageup", "shift+pageup"]),
    (Action::ScrollPage(-1), "page-down", "Scroll down a page", &["ctrl+shift+pagedown", "shift+pagedown"]),
    (Action::ScrollTop, "scroll-top", "Scroll to the oldest output", &["ctrl+shift+home"]),
    (Action::ScrollBottom, "scroll-bottom", "Scroll to the newest output", &["ctrl+shift+end"]),
    (Action::BiggerText, "bigger-text", "Bigger text", &["ctrl+plus", "ctrl+equals"]),
    (Action::SmallerText, "smaller-text", "Smaller text", &["ctrl+minus"]),
    (Action::ResetText, "reset-text", "Normal text size", &["ctrl+0"]),
    (Action::ToggleScenery, "toggle-background", "Turn the background on or off", &["ctrl+shift+g"]),
    (Action::MoreScenery, "stronger-background", "Stronger background", &[]),
    (Action::LessScenery, "fainter-background", "Fainter background", &[]),
    (Action::NextScheme, "next-scheme", "Next colour scheme", &[]),
    (Action::Fullscreen, "fullscreen", "Full screen", &["f11", "alt+enter"]),
    (Action::FocusMode, "focus-mode", "Hide everything but the panes", &[]),
    (Action::AlwaysOnTop, "always-on-top", "Keep the window on top", &[]),
    (Action::ToggleMilo, "toggle-milo", "Hide or show Milo", &[]),
    (Action::PetMilo, "pet-milo", "Pet Milo", &[]),
    (Action::NewWindow, "new-window", "New window", &["ctrl+shift+n"]),
    (Action::NewAdminWindow, "new-admin-window", "New window as administrator", &[]),
    (Action::SettingsFile, "settings-file", "Open the settings file", &["ctrl+shift+comma"]),
    (Action::Quit, "quit", "Quit", &["alt+f4"]),
];

#[derive(Clone, PartialEq, Debug)]
pub struct Shortcut {
    mods: Modifiers,
    key: Key,
}

impl Shortcut {
    pub fn parse(text: &str) -> Option<Self> {
        let mut mods = Modifiers::NONE;
        let mut key = None;
        for part in text.split('+').map(str::trim) {
            match part.to_ascii_lowercase().as_str() {
                "ctrl" => mods.ctrl = true,
                "shift" => mods.shift = true,
                "alt" => mods.alt = true,
                name => key = Some(key_named(name)?),
            }
        }
        Some(Self { mods, key: key? })
    }

    /// `physical` is the key's place on the keyboard. With Shift held, the 1 key
    /// types "!" and only its place still says 1.
    fn matches(&self, key: Key, physical: Option<Key>, mods: Modifiers) -> bool {
        (self.mods.ctrl, self.mods.shift, self.mods.alt) == (mods.ctrl, mods.shift, mods.alt)
            && (self.key == key || Some(self.key) == physical)
    }

    /// As written on keys: "Ctrl+Shift+T".
    pub fn words(&self) -> String {
        let key = match self.key {
            Key::ArrowLeft => "Left",
            Key::ArrowRight => "Right",
            Key::ArrowUp => "Up",
            Key::ArrowDown => "Down",
            Key::Plus | Key::Equals => "Plus",
            key => key.name(),
        };
        let mods = [(self.mods.ctrl, "Ctrl+"), (self.mods.alt, "Alt+"), (self.mods.shift, "Shift+")];
        mods.iter().filter(|(held, _)| *held).map(|(_, name)| *name).chain([key]).collect()
    }
}

fn key_named(name: &str) -> Option<Key> {
    let simple = match name {
        "left" => Key::ArrowLeft,
        "right" => Key::ArrowRight,
        "up" => Key::ArrowUp,
        "down" => Key::ArrowDown,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        "esc" => Key::Escape,
        _ => return Key::ALL.iter().copied().find(|key| key.name().eq_ignore_ascii_case(name)),
    };
    Some(simple)
}

/// Which keys do what, with your own shortcuts taking the place of the defaults.
pub struct Keymap(Vec<(Shortcut, Action)>);

impl Keymap {
    pub fn new(config: &Config) -> Self {
        let mut map = Vec::new();
        let mut taken = Vec::new();
        for (keys, name) in &config.keys {
            let Some(shortcut) = Shortcut::parse(keys) else { continue };
            // An empty name only switches the default off.
            if let Some(action) = named(name) {
                map.push((shortcut.clone(), action));
            }
            taken.push(shortcut);
        }
        let mut add = |keys: &str, action| {
            if let Some(shortcut) = Shortcut::parse(keys).filter(|shortcut| !taken.contains(shortcut)) {
                map.push((shortcut, action));
            }
        };
        for (action, _, _, keys) in ACTIONS {
            keys.iter().for_each(|keys| add(keys, *action));
        }
        for n in 1..=9 {
            add(&format!("ctrl+shift+{n}"), Action::OpenProfile(n - 1));
            if n < 9 {
                add(&format!("ctrl+alt+{n}"), Action::GoToTab(n - 1));
            }
        }
        Self(map)
    }

    pub fn find(&self, key: Key, physical: Option<Key>, mods: Modifiers) -> Option<Action> {
        self.0.iter().find(|(shortcut, _)| shortcut.matches(key, physical, mods)).map(|(_, action)| *action)
    }

    /// The keys to show next to an action.
    pub fn words(&self, action: Action) -> String {
        self.0.iter().find(|(_, a)| *a == action).map_or_else(String::new, |(shortcut, _)| shortcut.words())
    }
}

fn named(name: &str) -> Option<Action> {
    ACTIONS.iter().find(|row| row.1 == name).map(|row| row.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CTRL_SHIFT: Modifiers = Modifiers { shift: true, ..Modifiers::CTRL };

    #[test]
    fn every_default_shortcut_is_valid_and_used_once() {
        let mut seen = Vec::new();
        for (_, name, _, keys) in ACTIONS {
            for keys in *keys {
                let shortcut = Shortcut::parse(keys).unwrap_or_else(|| panic!("{name}: {keys}"));
                assert!(!seen.contains(&shortcut), "{keys} is used twice");
                seen.push(shortcut);
            }
        }
    }

    #[test]
    fn keys_find_their_action() {
        let map = Keymap::new(&Config::default());
        assert_eq!(map.find(Key::T, Some(Key::T), CTRL_SHIFT), Some(Action::NewTab));
        // Shift+1 types an exclamation mark.
        assert_eq!(map.find(Key::Exclamationmark, Some(Key::Num1), CTRL_SHIFT), Some(Action::OpenProfile(0)));
        assert_eq!(map.find(Key::C, Some(Key::C), Modifiers::CTRL), None);
        assert_eq!(map.words(Action::Settings), "Ctrl+Comma");
    }

    #[test]
    fn your_keys_win() {
        let mut config = Config::default();
        config.keys.insert("ctrl+shift+t".into(), "find".into());
        config.keys.insert("f11".into(), String::new());
        let map = Keymap::new(&config);
        assert_eq!(map.find(Key::T, None, CTRL_SHIFT), Some(Action::Find));
        assert_eq!(map.find(Key::F11, None, Modifiers::NONE), None);
    }
}
