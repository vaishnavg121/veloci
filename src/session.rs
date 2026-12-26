//! One running shell, and the grid of characters it has printed.
//!
//! PowerShell was written to talk to a console window. To run it inside our own
//! window we use a "pseudoconsole" (ConPTY on Windows): Windows makes a console
//! that exists only as two pipes. We write key presses into one pipe and read
//! the shell's output from the other.
//!
//! A background thread, `EventLoop`, does that reading. It feeds every byte to
//! `Term`, which keeps the grid. The window thread reads the grid to draw it, so
//! the grid sits behind a lock (`FairMutex`) that only one thread holds at a time.

use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{self, Term};
use alacritty_terminal::tty::{self, Shell};
use alacritty_terminal::vte::ansi::{CursorShape, CursorStyle};
use eframe::egui;

use crate::config::{Config, Cursor};
use crate::greeting::Line;
use crate::milo::mood::is_job;
use crate::profiles::{Kind, Profile};
use crate::signals::{Signal, Tap, hook};
use crate::theme;

/// A command that is running.
#[derive(Clone)]
pub struct Running {
    /// What was typed. Empty if the shell doesn't tell.
    pub command: String,
    pub since: Instant,
    pub stopped: bool,
    /// Its number. The lines it prints have the same one.
    pub number: u32,
}

/// A command that has ended.
#[derive(Clone)]
pub struct Finished {
    pub command: String,
    pub code: Option<i32>,
    pub took: Duration,
    pub stopped: bool,
}

/// How a command ended that is worth a card.
#[derive(Clone)]
pub struct Outcome {
    pub code: Option<i32>,
    pub took: Duration,
    pub at: Instant,
}

/// Commands that take this long get a card.
pub const LONG: Duration = Duration::from_secs(2);

/// Something the app should know about.
pub enum News {
    Title,
    Clipboard(String),
    Bell,
    Started(Running),
    Finished(Finished),
    /// The shell itself has closed.
    Exited(String),
}

pub struct Session {
    pub term: Arc<FairMutex<Term<Listener>>>,
    pub title: String,
    /// The shell's current folder, if it tells us.
    pub folder: Option<String>,
    pub running: Option<Running>,
    pub last: Option<Finished>,
    pub progress: Option<u8>,
    /// The number of the newest prompt, and how some commands ended.
    pub number: u32,
    pub outcomes: HashMap<u32, Outcome>,
    pub started: Instant,
    /// The shell prints marks, so we know when commands start and end.
    pub hooked: bool,
    /// The name at the top. It shows while the shell loads, and then the shell
    /// prints it.
    pub greeting: Vec<Line>,
    /// When the first prompt came. Until then the shell is loading.
    pub ready: Option<Instant>,
    typed_command: String,
    events: Receiver<Event>,
    signals: Receiver<Signal>,
    to_shell: EventLoopSender,
    size: Arc<Mutex<WindowSize>>,
}

/// Settings of the terminal core that come from yours.
pub fn term_config(config: &Config) -> term::Config {
    let shape = match config.cursor {
        Cursor::Block => CursorShape::Block,
        Cursor::Bar => CursorShape::Beam,
        Cursor::Underline => CursorShape::Underline,
    };
    term::Config {
        scrolling_history: config.scrollback,
        default_cursor_style: CursorStyle { shape, blinking: config.cursor_blink },
        ..term::Config::default()
    }
}

impl Session {
    pub fn start(
        ctx: egui::Context,
        size: WindowSize,
        profile: &Profile,
        folder: Option<String>,
        config: &Config,
        greeting: Vec<Line>,
    ) -> io::Result<Self> {
        let shared_size = Arc::new(Mutex::new(size));
        let (to_window, events) = mpsc::channel();
        let (found, signals) = mpsc::channel();
        let shell_slot = Arc::new(OnceLock::new());
        let listener = Listener { to_window, to_shell: shell_slot.clone(), size: shared_size.clone(), ctx };

        let mut args = profile.args.clone();
        // Programs check these to learn what the terminal can do.
        let mut env = HashMap::from([
            ("COLORTERM".to_owned(), "truecolor".to_owned()),
            ("TERM_PROGRAM".to_owned(), crate::APP_NAME.to_owned()),
            ("TERM_PROGRAM_VERSION".to_owned(), env!("CARGO_PKG_VERSION").to_owned()),
        ]);
        if !cfg!(windows) {
            env.insert("TERM".into(), "xterm-256color".into());
        }
        if let Kind::Wsl(_) = profile.kind {
            // Folders inside Linux are Linux's own business, so `wsl` goes there itself.
            let inside = folder.clone().or_else(|| profile.folder.as_ref().map(|f| f.to_string_lossy().into_owned()));
            args.extend(["--cd".into(), inside.unwrap_or_else(|| "~".into())]);
        }
        let hooked = config.shell_integration;
        if hooked {
            hook(profile, &mut args, &mut env, &greeting, config);
        }
        let start =
            folder.map(PathBuf::from).or_else(|| profile.folder.clone()).filter(|path| path.is_dir()).or_else(std::env::home_dir);
        let options = tty::Options {
            shell: Some(Shell::new(quote(&profile.program), args)),
            working_directory: start,
            env,
            drain_on_exit: true,
            #[cfg(windows)]
            escape_args: true,
        };
        let pty = Tap::new(tty::new(&options, size, 0)?, found);

        let term = Arc::new(FairMutex::new(Term::new(term_config(config), &GridSize::from(size), listener.clone())));
        let event_loop = EventLoop::new(term.clone(), listener, pty, true, false)?;
        let to_shell = event_loop.channel();
        let _ = shell_slot.set(to_shell.clone());
        event_loop.spawn();

        Ok(Self {
            term,
            title: String::new(),
            folder: None,
            running: None,
            last: None,
            progress: None,
            number: 0,
            outcomes: HashMap::new(),
            started: Instant::now(),
            hooked,
            greeting,
            // The others don't tell.
            ready: (!hooked || matches!(profile.kind, Kind::Ssh | Kind::Other)).then(Instant::now),
            typed_command: String::new(),
            events,
            signals,
            to_shell,
            size: shared_size,
        })
    }

    /// Everything that happened since the last time.
    pub fn news(&mut self) -> Vec<News> {
        let mut news = Vec::new();
        for signal in self.signals.try_iter() {
            match signal {
                Signal::Command(command) => self.typed_command = command,
                Signal::Running => {
                    let running = Running {
                        command: std::mem::take(&mut self.typed_command),
                        since: Instant::now(),
                        stopped: false,
                        number: self.number,
                    };
                    self.running = Some(running.clone());
                    news.push(News::Started(running));
                }
                Signal::Done(code) => {
                    self.progress = None;
                    // The first prompt also says "done", before anything ran.
                    if let Some(run) = self.running.take() {
                        let done = Finished { command: run.command, code, took: run.since.elapsed(), stopped: run.stopped };
                        let failed = !matches!(code, None | Some(0)) && !run.stopped;
                        if failed || done.took >= LONG && is_job(&done.command) {
                            self.outcomes.insert(run.number, Outcome { code, took: done.took, at: Instant::now() });
                            // The oldest ones are far out of sight.
                            let old = self.number.saturating_sub(2000);
                            self.outcomes.retain(|number, _| *number >= old);
                        }
                        self.last = Some(done.clone());
                        news.push(News::Finished(done));
                    }
                }
                Signal::Folder(folder) => self.folder = Some(folder),
                Signal::Progress(progress) => self.progress = progress,
                Signal::LinkEnd => {}
                Signal::Prompt => {
                    self.number += 1;
                    self.ready.get_or_insert_with(Instant::now);
                }
            }
        }
        for event in self.events.try_iter() {
            match event {
                Event::Title(title) => {
                    self.title = tidy_title(&title);
                    news.push(News::Title);
                }
                Event::ResetTitle => {
                    self.title.clear();
                    news.push(News::Title);
                }
                Event::ClipboardStore(_, text) => news.push(News::Clipboard(text)),
                Event::Bell => news.push(News::Bell),
                Event::ChildExit(status) => news.push(News::Exited(status.to_string())),
                Event::Exit => news.push(News::Exited(String::new())),
                _ => {}
            }
        }
        news
    }

    /// Sends bytes to the shell, as if typed.
    pub fn send(&self, bytes: Vec<u8>) {
        if !bytes.is_empty() {
            let _ = self.to_shell.send(Msg::Input(bytes.into()));
        }
    }

    /// Tells both the grid and the shell how many characters now fit.
    pub fn resize(&self, new: WindowSize) {
        {
            let mut size = self.size.lock().unwrap();
            if (size.num_cols, size.num_lines) == (new.num_cols, new.num_lines) {
                return;
            }
            *size = new;
            // The lock is released here, before we take the next one. Holding
            // two at once is how threads end up waiting for each other forever.
        }
        self.term.lock().resize(GridSize::from(new));
        let _ = self.to_shell.send(Msg::Resize(new));
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.to_shell.send(Msg::Shutdown);
    }
}

/// Receives news from the terminal core. It runs on the background thread.
#[derive(Clone)]
pub struct Listener {
    to_window: Sender<Event>,
    to_shell: Arc<OnceLock<EventLoopSender>>,
    size: Arc<Mutex<WindowSize>>,
    ctx: egui::Context,
}

impl Listener {
    fn reply(&self, text: String) {
        if let Some(shell) = self.to_shell.get() {
            let _ = shell.send(Msg::Input(text.into_bytes().into()));
        }
    }
}

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        match event {
            // Programs can ask the terminal questions, such as "where is the
            // cursor?". Some wait for the answer, so reply right here.
            Event::PtyWrite(text) => self.reply(text),
            Event::ColorRequest(index, format) => {
                self.reply(format(theme::answer(index)));
            }
            Event::TextAreaSizeRequest(format) => {
                let size = *self.size.lock().unwrap();
                self.reply(format(size));
            }
            // New output: all the window has to do is draw again.
            Event::Wakeup => self.ctx.request_repaint(),
            other => {
                let _ = self.to_window.send(other);
                self.ctx.request_repaint();
            }
        }
    }
}

struct GridSize {
    columns: usize,
    lines: usize,
}

impl From<WindowSize> for GridSize {
    fn from(size: WindowSize) -> Self {
        Self { columns: size.num_cols as usize, lines: size.num_lines as usize }
    }
}

impl Dimensions for GridSize {
    fn total_lines(&self) -> usize {
        self.lines
    }
    fn screen_lines(&self) -> usize {
        self.lines
    }
    fn columns(&self) -> usize {
        self.columns
    }
}

/// Windows splits a command line at spaces, so a path like
/// `C:\Program Files\...` has to be in quotes.
fn quote(program: &str) -> String {
    if cfg!(windows) && program.contains(' ') && !program.starts_with('"') {
        format!("\"{program}\"")
    } else {
        program.to_owned()
    }
}

/// Shells often set the title to the path of their .exe, which says nothing.
fn tidy_title(title: &str) -> String {
    let title = title.trim().trim_start_matches("Administrator: ");
    if title.to_ascii_lowercase().ends_with(".exe") { String::new() } else { title.chars().filter(|c| !c.is_control()).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles() {
        assert_eq!(tidy_title(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"), "");
        assert_eq!(tidy_title("Administrator: cargo build"), "cargo build");
    }
}
