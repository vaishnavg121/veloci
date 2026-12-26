//! Veloci: a pixel glass terminal for Windows, with every shell you have and a
//! small dinosaur who reacts to what happens.
//!
//! - `app` holds everything together: tabs, keys, and what happens when.
//! - `session` runs one shell and keeps the grid of characters it prints.
//! - `signals` learns from the shell when commands start, end and fail.
//! - `view` draws a grid and handles the mouse over it.
//! - `panes`, `profiles`, `actions` and `config` are what their names say.
//! - `milo` is the dinosaur, and `ui` the interface around the terminal.
//! - `theme` has every colour.

// Without this, Windows would open a console window next to ours.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod actions;
mod app;
mod boxdraw;
mod config;
mod fonts;
mod greeting;
mod input;
mod milo;
mod panes;
mod platform;
mod profiles;
mod session;
mod signals;
mod theme;
mod ui;
mod view;

use eframe::egui::{ViewportBuilder, WindowLevel};

/// Change this (and `name` in Cargo.toml) to rename the app.
pub const APP_NAME: &str = "Veloci";

/// What Veloci was asked to open: `veloci [-p shell] [-d folder] [command ...]`.
#[derive(Default, Debug, PartialEq)]
pub struct Request {
    pub profile: Option<String>,
    pub folder: Option<String>,
    pub command: Vec<String>,
}

impl Request {
    fn parse(arguments: impl IntoIterator<Item = String>) -> Self {
        let mut request = Self::default();
        let mut arguments = arguments.into_iter().peekable();
        while let Some(argument) = arguments.next() {
            match argument.as_str() {
                "-p" | "--profile" => request.profile = arguments.next(),
                "-d" | "--folder" => request.folder = arguments.next(),
                // A folder on its own opens there.
                _ if std::path::Path::new(&argument).is_dir() && arguments.peek().is_none() => request.folder = Some(argument),
                "--" => request.command.extend(arguments.by_ref()),
                _ => {
                    request.command.push(argument);
                    request.command.extend(arguments.by_ref());
                }
            }
        }
        request
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

fn main() -> eframe::Result {
    let (store, config) = config::Store::open();
    let request = Request::parse(std::env::args().skip(1));
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title(APP_NAME)
            .with_app_id("veloci")
            .with_icon(ui::window::app_icon())
            .with_inner_size([1160.0, 760.0])
            .with_min_inner_size([540.0, 320.0])
            .with_decorations(false)
            // Lets the desktop show through. It can't be switched on later.
            .with_transparent(true)
            .with_maximized(config.start_maximized)
            .with_window_level(if config.always_on_top { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal }),
        // Ctrl+C and Ctrl+V mean different things in a terminal, so we want the
        // plain key presses.
        clipboard_shortcuts: false,
        centered: true,
        ..Default::default()
    };
    eframe::run_native(APP_NAME, options, Box::new(|context| Ok(Box::new(app::App::new(context, store, config, request)))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(arguments: &[&str]) -> Request {
        Request::parse(arguments.iter().map(|a| (*a).to_owned()))
    }

    #[test]
    fn arguments() {
        assert!(parse(&[]).is_empty());
        let request = parse(&["-p", "Ubuntu", "-d", "/tmp"]);
        assert_eq!((request.profile.as_deref(), request.folder.as_deref()), (Some("Ubuntu"), Some("/tmp")));
        assert_eq!(parse(&["/tmp"]).folder.as_deref(), Some("/tmp"));
        assert_eq!(parse(&["python", "-p", "8000"]).command, ["python", "-p", "8000"]);
    }
}
