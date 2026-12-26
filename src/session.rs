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

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::tty::{self, Shell};
use eframe::egui;

use crate::theme;

/// How many lines you can scroll back through.
const HISTORY: usize = 20_000;

pub struct Session {
    pub term: Arc<FairMutex<Term<Listener>>>,
    pub events: Receiver<Event>,
    pub shell_name: String,
    to_shell: EventLoopSender,
    size: Arc<Mutex<WindowSize>>,
}

impl Session {
    pub fn start(ctx: egui::Context, size: WindowSize) -> io::Result<Self> {
        let shared_size = Arc::new(Mutex::new(size));
        let (to_window, events) = mpsc::channel();
        let shell_slot = Arc::new(OnceLock::new());
        let listener = Listener {
            to_window,
            to_shell: shell_slot.clone(),
            size: shared_size.clone(),
            ctx,
        };

        let (shell, shell_name) = pick_shell();
        let options = tty::Options {
            shell: Some(shell),
            working_directory: start_folder(),
            // Programs check these to learn what the terminal can do.
            env: HashMap::from([
                ("COLORTERM".into(), "truecolor".into()),
                ("TERM_PROGRAM".into(), crate::APP_NAME.into()),
                #[cfg(not(windows))]
                ("TERM".into(), "xterm-256color".into()),
            ]),
            drain_on_exit: true,
            #[cfg(windows)]
            escape_args: true,
        };
        let pty = tty::new(&options, size, 0)?;

        let config = Config {
            scrolling_history: HISTORY,
            ..Config::default()
        };
        let term = Arc::new(FairMutex::new(Term::new(
            config,
            &GridSize::from(size),
            listener.clone(),
        )));
        let event_loop = EventLoop::new(term.clone(), listener, pty, true, false)?;
        let to_shell = event_loop.channel();
        let _ = shell_slot.set(to_shell.clone());
        event_loop.spawn();

        Ok(Self {
            term,
            events,
            shell_name,
            to_shell,
            size: shared_size,
        })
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
                self.reply(format(theme::to_rgb(theme::by_index(index))));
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
        Self {
            columns: size.num_cols as usize,
            lines: size.num_lines as usize,
        }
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

/// Picks the shell: `NILA_SHELL` if it is set, then PowerShell 7 if it is
/// installed, then the Windows PowerShell that comes with Windows.
fn pick_shell() -> (Shell, String) {
    if let Ok(program) = std::env::var("NILA_SHELL")
        && !program.trim().is_empty()
    {
        let name = PathBuf::from(&program).file_stem().map_or_else(
            || program.clone(),
            |stem| stem.to_string_lossy().into_owned(),
        );
        return (Shell::new(quote(&program), vec![]), name);
    }
    if cfg!(windows) {
        let no_logo = vec!["-NoLogo".to_owned()];
        match find_on_path("pwsh.exe") {
            Some(path) => (Shell::new(quote(&path), no_logo), "PowerShell 7".into()),
            None => (
                Shell::new("powershell.exe".into(), no_logo),
                "Windows PowerShell".into(),
            ),
        }
    } else {
        (Shell::new("bash".into(), vec![]), "bash".into())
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

fn find_on_path(program: &str) -> Option<String> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|folder| folder.join(program))
        // `is_file` fails on Store apps, whose entries here are special links.
        .find(|path| path.symlink_metadata().is_ok())
        .map(|path| path.to_string_lossy().into_owned())
}

/// The folder given on the command line (`nila C:\code`), or your home folder.
fn start_folder() -> Option<PathBuf> {
    std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .filter(|path| path.is_dir())
        .or_else(std::env::home_dir)
}
