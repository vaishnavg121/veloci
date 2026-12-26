//! What a new tab starts with: the name, drawn with ordinary characters, and a
//! word of welcome below it.
//!
//! The app puts the finished lines into an environment variable, and the shell
//! prints them before its first prompt. From then on they are text like any
//! other: they scroll away, can be selected, and `clear` removes them. Only for
//! looks, `view.rs` draws the welcome in the font of the interface.

use eframe::egui::Color32;
use sysinfo::System;

use crate::platform;
use crate::profiles::{Kind, Profile};
use crate::theme::Theme;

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
/// Keeps the lines apart in the variable. It isn't part of the letters.
pub const BETWEEN: char = '~';

/// Characters with their colours.
pub type Line = Vec<(char, Color32)>;

/// How many lines the name takes. The welcome comes two below it.
pub const TALL: usize = NAME.len();
pub const WELCOME: usize = TALL + 1;

/// The lines for a shell in a pane this many columns wide. A narrow one gets
/// nothing.
pub fn lines(profile: &Profile, theme: &Theme, columns: usize, your_name: &str) -> Vec<Line> {
    if columns < WIDE + 2 {
        return Vec::new();
    }
    let ink = |c| if matches!(c, '◢' | '█' | '◤') { theme.accent } else { theme.text };
    let mut lines: Vec<Line> = NAME.iter().map(|line| line.chars().map(|c| (c, ink(c))).collect()).collect();

    let name = Some(your_name.trim().to_owned()).filter(|name| !name.is_empty()).or_else(platform::your_name);
    let now = platform::now();
    let place = match &profile.kind {
        Kind::Wsl(_) => "Windows".to_owned(),
        _ => System::long_os_version().unwrap_or_else(|_| std::env::consts::OS.to_owned()),
    };
    lines.push(Vec::new());
    for (words, color) in
        [(welcome(now.hour, name), theme.text), (format!("{} on {place}, {}", profile.name, now.date), theme.muted)]
    {
        let clean = words.chars().filter(|c| !c.is_control() && *c != BETWEEN);
        lines.push(clean.take(columns - 1).map(|c| (c, color)).collect());
    }
    lines
}

fn welcome(hour: u32, name: Option<String>) -> String {
    let (words, end) = match hour {
        0..5 => ("Still up", '?'),
        5..12 => ("Good morning", '.'),
        12..17 => ("Good afternoon", '.'),
        17..22 => ("Good evening", '.'),
        _ => ("Working late", '?'),
    };
    name.map_or_else(|| format!("{words}{end}"), |name| format!("{words}, {name}{end}"))
}

/// A line with its colours as escape sequences, for the shell to print. Text and
/// quiet text get the scheme's own colours (39 and 90), so that they stay
/// readable when you change the scheme.
pub fn printed(line: &Line, theme: &Theme) -> String {
    let mut text = String::new();
    let mut last = None;
    for (c, color) in line {
        if *c != ' ' && last != Some(color) {
            text += &match color {
                color if *color == theme.text => "\x1b[39m".to_owned(),
                color if *color == theme.muted => "\x1b[90m".to_owned(),
                color => format!("\x1b[38;2;{};{};{}m", color.r(), color.g(), color.b()),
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
            let lines = lines(&profile, &theme, columns, "Vaishnav");
            assert!(lines.iter().all(|line| line.len() < columns), "{columns}");
            assert_eq!(lines.is_empty(), columns < 44);
        }
        let wide = lines(&profile, &theme, 120, "Vaishnav");
        assert!(plain(&wide[WELCOME]).contains("Vaishnav") && plain(&wide[WELCOME + 1]).starts_with("bash on "));
    }

    #[test]
    fn nothing_in_the_letters_upsets_a_shell() {
        // Command Prompt swaps in %these% and !these!, and ~ is ours.
        assert!(NAME.iter().all(|line| line.chars().count() <= WIDE && !line.contains(['%', '!', '"', '\'', BETWEEN])));
    }

    #[test]
    fn the_welcome_goes_by_the_hour() {
        assert_eq!(welcome(2, Some("Vaishnav".into())), "Still up, Vaishnav?");
        assert_eq!(welcome(9, None), "Good morning.");
    }

    #[test]
    fn colours_come_before_their_letters() {
        let red = Color32::from_rgb(250, 1, 2);
        let theme = Theme::named("Milo");
        let line = vec![(' ', red), ('a', red), ('b', red), ('c', theme.text)];
        assert_eq!(printed(&line, &theme), " \x1b[38;2;250;1;2mab\x1b[39mc\x1b[0m");
    }
}
