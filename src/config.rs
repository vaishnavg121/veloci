//! Your settings, kept in a text file that you can also edit by hand:
//! `%APPDATA%\Veloci\settings.toml`. The app notices when the file changes.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize, de::DeserializeOwned};

/// Declares a setting that is one of a few choices, with the words shown for each.
/// The first choice is the default.
macro_rules! choices {
    ($(#[$meta:meta])* $name:ident { $(#[$first_note:meta])* $first:ident = $first_words:literal $(, $(#[$note:meta])* $choice:ident = $words:literal)* $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $name { $(#[$first_note])* #[default] $first $(, $(#[$note])* $choice)* }

        impl $name {
            pub const ALL: &'static [(Self, &'static str)] = &[(Self::$first, $first_words) $(, (Self::$choice, $words))*];
        }
    };
}

choices! {
    /// What is behind the text.
    Backdrop { #[serde(alias = "landscape")] Sky = "Night sky", Picture = "A picture", #[serde(alias = "desktop")] Plain = "Nothing" }
}
choices! { Cursor { Block = "Block", Bar = "Bar", Underline = "Underline" } }
choices! { Bell { Flash = "Flash", Taskbar = "Taskbar", Off = "Off" } }
choices! { Motion { Full = "Full", Calm = "Calm", Off = "Off" } }
choices! { MiloSize { Big = "Big", Small = "Small", Off = "Hidden" } }

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Counts redesigns, so that old settings files can be brought up to date.
    /// Files from before there was a count start at 0.
    #[serde(default)]
    pub design: u32,
    /// Name of the shell that a new tab opens. Empty means the first one found.
    pub default_profile: String,
    /// Shells that you don't want in the list.
    pub hidden_profiles: Vec<String>,

    pub scheme: String,
    /// The button in the bar turns this on and off.
    pub background: bool,
    pub backdrop: Backdrop,
    pub picture: String,
    pub pixelate_picture: bool,
    pub colors_from_picture: bool,
    /// How much of your desktop shows through the window, from 0 to 100.
    pub glass: f32,
    /// How much of the background shows behind the text, from 0 to 100.
    pub scenery: f32,
    pub motion: Motion,
    pub milo: MiloSize,

    pub font: String,
    pub font_size: f32,
    pub line_height: f32,
    pub padding: f32,
    pub cursor: Cursor,
    pub cursor_blink: bool,

    pub scrollback: usize,
    pub copy_on_select: bool,
    pub right_click_paste: bool,
    pub warn_multiline_paste: bool,
    pub confirm_close: bool,
    pub shell_integration: bool,
    /// Veloci's name and a few words at the top of a new tab.
    pub greeting: bool,
    /// What it calls you there. Empty means the name that Windows knows.
    pub your_name: String,
    /// Just a sign instead of the standard prompt. The window shows the folder.
    pub short_prompt: bool,
    /// A card around commands that take long or fail.
    pub cards: bool,
    pub restore_tabs: bool,
    pub bell: Bell,
    pub always_on_top: bool,
    pub start_maximized: bool,
    /// Windows key + ` shows or hides the window, wherever you are.
    pub summon_key: bool,

    /// Your own shortcuts, such as `"ctrl+shift+t" = "new-tab"`.
    pub keys: BTreeMap<String, String>,
    /// Your own shells.
    pub profiles: Vec<CustomProfile>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomProfile {
    pub name: String,
    /// The command line, such as `python -i` or `"C:\Program Files\nu\bin\nu.exe"`.
    pub command: String,
    pub folder: String,
}

pub const FONT: &str = "Geist Mono";
pub const SECOND_FONT: &str = "JetBrains Mono";
pub const PIXEL_FONT: &str = "Departure Mono";

const DESIGN: u32 = 2;

impl Default for Config {
    fn default() -> Self {
        Self {
            design: DESIGN,
            default_profile: String::new(),
            hidden_profiles: Vec::new(),
            scheme: "Milo".into(),
            background: true,
            backdrop: Backdrop::Sky,
            picture: String::new(),
            pixelate_picture: true,
            colors_from_picture: true,
            glass: 50.0,
            scenery: 30.0,
            motion: Motion::Full,
            milo: MiloSize::Big,
            font: FONT.into(),
            font_size: 14.5,
            line_height: 1.3,
            padding: 40.0,
            cursor: Cursor::Block,
            cursor_blink: false,
            scrollback: 20_000,
            copy_on_select: false,
            right_click_paste: true,
            warn_multiline_paste: true,
            confirm_close: true,
            shell_integration: true,
            greeting: true,
            your_name: String::new(),
            short_prompt: true,
            cards: true,
            restore_tabs: true,
            bell: Bell::Flash,
            always_on_top: false,
            start_maximized: false,
            summon_key: true,
            keys: BTreeMap::new(),
            profiles: Vec::new(),
        }
    }
}

impl Config {
    /// Puts numbers from a hand-edited file back into a range that works.
    fn tidy(mut self) -> Self {
        // What used to be standard was saved as if you had chosen it.
        let new = Self::default();
        if self.design < 1 && self.font == PIXEL_FONT || self.design < 2 && self.font == SECOND_FONT {
            self.font = new.font;
        }
        if self.design < 2 {
            for (value, old, new) in [
                (&mut self.font_size, 14.0, new.font_size),
                (&mut self.line_height, 1.2, new.line_height),
                (&mut self.padding, 12.0, new.padding),
            ] {
                if *value == old {
                    *value = new;
                }
            }
        }
        self.design = DESIGN;
        // "Nothing" used to be a choice of its own.
        if self.backdrop == Backdrop::Plain {
            (self.background, self.backdrop) = (false, Backdrop::Sky);
        }
        self.glass = self.glass.clamp(0.0, 100.0);
        self.scenery = self.scenery.clamp(0.0, 100.0);
        self.font_size = self.font_size.clamp(8.0, 40.0);
        self.line_height = self.line_height.clamp(0.9, 2.0);
        self.padding = self.padding.clamp(0.0, 160.0);
        self.scrollback = self.scrollback.clamp(100, 200_000);
        self
    }
}

/// The folder for Veloci's files.
fn folder() -> PathBuf {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| Some(std::env::home_dir()?.join(".config")))
    };
    base.unwrap_or_default().join(crate::APP_NAME)
}

fn modified(path: &Path) -> Option<SystemTime> {
    path.metadata().ok()?.modified().ok()
}

/// A settings file and what was last read from it.
pub struct Store {
    pub path: PathBuf,
    seen: Option<SystemTime>,
    /// Why the file couldn't be read. It is never overwritten in that case, so
    /// that a typing mistake doesn't cost you your settings.
    pub problem: Option<String>,
}

/// The app was called Nila at first. Brings the settings and tabs along.
fn move_in(new: &Path) {
    let old = new.with_file_name("Nila");
    if new.exists() || !old.is_dir() {
        return;
    }
    let _ = std::fs::create_dir_all(new);
    for name in ["settings.toml", "tabs.toml"] {
        let _ = std::fs::copy(old.join(name), new.join(name));
    }
}

impl Store {
    pub fn open() -> (Self, Config) {
        move_in(&folder());
        let mut store = Self { path: folder().join("settings.toml"), seen: None, problem: None };
        let config = store.read().unwrap_or_default();
        (store, config)
    }

    fn read(&mut self) -> Option<Config> {
        self.seen = modified(&self.path);
        match std::fs::read_to_string(&self.path) {
            Ok(text) => match toml::from_str::<Config>(&text) {
                Ok(config) => {
                    self.problem = None;
                    Some(config.tidy())
                }
                Err(error) => {
                    let line = error.span().map_or(1, |span| text[..span.start].lines().count().max(1));
                    self.problem = Some(format!("Line {line} of settings.toml: {}", error.message()));
                    None
                }
            },
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => {
                self.problem = Some(format!("settings.toml can't be read: {error}"));
                None
            }
        }
    }

    /// The settings again, if someone else has changed the file.
    pub fn changed(&mut self) -> Option<Config> {
        if modified(&self.path) == self.seen { None } else { self.read() }
    }

    pub fn save(&mut self, config: &Config) {
        if self.problem.is_some() {
            return;
        }
        let saved = toml::to_string_pretty(config).map_err(io::Error::other).and_then(|text| write(&self.path, &text));
        if let Err(error) = saved {
            eprintln!("Settings weren't saved: {error}");
        }
        self.seen = modified(&self.path);
    }
}

/// Writes a new file next to the old one and then swaps them, so that a crash
/// halfway can't leave half a file.
fn write(path: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let new = path.with_extension("new");
    std::fs::write(&new, text)?;
    std::fs::rename(new, path)
}

/// Remembers something between runs, apart from the settings.
pub fn remember(name: &str, value: &impl Serialize) {
    if let Ok(text) = toml::to_string(value) {
        let _ = write(&folder().join(name), &text);
    }
}

pub fn recall<T: DeserializeOwned>(name: &str) -> Option<T> {
    toml::from_str(&std::fs::read_to_string(folder().join(name)).ok()?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_a_round_trip() {
        let mut config = Config { backdrop: Backdrop::Picture, bell: Bell::Taskbar, ..Config::default() };
        config.keys.insert("ctrl+shift+t".into(), "new-tab".into());
        config.profiles.push(CustomProfile { name: "Python".into(), command: "python -i".into(), folder: String::new() });
        let text = toml::to_string_pretty(&config).unwrap();
        assert_eq!(toml::from_str::<Config>(&text).unwrap(), config);
    }

    #[test]
    fn settings_from_older_versions_still_open() {
        let config: Config = toml::from_str("backdrop = \"desktop\"\nbar = \"icons\"\nglass = 55.0").unwrap();
        assert_eq!((config.backdrop, config.glass), (Backdrop::Plain, 55.0));
    }

    #[test]
    fn settings_move_in_from_the_old_name() {
        let base = std::env::temp_dir().join(format!("veloci-test-{}", std::process::id()));
        let (old, new) = (base.join("Nila"), base.join("Veloci"));
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("settings.toml"), "scenery = 12.0").unwrap();
        move_in(&new);
        assert_eq!(std::fs::read_to_string(new.join("settings.toml")).unwrap(), "scenery = 12.0");
        // The second time, what is there stays.
        std::fs::write(new.join("settings.toml"), "scenery = 20.0").unwrap();
        move_in(&new);
        assert_eq!(std::fs::read_to_string(new.join("settings.toml")).unwrap(), "scenery = 20.0");
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn a_partial_file_keeps_the_other_defaults() {
        let config: Config = toml::from_str("scenery = 900\nmilo = \"small\"").unwrap();
        let config = config.tidy();
        assert_eq!((config.scenery, config.milo), (100.0, MiloSize::Small));
        assert_eq!(config.font_size, Config::default().font_size);
    }
}
