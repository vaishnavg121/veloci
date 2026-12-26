//! Fonts. The two pixel fonts are part of the app; others come from Windows.

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{FontData, FontDefinitions, FontFamily};

use crate::config::PIXEL_FONT;

/// Fonts to offer for the terminal, and the files they may be in.
const KNOWN: &[(&str, &[&str])] = &[
    ("Cascadia Mono", &["CascadiaMono.ttf"]),
    ("Cascadia Code", &["CascadiaCode.ttf"]),
    ("Consolas", &["consola.ttf"]),
    ("JetBrains Mono", &["JetBrainsMono-Regular.ttf", "JetBrainsMonoNerdFont-Regular.ttf"]),
    ("Fira Code", &["FiraCode-Regular.ttf", "FiraCodeNerdFont-Regular.ttf"]),
    ("Caskaydia Cove NF", &["CaskaydiaCoveNerdFont-Regular.ttf", "CaskaydiaCoveNerdFontMono-Regular.ttf"]),
    ("Lucida Console", &["lucon.ttf"]),
];

/// Where Windows keeps fonts: for everyone, and for you alone.
fn folders() -> Vec<PathBuf> {
    let everyone = std::env::var_os("WINDIR").map(|folder| PathBuf::from(folder).join("Fonts"));
    let yours = std::env::var_os("LOCALAPPDATA").map(|folder| PathBuf::from(folder).join(r"Microsoft\Windows\Fonts"));
    [everyone, yours].into_iter().flatten().collect()
}

fn file(font: &str) -> Option<PathBuf> {
    // The setting may also be the path of a font file.
    let path = PathBuf::from(font);
    if path.is_absolute() && path.is_file() {
        return Some(path);
    }
    let (_, files) = KNOWN.iter().find(|(name, _)| *name == font)?;
    folders().iter().flat_map(|folder| files.iter().map(move |file| folder.join(file))).find(|path| path.is_file())
}

/// The terminal fonts that this computer has.
pub fn available() -> Vec<&'static str> {
    [PIXEL_FONT].into_iter().chain(KNOWN.iter().map(|(name, _)| *name).filter(|name| file(name).is_some())).collect()
}

pub fn load(terminal: &str) -> FontDefinitions {
    let mut fonts = FontDefinitions::empty();
    let mut add = |name: &str, data: FontData| {
        fonts.font_data.insert(name.into(), Arc::new(data));
    };
    add("departure", FontData::from_static(include_bytes!("../assets/DepartureMono.ttf")));
    add("pixelify", FontData::from_static(include_bytes!("../assets/PixelifySans.ttf")));
    let chosen = file(terminal).and_then(|path| std::fs::read(path).ok());
    if let Some(bytes) = chosen.clone() {
        add("terminal", FontData::from_owned(bytes));
    }
    // Fills in signs that the pixel fonts don't have.
    let extra = ["Cascadia Mono", "Consolas"].iter().find_map(|name| std::fs::read(file(name)?).ok());
    if let Some(bytes) = extra.clone() {
        add("extra", FontData::from_owned(bytes));
    }

    let list = |first: &[&str]| -> Vec<String> {
        let mut list: Vec<String> = first.iter().map(|name| (*name).to_owned()).collect();
        list.extend(["departure".to_owned()]);
        list.extend(extra.is_some().then(|| "extra".to_owned()));
        list
    };
    let terminal: &[&str] = if chosen.is_some() { &["terminal"] } else { &[] };
    fonts.families.insert(FontFamily::Monospace, list(terminal));
    fonts.families.insert(FontFamily::Proportional, list(&[]));
    fonts.families.insert(FontFamily::Name("pixel".into()), list(&[]));
    fonts.families.insert(FontFamily::Name("heading".into()), list(&["pixelify"]));
    fonts
}
