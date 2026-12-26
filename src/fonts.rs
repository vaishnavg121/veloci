//! Fonts. Those of the interface and two for the terminal are part of the app.
//! Others come from Windows.

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{FontData, FontDefinitions, FontFamily};

use crate::config::{FONT, PIXEL_FONT};

/// Fonts to offer for the terminal, and the files they may be in.
const KNOWN: &[(&str, &[&str])] = &[
    ("Cascadia Mono", &["CascadiaMono.ttf"]),
    ("Cascadia Code", &["CascadiaCode.ttf"]),
    ("Consolas", &["consola.ttf"]),
    ("JetBrains Mono NF", &["JetBrainsMonoNerdFont-Regular.ttf"]),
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
    [FONT]
        .into_iter()
        .chain(KNOWN.iter().map(|(name, _)| *name).filter(|name| file(name).is_some()))
        .chain([PIXEL_FONT])
        .collect()
}

pub fn load(terminal: &str) -> FontDefinitions {
    let mut fonts = FontDefinitions::empty();
    let mut add = |name: &str, data: FontData| {
        fonts.font_data.insert(name.into(), Arc::new(data));
    };
    for (name, bytes) in [
        ("rubik", include_bytes!("../assets/Rubik-Regular.ttf").as_slice()),
        ("rubik medium", include_bytes!("../assets/Rubik-Medium.ttf")),
        ("icons", include_bytes!("../assets/Icons.ttf")),
        ("jetbrains", include_bytes!("../assets/JetBrainsMono-Regular.ttf")),
        ("departure", include_bytes!("../assets/DepartureMono.ttf")),
    ] {
        add(name, FontData::from_static(bytes));
    }
    let chosen = file(terminal).and_then(|path| std::fs::read(path).ok());
    let own = match chosen {
        Some(bytes) => {
            add("terminal", FontData::from_owned(bytes));
            "terminal"
        }
        None if terminal == PIXEL_FONT => "departure",
        None => "jetbrains",
    };
    // Fills in signs that the others don't have.
    let extra = ["Cascadia Mono", "Consolas"].iter().find_map(|name| std::fs::read(file(name)?).ok());
    let more = extra.is_some();
    if let Some(bytes) = extra {
        add("extra", FontData::from_owned(bytes));
    }

    let mut family = |family: FontFamily, first: &str| {
        let mut list = vec![first.to_owned(), "jetbrains".to_owned()];
        list.extend(more.then(|| "extra".to_owned()));
        list.dedup();
        fonts.families.insert(family, list);
    };
    family(FontFamily::Monospace, own);
    family(FontFamily::Proportional, "rubik");
    family(FontFamily::Name("heading".into()), "rubik medium");
    family(FontFamily::Name("icons".into()), "icons");
    family(FontFamily::Name("signs".into()), "jetbrains");
    fonts
}
