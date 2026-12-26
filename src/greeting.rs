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

/// "Veloci" in symbols, made by `assets/tools/name.py`.
#[rustfmt::skip]
const NAME: [&str; 7] = [
    ":*.   :*.            #+                      +@.",
    ".@*   ##      .      @*      .         .      .",
    " *@  :@:    *#*@*    @*   .#@#@*    :####:   +@.",
    " .@+ ##    +@. .@:   @*   *@. :@+   @*  +*   +@.",
    "  ##:@+    *@####+   @*   ##  .@*  .@+       +@.",
    "  :@@@     +@. .+.   @*   *@. :@:   @#  *#   +@.",
    "   ##+      +###+    #*    *@@#+    .*@@#.   +#",
];
pub const WIDE: usize = 48;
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
    let color = |column: usize| mix(theme.accent, theme.text, column as f32 / WIDE as f32 * 0.8);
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
        ("user", format!("{user}{computer}")),
        ("today", platform::now().date),
    ];
    for (line, (name, value)) in lines[2..].iter_mut().zip(facts) {
        line.resize(FACTS, (' ', theme.text));
        line.extend(format!("{name:<9}").chars().map(|c| (c, theme.muted)));
        let room = columns - FACTS - 10;
        let clean = value.chars().filter(|c| !c.is_control() && *c != BETWEEN);
        line.extend(clean.take(room).map(|c| (c, theme.text)));
    }
    lines
}

/// A line with its colours as escape sequences, for the shell to print.
pub fn printed(line: &Line) -> String {
    let mut text = String::new();
    let mut last = None;
    for (c, color) in line {
        if *c != ' ' && last != Some(color) {
            text += &format!("\x1b[38;2;{};{};{}m", color.r(), color.g(), color.b());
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
        for columns in [2, 49, 50, 60, 88, 89, 200] {
            let lines = lines(&profile, &theme, columns);
            assert!(lines.iter().all(|line| line.len() < columns), "{columns}");
            assert_eq!(lines.is_empty(), columns < 50);
        }
        let wide = lines(&profile, &theme, 120);
        assert!(plain(&wide[2]).contains("shell") && plain(&wide[5]).contains("today"));
    }

    #[test]
    fn nothing_in_the_letters_upsets_a_shell() {
        // Command Prompt swaps in %these% and !these!, and ~ is ours.
        assert!(NAME.iter().all(|line| line.len() <= WIDE && !line.contains(['%', '!', '"', '\'', BETWEEN])));
    }

    #[test]
    fn colours_come_before_their_letters() {
        let red = Color32::from_rgb(250, 1, 2);
        assert_eq!(printed(&vec![(' ', red), ('a', red), ('b', red)]), " \x1b[38;2;250;1;2mab\x1b[0m");
    }
}
