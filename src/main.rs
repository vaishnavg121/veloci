//! Nila: a terminal with its own look, running real PowerShell.
//!
//! - `session` runs the shell and keeps the grid of characters it prints.
//! - `view` draws that grid and handles typing and the mouse.
//! - `input` turns keys into the bytes a shell expects.
//! - `chrome` is the title bar and window edges.
//! - `boxdraw` draws lines and blocks so that they join up.
//! - `theme` has every colour.

// Without this, Windows would open a console window next to ours.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod boxdraw;
mod chrome;
mod input;
mod session;
mod theme;
mod view;

use std::sync::Arc;
use std::time::{Duration, Instant};

use alacritty_terminal::event::Event;
use eframe::egui::{
    self, Align2, FontData, FontDefinitions, FontFamily, FontId, Rect, ViewportBuilder,
    ViewportCommand, vec2,
};

use session::Session;
use view::View;

/// Change this (and `name` in Cargo.toml) to rename the app.
pub const APP_NAME: &str = "Nila";

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title(APP_NAME)
            .with_app_id("nila")
            .with_icon(chrome::icon())
            .with_inner_size([980.0, 620.0])
            .with_min_inner_size([420.0, 200.0])
            .with_decorations(false),
        // Ctrl+C and Ctrl+V mean different things in a terminal, so we want the
        // plain key presses.
        clipboard_shortcuts: false,
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        APP_NAME,
        options,
        Box::new(|context| Ok(Box::new(App::new(context)))),
    )
}

struct App {
    /// The running shell, or why there isn't one. Empty until the first frame,
    /// when we know how many characters fit and can start the shell at that size.
    session: Option<Result<Session, String>>,
    view: View,
    title: String,
    started: Instant,
    bell: Option<Instant>,
}

impl App {
    fn new(context: &eframe::CreationContext<'_>) -> Self {
        let ctx = &context.egui_ctx;
        ctx.set_fonts(fonts());
        ctx.set_theme(egui::Theme::Dark);
        ctx.options_mut(|options| options.zoom_with_keyboard = false);
        #[cfg(windows)]
        chrome::style_window(context);

        Self {
            session: None,
            view: View::new(),
            title: APP_NAME.to_owned(),
            started: Instant::now(),
            bell: None,
        }
    }

    fn start_shell(&mut self, ui: &egui::Ui, text_area: Rect) {
        let size = self.view.fit(ui, text_area);
        let session = Session::start(ui.ctx().clone(), size)
            .map_err(|error| format!("The shell couldn't start: {error}"));
        if let Ok(session) = &session {
            self.title = session.shell_name.clone();
        }
        self.started = Instant::now();
        self.session = Some(session);
    }

    /// Handles news from the terminal core that arrived since the last frame.
    fn handle_events(&mut self, ctx: &egui::Context) {
        let Some(Ok(session)) = &self.session else {
            return;
        };
        let mut ended = None;
        for event in session.events.try_iter() {
            match event {
                Event::Title(title) => {
                    self.title = tidy_title(&title, &session.shell_name);
                    ctx.send_viewport_cmd(ViewportCommand::Title(self.title.clone()));
                }
                Event::ResetTitle => self.title = session.shell_name.clone(),
                Event::ClipboardStore(_, text) => self.view.copy_to_clipboard(text),
                Event::Bell => self.bell = Some(Instant::now()),
                Event::ChildExit(status) => ended = Some(status.to_string()),
                Event::Exit => {
                    ended.get_or_insert_default();
                }
                _ => {}
            }
        }
        if let Some(status) = ended {
            if self.started.elapsed() < Duration::from_secs(2) {
                // It died at once, so something is wrong. Closing the window
                // would hide that.
                self.session = Some(Err(format!(
                    "The shell closed as soon as it started ({status})."
                )));
            } else {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        theme::NIGHT.to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.handle_events(&ui.ctx().clone());

        let window = ui.max_rect();
        let focused = ui.input(|input| input.focused);
        let text_area = Rect::from_min_max(
            window.min + vec2(chrome::PADDING, chrome::TITLE_BAR + 4.0),
            window.max - vec2(chrome::PADDING, 8.0),
        );

        if self.session.is_none() {
            self.start_shell(ui, text_area);
        }
        match &self.session {
            Some(Ok(session)) => self.view.show(ui, text_area, session, focused),
            Some(Err(problem)) => {
                ui.painter().text(
                    text_area.min,
                    Align2::LEFT_TOP,
                    format!("{problem}\nTo use another shell, set NILA_SHELL to its full path."),
                    FontId::proportional(14.0),
                    theme::TEXT,
                );
            }
            None => {}
        }
        let session = self
            .session
            .as_ref()
            .and_then(|session| session.as_ref().ok());
        chrome::title_bar(ui, window, session, &self.title, focused);
        chrome::resize_edges(ui, window);
        self.paint_bell(ui, window);
    }
}

impl App {
    /// Instead of a sound, the bell lights a thin line that fades out.
    fn paint_bell(&mut self, ui: &egui::Ui, window: Rect) {
        const FADE: f32 = 0.4;
        let Some(age) = self.bell.map(|at| at.elapsed().as_secs_f32()) else {
            return;
        };
        if age > FADE {
            self.bell = None;
            return;
        }
        let line = window.with_max_y(window.top() + 2.0);
        ui.painter()
            .rect_filled(line, 0, theme::MOON.gamma_multiply(1.0 - age / FADE));
        ui.ctx().request_repaint();
    }
}

/// PowerShell sets the title to the full path of its .exe. Show its name instead.
fn tidy_title(title: &str, shell_name: &str) -> String {
    let title = title.trim();
    if title.is_empty() || title.to_ascii_lowercase().ends_with(".exe") {
        shell_name.to_owned()
    } else {
        title.to_owned()
    }
}

/// Uses the fonts that come with Windows. Any that is missing is skipped, and
/// egui's own fonts stay at the end of the list as a fallback.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let folder = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into()) + r"\Fonts\";
    let mut add = |family: FontFamily, files: &[&str]| {
        for file in files {
            if let Ok(bytes) = std::fs::read(format!("{folder}{file}")) {
                fonts
                    .font_data
                    .insert((*file).into(), Arc::new(FontData::from_owned(bytes)));
                fonts
                    .families
                    .entry(family)
                    .or_default()
                    .insert(0, (*file).into());
                return;
            }
        }
    };
    add(
        FontFamily::Monospace,
        &["CascadiaMono.ttf", "CascadiaCode.ttf", "consola.ttf"],
    );
    add(FontFamily::Proportional, &["SegUIVar.ttf", "segoeui.ttf"]);
    fonts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles() {
        let path = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
        assert_eq!(tidy_title(path, "Windows PowerShell"), "Windows PowerShell");
        assert_eq!(tidy_title("cargo build", "PowerShell 7"), "cargo build");
        assert_eq!(tidy_title("", "PowerShell 7"), "PowerShell 7");
    }
}
