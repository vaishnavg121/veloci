//! What a new tab starts with: the name, drawn with ordinary characters, and a
//! few facts next to it.
//!
//! The app puts the finished lines into an environment variable, and the shell
//! prints them before its first prompt. From then on they are text like any
//! other: they scroll away, can be selected, and `clear` removes them.

use eframe::egui::Color32;
use sysinfo::System;

use crate::platform;
use crate::profiles::{Kind, Profile};
use crate::theme::{Theme, mix};

/// "Veloci" in slanted letters, after the "slant" lettering of figlet that
/// Caelestia greets with. These strokes run from edge to edge of their cell, and
/// `boxdraw.rs` draws them, so that they join up whatever the line spacing is.
#[rustfmt::skip]
const NAME: [&str; 6] = [
    "⎽⎽     ⎽⎽          ⎽⎽                  ◢█◤",
    "⎸ ⎸   ╱ ╱ ⎽⎽⎽⎽    ╱ ╱ ⎽⎽⎽⎽    ⎽⎽⎽⎽⎽   ⎽⎽",
    "⎸ ⎸  ╱ ╱ ╱ ⎽⎽ ╲  ╱ ╱ ╱ ⎽⎽ ╲  ╱ ⎽⎽⎽╱  ╱ ╱",
    "⎸ ⎸ ╱ ╱ ╱ ⦟⎽⦟⎽╱ ╱ ╱ ╱ ╱ ╱ ╱ ╱ ╱     ╱ ╱",
    "⎸ ⦜╱ ╱ ╱ ⦟⎽⎽⎽  ╱ ╱ ╱ ⦟⎽╱ ╱ ╱ ⦟⎽⎽⎽  ╱ ╱",
    "⦜⎽⎽⎽╱  ╲⎽⎽⎽⎽╱ ⦟⎽╱  ╲⎽⎽⎽⎽╱  ╲⎽⎽⎽⎽╱ ⦟⎽╱",
];
pub const WIDE: usize = 42;
/// Where the facts start.
const FACTS: usize = WIDE + 5;
/// Keeps the lines apart in the variable. It isn't part of the letters.
pub const BETWEEN: char = '~';

/// Characters with their colours.
pub type Line = Vec<(char, Color32)>;

/// The lines for a shell in a pane this many columns wide. A narrow one gets
/// the name alone, and a very narrow one nothing.
pub fn lines(profile: &Profile, theme: &Theme, columns: usize) -> Vec<Line> {
    if columns < WIDE + 2 {
        return Vec::new();
    }
    let color = |column: usize| mix(theme.accent, theme.text, column as f32 / WIDE as f32 * 0.65);
    let mut lines: Vec<Line> =
        NAME.iter().map(|line| line.chars().enumerate().map(|(column, c)| (c, color(column))).collect()).collect();
    if columns < FACTS + 36 {
        return lines;
    }
    let env = |names: [&str; 2]| names.iter().find_map(|name| std::env::var(name).ok());
    let user = env(["USERNAME", "USER"]).unwrap_or_default();
    let computer = System::host_name().map_or_else(|_| String::new(), |name| format!("@{name}"));
    let system = match &profile.kind {
        Kind::Wsl(name) => format!("{name} on Windows"),
        _ => System::long_os_version().unwrap_or_else(|_| std::env::consts::OS.to_owned()),
    };
    let facts = [
        ("shell", profile.name.clone()),
        ("system", system),
        ("user", format!("{user}{computer}").trim_start_matches('@').to_owned()),
        ("today", platform::now().date),
    ];
    for (line, (name, value)) in lines[1..].iter_mut().zip(facts) {
        line.resize(FACTS, (' ', theme.text));
        line.extend(format!("{name:<9}").chars().map(|c| (c, theme.muted)));
        let room = columns - FACTS - 10;
        let clean = value.chars().filter(|c| !c.is_control() && *c != BETWEEN);
        line.extend(clean.take(room).map(|c| (c, theme.text)));
    }
    lines
}

/// A line with its colours as escape sequences, for the shell to print. The
/// facts get the scheme's own colours (39 is the text, 90 is grey), so that they
/// stay readable when you change the scheme.
pub fn printed(line: &Line) -> String {
    let mut text = String::new();
    let mut last = None;
    for (column, (c, color)) in line.iter().enumerate() {
        if *c != ' ' && last != Some(color) {
            text += &match column {
                0..WIDE => format!("\x1b[38;2;{};{};{}m", color.r(), color.g(), color.b()),
                _ if column < FACTS + 9 => "\x1b[90m".to_owned(),
                _ => "\x1b[39m".to_owned(),
            };
            last = Some(color);
        }
        text.push(*c);
    }
    text + "\x1b[0m"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(line: &Line) -> String {
        line.iter().map(|(c, _)| c).collect()
    }

    #[test]
    fn the_name_fits_the_pane() {
        let profile = Profile::for_command(&["bash".to_owned()]).unwrap();
        let theme = Theme::named("Milo");
        for columns in [2, 43, 44, 60, 82, 83, 200] {
            let lines = lines(&profile, &theme, columns);
            assert!(lines.iter().all(|line| line.len() < columns), "{columns}");
            assert_eq!(lines.is_empty(), columns < 44);
        }
        let wide = lines(&profile, &theme, 120);
        assert!(plain(&wide[1]).contains("shell") && plain(&wide[4]).contains("today"));
    }

    #[test]
    fn nothing_in_the_letters_upsets_a_shell() {
        // Command Prompt swaps in %these% and !these!, and ~ is ours.
        assert!(NAME.iter().all(|line| line.chars().count() <= WIDE && !line.contains(['%', '!', '"', '\'', BETWEEN])));
    }

    #[test]
    fn colours_come_before_their_letters() {
        let red = Color32::from_rgb(250, 1, 2);
        assert_eq!(printed(&vec![(' ', red), ('a', red), ('b', red)]), " \x1b[38;2;250;1;2mab\x1b[0m");
    }
}
