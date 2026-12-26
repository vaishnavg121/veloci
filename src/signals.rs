//! Lets Veloci know what the shell is doing.
//!
//! A terminal only sees text, so it can't tell a prompt from a program's
//! output. "Shell integration" fixes that: the shell's prompt also prints
//! invisible marks. They are escape sequences that begin with ESC ] and that
//! other terminals, such as Windows Terminal and VS Code, understand as well:
//!
//! - `133;A` a prompt starts, `133;C` a command starts running
//! - `133;D;0` it has ended, with its exit code
//! - `633;E;...` what the command was
//! - `9;9;...` and `7;...` the current folder
//! - `9;4;...` a progress bar
//!
//! Milo's reactions come from these marks.

use std::collections::HashMap;
use std::io::{self, Read};
use std::sync::Arc;
use std::sync::mpsc::Sender;

use alacritty_terminal::event::{OnResize, WindowSize};
use alacritty_terminal::tty::{ChildEvent, EventedPty, EventedReadWrite};
use polling::{Event, PollMode, Poller};

use crate::profiles::{Kind, Profile};

#[derive(Clone, PartialEq, Debug)]
pub enum Signal {
    Prompt,
    Command(String),
    Running,
    /// Ended, with an exit code if the shell told us.
    Done(Option<i32>),
    Folder(String),
    /// How far along a program is, from 0 to 100, or `None` when it's over.
    Progress(Option<u8>),
}

/// Longer sequences than this aren't ours.
const LONGEST: usize = 8192;

#[derive(Default)]
enum State {
    #[default]
    Text,
    Escape,
    Inside,
    /// An ESC inside a sequence, which may be the start of its end.
    Ending,
}

/// Watches the shell's output go by and picks out the marks.
#[derive(Default)]
pub struct Scanner {
    state: State,
    held: Vec<u8>,
}

impl Scanner {
    pub fn feed(&mut self, bytes: &[u8], mut found: impl FnMut(Signal)) {
        for &byte in bytes {
            match (&self.state, byte) {
                (State::Text, 0x1b) => self.state = State::Escape,
                (State::Text, _) => {}
                (State::Escape, b']') => {
                    self.held.clear();
                    self.state = State::Inside;
                }
                (State::Escape, 0x1b) => {}
                (State::Escape, _) => self.state = State::Text,
                (State::Inside, 0x1b) => self.state = State::Ending,
                (State::Inside, 0x07) | (State::Ending, b'\\') => {
                    if let Some(signal) = parse(&String::from_utf8_lossy(&self.held)) {
                        found(signal);
                    }
                    self.state = State::Text;
                }
                (State::Ending, b']') => {
                    self.held.clear();
                    self.state = State::Inside;
                }
                (State::Ending, _) => self.state = State::Text,
                (State::Inside, _) if self.held.len() < LONGEST => self.held.push(byte),
                (State::Inside, _) => self.state = State::Text,
            }
        }
    }
}

fn parse(text: &str) -> Option<Signal> {
    let (code, rest) = text.split_once(';')?;
    match code {
        "133" => match rest.split(';').next()? {
            "A" => Some(Signal::Prompt),
            "C" => Some(Signal::Running),
            "D" => Some(Signal::Done(rest.split(';').nth(1).and_then(|code| code.parse().ok()))),
            _ => None,
        },
        "633" => Some(Signal::Command(clean_command(rest.strip_prefix("E;")?))),
        "9" => match rest.split_once(';')? {
            ("9", folder) => Some(Signal::Folder(folder.trim_matches('"').to_owned())),
            ("4", progress) => {
                let mut parts = progress.split(';');
                let state = parts.next()?;
                let value = parts.next().and_then(|v| v.parse::<u8>().ok()).unwrap_or(0).min(100);
                Some(Signal::Progress((state != "0").then_some(value)))
            }
            _ => None,
        },
        "7" => {
            // file://computer/path, with odd characters written as %20.
            let path = rest.strip_prefix("file://")?;
            Some(Signal::Folder(percent_decoded(&path[path.find('/')?..])))
        }
        _ => None,
    }
}

/// Undoes the escaping, and drops the number that bash's history puts in front.
fn clean_command(text: &str) -> String {
    let text = text.replace(r"\x3b", ";").replace(r"\x0a", "\n").replace(r"\\", r"\");
    let trimmed = text.trim();
    let rest = trimmed.trim_start_matches(|c: char| c.is_ascii_digit());
    let command =
        if rest.len() < trimmed.len() && rest.starts_with([' ', '*']) { rest.trim_start_matches(['*', ' ']) } else { trimmed };
    command.lines().next().unwrap_or("").chars().filter(|c| !c.is_control()).take(400).collect()
}

fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let code = (bytes[i] == b'%').then(|| text.get(i + 1..i + 3)).flatten().and_then(|hex| u8::from_str_radix(hex, 16).ok());
        out.push(code.unwrap_or(bytes[i]));
        i += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Sits between the shell and the terminal core. Everything passes through
/// unchanged, and the scanner reads along.
pub struct Tap<T> {
    pub inner: T,
    pub scanner: Scanner,
    pub found: Sender<Signal>,
}

impl<T: EventedReadWrite> Read for Tap<T> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = self.inner.reader().read(buffer)?;
        let found = &self.found;
        self.scanner.feed(&buffer[..count], |signal| {
            let _ = found.send(signal);
        });
        Ok(count)
    }
}

impl<T: EventedReadWrite> EventedReadWrite for Tap<T> {
    type Reader = Self;
    type Writer = T::Writer;

    unsafe fn register(&mut self, poll: &Arc<Poller>, event: Event, mode: PollMode) -> io::Result<()> {
        // Safety: passes on the caller's promise unchanged.
        unsafe { self.inner.register(poll, event, mode) }
    }
    fn reregister(&mut self, poll: &Arc<Poller>, event: Event, mode: PollMode) -> io::Result<()> {
        self.inner.reregister(poll, event, mode)
    }
    fn deregister(&mut self, poll: &Arc<Poller>) -> io::Result<()> {
        self.inner.deregister(poll)
    }
    fn reader(&mut self) -> &mut Self {
        self
    }
    fn writer(&mut self) -> &mut T::Writer {
        self.inner.writer()
    }
}

impl<T: EventedPty> EventedPty for Tap<T> {
    fn next_child_event(&mut self) -> Option<ChildEvent> {
        self.inner.next_child_event()
    }
}

impl<T: OnResize> OnResize for Tap<T> {
    fn on_resize(&mut self, size: WindowSize) {
        self.inner.on_resize(size);
    }
}

/// Wraps PowerShell's prompt, and the function that reads a line, so that they
/// also print the marks. Your own prompt still runs and looks the same.
///
/// It goes on the command line, not in a file, because Windows PowerShell
/// refuses script files until you allow them. No double quotes in here: they
/// would end the argument.
const POWERSHELL: &str = "\
$global:VelociState = @{ Prompt = $function:prompt; Read = $null; Ran = $false }; \
function global:prompt { \
$ok = $?; $code = $global:LASTEXITCODE; $e = [char]27; $b = [char]7; $marks = ''; \
if ($global:VelociState.Ran) { \
$result = if ($ok) { 0 } elseif ($code) { $code } else { 1 }; \
$marks = $e + ']133;D;' + $result + $b; $global:VelociState.Ran = $false }; \
if ($pwd.Provider.Name -eq 'FileSystem') { $marks += $e + ']9;9;' + $pwd.ProviderPath + $b }; \
$marks += $e + ']133;A' + $b; \
$text = (& $global:VelociState.Prompt) -join ''; \
$global:LASTEXITCODE = $code; \
$marks + $text + $e + ']133;B' + $b }; \
if (Get-Module PSReadLine) { \
$global:VelociState.Read = $function:PSConsoleHostReadLine; \
function global:PSConsoleHostReadLine { \
$line = & $global:VelociState.Read; \
if ($line -and $line.Trim()) { \
$e = [char]27; $b = [char]7; $global:VelociState.Ran = $true; \
$safe = $line.Replace('\\', '\\\\').Replace([string][char]10, '\\x0a').Replace(';', '\\x3b'); \
[Console]::Write($e + ']633;E;' + $safe + $b + $e + ']133;C' + $b) }; \
$line } }";

/// Stands for the name at the top of a new tab. `view.rs` draws the name three
/// lines tall wherever this sign is, so it scrolls along with everything else.
/// The sign is from the part of Unicode that is free for anyone's use.
pub const NAME_SIGN: char = '\u{e9f0}';

/// Prints that sign, and next to it a few facts, in PowerShell.
const POWERSHELL_GREETING: &str = "\
& { $wide = try { $Host.UI.RawUI.WindowSize.Width } catch { 80 }; \
$v = $PSVersionTable.PSVersion; $os = [Environment]::OSVersion; \
$facts = @(@('shell', ('PowerShell ' + $v.Major + '.' + $v.Minor)), \
@('system', $(if ($os.Platform -ne 'Win32NT') { [string]$os.Platform } \
elseif ($os.Version.Build -ge 22000) { 'Windows 11' } else { 'Windows 10' })), \
@('today', (Get-Date).ToString('dddd d MMMM'))); \
0..2 | ForEach-Object { \
$sign = if ($_ -eq 0) { [string][char]0xE9F0 } else { ' ' }; \
if ($wide -lt 60) { Write-Host $sign } else { \
Write-Host ($sign + (' ' * 24) + $facts[$_][0].PadRight(9)) -NoNewline -ForegroundColor DarkGray; \
Write-Host $facts[$_][1] } }; \
Write-Host '' }; ";

/// The same for bash, before the first prompt only. What bash starts inherits
/// the mark, so a bash inside bash doesn't greet you again.
const BASH_GREETING: &str = r#"if [ -z "$VELOCI_GREETED" ]; then export VELOCI_GREETED=1; __veloci_line() { if [ "${COLUMNS:-80}" -lt 60 ]; then printf '%b\n' "$1"; else printf '%b%24s\033[90m%-9s\033[0m%s\n' "$1" '' "$2" "$3"; fi; }; __veloci_line '\0356\0247\0260' shell "Bash ${BASH_VERSINFO[0]}.${BASH_VERSINFO[1]}"; __veloci_line ' ' system "$(. /etc/os-release 2>/dev/null; echo "${PRETTY_NAME:-$OSTYPE}")"; __veloci_line ' ' today "$(date '+%A %-d %B')"; echo; unset -f __veloci_line; fi; "#;

/// Runs before each bash prompt: how the last command went, and the folder.
const BASH_PROMPT: &str = r#"printf '\033]133;D;%s\007\033]7;file://%s%s\007\033]133;A\007' "$__veloci_code" "$HOSTNAME" "$PWD""#;
/// Bash prints this just before it runs a command.
const BASH_BEFORE: &str = r"\e]633;E;$(HISTTIMEFORMAT= history 1 2>/dev/null)\a\e]133;C\a";
/// Command Prompt can only change its prompt, so it can't tell exit codes.
const CMD_PROMPT: &str = r"$e]133;D$e\$e]9;9;$P$e\$e]133;A$e\$P$G";

/// Adds the marks to a shell that is about to start.
pub fn hook(profile: &Profile, args: &mut Vec<String>, env: &mut HashMap<String, String>, greet: bool) {
    match &profile.kind {
        Kind::PowerShell => {
            let ours = if greet { format!("{POWERSHELL_GREETING}{POWERSHELL}") } else { POWERSHELL.to_owned() };
            // A profile may already run something first. Then ours goes after it.
            if let Some(at) = args.iter().position(|arg| arg.eq_ignore_ascii_case("-command")) {
                if let Some(command) = args.get_mut(at + 1) {
                    command.push_str("; ");
                    command.push_str(&ours);
                }
            } else if !args.iter().any(|arg| arg.eq_ignore_ascii_case("-file")) {
                args.extend(["-NoExit".into(), "-Command".into(), ours]);
            }
        }
        Kind::Cmd => {
            env.insert("PROMPT".into(), CMD_PROMPT.into());
            if greet && args.is_empty() {
                args.extend(["/k".into(), format!("echo {NAME_SIGN}&echo.&echo.&echo.")]);
            }
        }
        Kind::Bash | Kind::Wsl(_) => {
            // Kept first, because everything after it changes `$?`.
            let greeting = if greet { BASH_GREETING } else { "" };
            env.insert("PROMPT_COMMAND".into(), format!("__veloci_code=$?; {greeting}{BASH_PROMPT}"));
            env.insert("PS0".into(), BASH_BEFORE.into());
            if matches!(profile.kind, Kind::Wsl(_)) {
                // WSLENV names the variables that Windows hands to Linux.
                let kept = std::env::var("WSLENV").map(|v| v + ":").unwrap_or_default();
                env.insert("WSLENV".into(), format!("{kept}PROMPT_COMMAND:PS0:COLORTERM:TERM_PROGRAM"));
            }
        }
        Kind::Ssh | Kind::Other => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan(chunks: &[&[u8]]) -> Vec<Signal> {
        let mut scanner = Scanner::default();
        let mut found = Vec::new();
        for chunk in chunks {
            scanner.feed(chunk, |signal| found.push(signal));
        }
        found
    }

    #[test]
    fn marks_are_found_even_when_cut_in_two() {
        let found =
            scan(&[b"hi\x1b]133;D;", b"1\x1b", b"\\\x1b]133;A\x07PS> \x1b[31mred", b"\x1b]633;E;cargo build\x07\x1b]133;C\x07"]);
        assert_eq!(found, [Signal::Done(Some(1)), Signal::Prompt, Signal::Command("cargo build".into()), Signal::Running]);
    }

    #[test]
    fn folders_and_progress() {
        let found = scan(&[b"\x1b]9;9;\"C:\\my code\"\x07\x1b]7;file://pc/home/a%20b\x07\x1b]9;4;1;40\x07\x1b]9;4;0;0\x07"]);
        assert_eq!(
            found,
            [
                Signal::Folder(r"C:\my code".into()),
                Signal::Folder("/home/a b".into()),
                Signal::Progress(Some(40)),
                Signal::Progress(None)
            ]
        );
    }

    #[test]
    fn other_sequences_are_ignored() {
        assert!(scan(&[b"\x1b]0;a title\x07\x1b]8;;http://x\x1b\\link\x1b]8;;\x1b\\"]).is_empty());
        assert!(scan(&[b"\x1b]", &vec![b'x'; 20_000], b"\x07"]).is_empty());
    }

    #[test]
    fn commands_lose_their_history_number() {
        assert_eq!(clean_command("  501  cargo test"), "cargo test");
        assert_eq!(clean_command("7z x a.zip"), "7z x a.zip");
        assert_eq!(clean_command(r"a\x3b b"), "a; b");
        assert_eq!(clean_command(r"cd C:\\new"), r"cd C:\new");
    }

    #[test]
    fn the_powershell_hook_survives_the_command_line() {
        assert!(!POWERSHELL.contains('"') && !POWERSHELL_GREETING.contains('"'));
        // Windows allows 32,767 characters in all.
        assert!(POWERSHELL.len() + POWERSHELL_GREETING.len() < 6000);
        assert!(POWERSHELL_GREETING.contains(&format!("0x{:X}", NAME_SIGN as u32)));
    }
}
