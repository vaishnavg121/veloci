//! Draws one pane's grid of characters, and handles the mouse over it.

use std::collections::HashMap;

use alacritty_terminal::event::WindowSize;
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Direction, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::search::{Match, RegexIter, RegexSearch};
use alacritty_terminal::term::{Term, TermMode};
use alacritty_terminal::vte::ansi::CursorShape;
use eframe::egui::epaint::text::VariationCoords;
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{
    Align2, Color32, CursorIcon, Event, FontId, Key, Modifiers, MouseWheelUnit, Painter, PointerButton, Pos2, Rect, Response,
    Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};

use crate::app::duration_words;
use crate::config::{Config, Motion, PIXEL_FONT};
use crate::milo::mood::is_job;
use crate::session::{LONG, Listener, Session};
use crate::signals::command_of;
use crate::theme::{Theme, fade, from_rgb, mix};
use crate::ui::kit::{crisp, label, light};
use crate::{boxdraw, greeting, input};

/// How the text looks, for every pane.
pub struct Look<'a> {
    pub theme: &'a Theme,
    pub config: &'a Config,
    /// The shell's name, for while it loads.
    pub shell: &'a str,
    /// The blinking cursor is in its visible half.
    pub blink: bool,
}

/// What the mouse asked for, for the app to do.
pub enum Ask {
    Focus,
    Copy,
    Paste,
    Open(String),
    Zoom(f32),
}

/// What you are searching for in a pane.
pub struct Search {
    pub regex: RegexSearch,
    pub current: Option<Match>,
}

/// A web address, up to a space or a sign that can't be part of one.
const WEB_ADDRESS: &str = r#"https?://[^\x00-\x20\x7f"<>\^`{|}]+"#;

#[derive(Default)]
pub struct View {
    /// Wheel movement too small to be a whole line yet.
    wheel: f32,
    /// The mouse button and cell last reported to a program that tracks the mouse.
    held: Option<u8>,
    last_cell: (usize, usize),
    links: Option<RegexSearch>,
}

/// Size of one character cell, plus what's needed to centre text in it.
#[derive(Clone, Copy)]
struct Cell {
    size: Vec2,
    letter_spacing: f32,
    text_top: f32,
    pixel: f32,
    font_size: f32,
    /// The font has one weight only.
    single_weight: bool,
}

/// Text that shares one style, so it can be drawn in one go.
struct Run {
    row: usize,
    column: usize,
    text: String,
    color: Color32,
    flags: Flags,
}

/// "0:42", "12:05", "1:02:03": for something that is still going on.
pub fn clock_words(time: std::time::Duration) -> String {
    let seconds = time.as_secs();
    match seconds {
        0..3600 => format!("{}:{:02}", seconds / 60, seconds % 60),
        _ => format!("{}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60),
    }
}

/// How many columns and lines fit in `area`.
pub fn fit(ui: &Ui, area: Rect, config: &Config) -> WindowSize {
    let cell = measure(ui, config).size;
    WindowSize {
        num_cols: ((area.width() / cell.x) as u16).max(2),
        num_lines: ((area.height() / cell.y) as u16).max(1),
        cell_width: cell.x as u16,
        cell_height: cell.y as u16,
    }
}

/// Works out the cell size from the font, rounded to whole pixels so that every
/// column and row is the same size on screen.
fn measure(ui: &Ui, config: &Config) -> Cell {
    let scale = ui.ctx().pixels_per_point();
    let pixel = 1.0 / scale;
    let font_size = if config.font == PIXEL_FONT { crisp(scale, config.font_size) } else { config.font_size };
    let sample = ui.painter().layout_no_wrap("M".repeat(50), FontId::monospace(font_size), Color32::WHITE);
    let advance = sample.size().x / 50.0;
    let width = (advance / pixel).round().max(1.0) * pixel;
    let height = (sample.size().y * config.line_height / pixel).round().max(1.0) * pixel;
    Cell {
        size: vec2(width, height),
        letter_spacing: width - advance,
        text_top: ((height - sample.size().y) / 2.0 / pixel).round() * pixel,
        pixel,
        font_size,
        single_weight: config.font == PIXEL_FONT,
    }
}

impl View {
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ui: &mut Ui,
        id: u64,
        area: Rect,
        hit: Rect,
        session: &Session,
        look: &Look,
        focused: bool,
        search: Option<&mut Search>,
    ) -> Vec<Ask> {
        let cell = measure(ui, look.config);
        session.resize(fit(ui, area, look.config));
        let mut asks = Vec::new();
        // Not focusable: otherwise Tab would move focus around the window
        // instead of reaching the shell. `hit` is a little larger than the text,
        // so that a drag may start in the margin.
        let response = ui.interact(hit, ui.scope_id().with(("grid", id)), Sense::CLICK | Sense::DRAG);
        if response.contains_pointer() && ui.input(|input| input.pointer.any_pressed()) {
            asks.push(Ask::Focus);
        }
        self.mouse(ui, &response, area, cell, session, look, &mut asks);
        self.paint(ui, area, hit, cell, session, look, focused, search);
        asks
    }

    // ---- Mouse ----

    #[allow(clippy::too_many_arguments)]
    fn mouse(
        &mut self,
        ui: &Ui,
        response: &Response,
        area: Rect,
        cell: Cell,
        session: &Session,
        look: &Look,
        asks: &mut Vec<Ask>,
    ) {
        let mods = ui.input(|input| input.modifiers);
        let mode = *session.term.lock().mode();
        // Some full-screen programs ask to be told about the mouse. Holding
        // Shift overrides that, so you can still select text in them.
        let program_wants_mouse = mode.intersects(TermMode::MOUSE_MODE) && mode.contains(TermMode::SGR_MOUSE) && !mods.shift;

        if response.hovered() {
            self.wheel(ui, area, cell, session, mode, program_wants_mouse, asks);
        }
        if program_wants_mouse {
            self.report_mouse(ui, response, area, cell, session, mode);
            return;
        }
        if response.hovered() {
            ui.set_cursor_icon(CursorIcon::Text);
            if mods.ctrl && self.link(ui, response, area, cell, session, look, asks) {
                return;
            }
        }

        let Some(pointer) = response.interact_pointer_pos() else {
            return;
        };
        if response.secondary_clicked() {
            // Right-click copies the selection, or pastes if there is none.
            let selected = session.term.lock().selection.as_ref().is_some_and(|s| !s.is_empty());
            if selected {
                asks.push(Ask::Copy);
            } else if look.config.right_click_paste {
                asks.push(Ask::Paste);
            }
            return;
        }

        let mut term = session.term.lock();
        let offset = term.grid().display_offset();
        let (column, row) = cell_at(pointer, area, cell, term.columns(), term.screen_lines());
        let point = Point::new(Line(row as i32 - offset as i32), Column(column));
        let past_middle = (pointer.x - area.left()) / cell.size.x - column as f32 > 0.5;
        let side = if past_middle { Side::Right } else { Side::Left };

        if response.triple_clicked() {
            term.selection = Some(Selection::new(SelectionType::Lines, point, side));
        } else if response.double_clicked() {
            term.selection = Some(Selection::new(SelectionType::Semantic, point, side));
        } else if response.clicked() {
            term.selection = None;
        } else if response.drag_started_by(PointerButton::Primary) {
            let start = ui.input(|input| input.pointer.press_origin()).unwrap_or(pointer);
            let (column, row) = cell_at(start, area, cell, term.columns(), term.screen_lines());
            let past_middle = (start.x - area.left()) / cell.size.x - column as f32 > 0.5;
            let side = if past_middle { Side::Right } else { Side::Left };
            let start = Point::new(Line(row as i32 - offset as i32), Column(column));
            term.selection = Some(Selection::new(SelectionType::Simple, start, side));
        }
        if response.dragged_by(PointerButton::Primary) {
            if let Some(selection) = &mut term.selection {
                selection.update(point, side);
            }
            // Dragging past the top or bottom edge keeps scrolling.
            let beyond = if pointer.y < area.top() {
                1
            } else if pointer.y > area.bottom() {
                -1
            } else {
                0
            };
            if beyond != 0 {
                term.scroll_display(Scroll::Delta(beyond));
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(30));
            }
        }
        let selected = response.drag_stopped() || response.double_clicked() || response.triple_clicked();
        if look.config.copy_on_select && selected {
            asks.push(Ask::Copy);
        }
    }

    /// Ctrl+click opens a web address. Returns whether the pointer is on one.
    #[allow(clippy::too_many_arguments)]
    fn link(
        &mut self,
        ui: &Ui,
        response: &Response,
        area: Rect,
        cell: Cell,
        session: &Session,
        look: &Look,
        asks: &mut Vec<Ask>,
    ) -> bool {
        let Some(pointer) = response.hover_pos().filter(|at| area.contains(*at)) else { return false };
        let term = session.term.lock();
        let offset = term.grid().display_offset() as i32;
        let (column, row) = cell_at(pointer, area, cell, term.columns(), term.screen_lines());
        let point = Point::new(Line(row as i32 - offset), Column(column));
        // A program can attach an address to any text. Otherwise, look for one.
        let (address, span) = match term.grid()[point].hyperlink().filter(|link| command_of(link.uri()).is_none()) {
            Some(link) => (link.uri().to_owned(), point..=point),
            None => {
                if self.links.is_none() {
                    self.links = RegexSearch::new(WEB_ADDRESS).ok();
                }
                let Some(regex) = &mut self.links else { return false };
                let Some(found) = visible_matches(&term, regex).into_iter().find(|m| m.contains(&point)) else { return false };
                let text = term.bounds_to_string(*found.start(), *found.end());
                (text.trim_end_matches(['.', ',', ';', ':', ')', ']', '\'', '!', '?']).to_owned(), found)
            }
        };
        let last = term.columns() - 1;
        drop(term);
        // Only web pages. Anything else could start a program.
        if !address.starts_with("https://") && !address.starts_with("http://") {
            return false;
        }
        for line in span.start().line.0..=span.end().line.0 {
            let from = if line == span.start().line.0 { span.start().column.0 } else { 0 };
            let to = if line == span.end().line.0 { span.end().column.0 } else { last };
            if let Ok(row) = usize::try_from(line + offset) {
                let rect = cell_rect(area, cell, from, row, to - from + 1);
                ui.painter().hline(rect.x_range(), rect.bottom() - cell.pixel, Stroke::new(1.0, look.theme.accent));
            }
        }
        ui.set_cursor_icon(CursorIcon::PointingHand);
        // The address in full, because the text on screen may say something else.
        let place = Rect::from_center_size(response.hover_pos().unwrap_or(area.min), vec2(0.0, cell.size.y + 8.0));
        crate::ui::kit::tip(&response.clone().with_new_rect(place), &address);
        if response.clicked() {
            asks.push(Ask::Open(address));
        }
        true
    }

    #[allow(clippy::too_many_arguments)]
    fn wheel(
        &mut self,
        ui: &Ui,
        area: Rect,
        cell: Cell,
        session: &Session,
        mode: TermMode,
        program_wants_mouse: bool,
        asks: &mut Vec<Ask>,
    ) {
        let (lines, zoom) = ui.input(|input| {
            let mut lines = 0.0;
            let mut zoom = 0.0;
            for event in &input.events {
                if let Event::MouseWheel { unit, delta, modifiers, .. } = event {
                    if modifiers.ctrl {
                        zoom += delta.y.signum();
                    } else {
                        lines += match unit {
                            MouseWheelUnit::Line => delta.y * 3.0,
                            MouseWheelUnit::Point => delta.y / cell.size.y,
                            MouseWheelUnit::Page => delta.y * area.height() / cell.size.y,
                        };
                    }
                }
            }
            (lines, zoom)
        });
        if zoom != 0.0 {
            asks.push(Ask::Zoom(zoom));
        }
        self.wheel += lines;
        let whole = self.wheel.trunc();
        self.wheel -= whole;
        let steps = whole as i32;
        if steps == 0 {
            return;
        }

        if program_wants_mouse {
            let pointer = ui.input(|input| input.pointer.hover_pos()).unwrap_or(area.min);
            let (columns, rows) = grid_size(session);
            let (column, row) = cell_at(pointer, area, cell, columns, rows);
            let button = if steps > 0 { 64 } else { 65 };
            let report = input::encode_mouse(button, Modifiers::NONE, false, true, column, row);
            session.send(report.repeat(steps.unsigned_abs().div_ceil(3) as usize));
        } else if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
            // Full-screen programs such as `less` have no scrollback of their
            // own here, so the wheel presses the arrow keys instead.
            let key = if steps > 0 { Key::ArrowUp } else { Key::ArrowDown };
            let app_cursor = mode.contains(TermMode::APP_CURSOR);
            if let Some(bytes) = input::encode_key(key, Modifiers::NONE, app_cursor) {
                session.send(bytes.repeat(steps.unsigned_abs() as usize));
            }
        } else {
            session.term.lock().scroll_display(Scroll::Delta(steps));
        }
    }

    fn report_mouse(&mut self, ui: &Ui, response: &Response, area: Rect, cell: Cell, session: &Session, mode: TermMode) {
        let (columns, rows) = grid_size(session);
        let events = ui.input(|input| input.events.clone());
        for event in events {
            match event {
                Event::PointerButton { pos, button, pressed, modifiers } => {
                    let code = match button {
                        PointerButton::Primary => 0,
                        PointerButton::Middle => 1,
                        PointerButton::Secondary => 2,
                        _ => continue,
                    };
                    // Ignore presses elsewhere, but always report letting go.
                    if pressed && !response.contains_pointer() || !pressed && self.held.is_none() {
                        continue;
                    }
                    self.held = pressed.then_some(code);
                    self.last_cell = cell_at(pos, area, cell, columns, rows);
                    let (column, row) = self.last_cell;
                    session.send(input::encode_mouse(code, modifiers, false, pressed, column, row));
                }
                Event::PointerMoved(pos) => {
                    let wanted =
                        mode.contains(TermMode::MOUSE_MOTION) || mode.contains(TermMode::MOUSE_DRAG) && self.held.is_some();
                    let at = cell_at(pos, area, cell, columns, rows);
                    if !wanted || at == self.last_cell || !response.contains_pointer() {
                        continue;
                    }
                    self.last_cell = at;
                    // 3 stands for "no button".
                    let button = self.held.unwrap_or(3);
                    let mods = ui.input(|input| input.modifiers);
                    session.send(input::encode_mouse(button, mods, true, true, at.0, at.1));
                }
                _ => {}
            }
        }
    }

    // ---- Drawing ----

    #[allow(clippy::too_many_arguments)]
    fn paint(
        &self,
        ui: &Ui,
        area: Rect,
        whole: Rect,
        cell: Cell,
        session: &Session,
        look: &Look,
        focused: bool,
        search: Option<&mut Search>,
    ) {
        let theme = look.theme;
        let painter = ui.painter().with_clip_rect(area.expand(2.0));
        let term = session.term.lock();
        let (matches, current) = match search {
            Some(search) => (visible_matches(&term, &mut search.regex), search.current.clone()),
            None => (Vec::new(), None),
        };
        let blinks = term.cursor_style().blinking && focused && !look.blink;
        let content = term.renderable_content();
        let offset = content.display_offset as i32;
        let cursor = content.cursor;
        let selection = content.selection;
        let mut cursor_shape = cursor.shape;
        if cursor_shape != CursorShape::Hidden && !focused {
            cursor_shape = CursorShape::HollowBlock;
        }
        if blinks {
            cursor_shape = CursorShape::Hidden;
        }
        // The name at the top. While the shell loads, a light goes over it.
        let time = ui.input(|input| input.time);
        let loading = session.ready.is_none();
        let still = look.config.motion == Motion::Off;
        let nothing_yet = cursor.point.line.0 == 0 && cursor.point.column.0 == 0 && offset == 0;
        if loading && nothing_yet && !session.greeting.is_empty() {
            cursor_shape = CursorShape::Hidden;
            let on = (session.started.elapsed().as_secs_f32() / 0.25).min(1.0);
            // The name in the very place where the shell will print it, with a
            // light that goes over it.
            let wave = (time as f32 * 0.8).fract() * 90.0 - 20.0;
            for (row, line) in session.greeting.iter().take(greeting::TALL).enumerate() {
                for (column, (c, color)) in line.iter().enumerate() {
                    let away = (column as f32 + (5 - row) as f32 - wave).abs() / 13.0;
                    let glow = if still { 1.0 } else { 0.42 + 0.58 * (1.0 - away).max(0.0) };
                    // Mixed, not see-through: where strokes meet, two layers would show.
                    let color = mix(theme.glass(), *color, glow * on);
                    boxdraw::draw(&painter, *c, cell_rect(area, cell, column, row, 1), color, cell.pixel);
                }
            }
            let wide = greeting::WIDE as f32 * cell.size.x;
            let name_height = greeting::TALL as f32 * cell.size.y;
            // A line that fills up as if it knew how long it takes. It never
            // quite gets there, because nobody knows.
            let line = Rect::from_min_size(area.min + vec2(0.0, name_height + 22.0), vec2(wide, 2.0));
            let part = 1.0 - (-session.started.elapsed().as_secs_f32() / 1.6).exp();
            painter.rect_filled(line, 1.0, fade(theme.text, 0.1 * on));
            painter.rect_filled(line.with_max_x(line.left() + line.width() * part), 1.0, fade(theme.accent, on));
            let words = format!("Starting {}", look.shell);
            painter.text(line.left_bottom() + vec2(0.0, 12.0), Align2::LEFT_TOP, words, label(14.0), fade(theme.muted, on));
        }
        if loading {
            ui.ctx().request_repaint();
        }

        let cursor_color = content.colors[256 + 2].map_or(theme.accent, from_rgb);

        // The welcome is drawn in the interface's own font.
        let greeted = greeted_rows(&term, session, cursor.point, selection.is_some());
        for (row, (words, big)) in &greeted {
            let left = cell_rect(area, cell, 0, *row, 1).left_center();
            let (font, ink) =
                if *big { (light(cell.font_size * 1.75), theme.text) } else { (label(cell.font_size), theme.muted) };
            // The large line stands a little higher, away from the small one.
            let up = if *big { cell.size.y * 0.16 } else { 0.0 };
            painter.text(left - vec2(0.0, up), Align2::LEFT_CENTER, words, font, ink);
        }
        // Cards come under the text, but where they go only shows while reading it.
        let under = ui.painter().with_clip_rect(whole);
        let cards = under.add(Shape::Noop);
        let mut owners: Vec<Option<u32>> = vec![None; term.screen_lines()];
        let mut ends = vec![0; term.screen_lines()];
        let wants_cards = look.config.cards && !term.mode().contains(TermMode::ALT_SCREEN);

        let mut runs: Vec<Run> = Vec::new();
        let mut open: Option<Run> = None;
        for item in content.display_iter {
            let flags = item.cell.flags;
            if flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
                continue;
            }
            let row = (item.point.line.0 + offset) as usize;
            let column = item.point.column.0;
            let width = if flags.contains(Flags::WIDE_CHAR) { 2 } else { 1 };
            let rect = cell_rect(area, cell, column, row, width);

            if wants_cards && owners[row].is_none() {
                owners[row] = item.cell.hyperlink().and_then(|link| command_of(link.uri()));
            }
            if item.cell.c != ' ' {
                ends[row] = column + width;
            }
            if greeted.contains_key(&row) {
                continue;
            }

            let mut color = theme.resolve(item.cell.fg, content.colors);
            let mut background = theme.resolve(item.cell.bg, content.colors);
            if flags.contains(Flags::DIM) {
                color = theme.dim(color);
            }
            if flags.contains(Flags::INVERSE) {
                std::mem::swap(&mut color, &mut background);
            }
            if selection.is_some_and(|range| range.contains(item.point)) {
                background = theme.selection;
            }
            if let Some(found) = matches.iter().find(|m| m.contains(&item.point)) {
                (color, background) = if current.as_ref() == Some(found) {
                    (theme.on_accent, theme.accent)
                } else {
                    (theme.background, theme.warn)
                };
            }
            if item.point == cursor.point && cursor_shape == CursorShape::Block {
                (color, background) = (theme.background, cursor_color);
            }
            if background != theme.background {
                painter.rect_filled(rect, 0, background);
            }

            let c = item.cell.c;
            let blank = c == ' ' || c == '\t' || flags.contains(Flags::HIDDEN);
            let lined = flags.intersects(Flags::ALL_UNDERLINES | Flags::STRIKEOUT);
            if lined {
                let stroke = Stroke::new(cell.pixel.max(cell.font_size / 14.0), color);
                if flags.intersects(Flags::ALL_UNDERLINES) {
                    painter.hline(rect.x_range(), rect.bottom() - 2.0 * cell.pixel, stroke);
                }
                if flags.contains(Flags::STRIKEOUT) {
                    painter.hline(rect.x_range(), rect.center().y, stroke);
                }
            }
            if !blank && boxdraw::draw(&painter, c, rect, color, cell.pixel) {
                continue;
            }

            // Plain characters all have the font's width, so neighbours can be
            // drawn together. Anything unusual is placed on its own, so that a
            // glyph of odd width can't push the rest of the line sideways.
            let plain = c.is_ascii() && item.cell.zerowidth().is_none();
            let style = flags & (Flags::BOLD | Flags::ITALIC);
            if let Some(run) = &mut open
                && plain
                && run.row == row
                && run.column + run.text.len() == column
                && run.text.is_ascii()
                && (blank || (run.color == color && run.flags == style))
            {
                run.text.push(if blank { ' ' } else { c });
                continue;
            }
            runs.extend(open.take());
            if blank {
                continue;
            }
            let mut text = String::from(c);
            text.extend(item.cell.zerowidth().into_iter().flatten());
            open = Some(Run { row, column, text, color, flags: style });
        }
        runs.extend(open.take());

        // The line with the cursor belongs to what is running, even while empty.
        if let (Some(run), Some(owner)) = (&session.running, owners.get_mut((cursor.point.line.0 + offset) as usize)) {
            owner.get_or_insert(run.number);
        }
        // Does the topmost command start further up?
        let above = Line(-offset - 1);
        let from_above = (above >= term.topmost_line())
            .then(|| (0..term.columns()).find_map(|column| term.grid()[Point::new(above, Column(column))].hyperlink()))
            .flatten()
            .and_then(|link| command_of(link.uri()));
        // The grid has been read. Let the background thread carry on.
        drop(term);
        if wants_cards {
            let place = Place { area, whole, cell, owners: &owners, ends: &ends, from_above };
            under.set(cards, paint_cards(ui, &place, session, look));
        }

        for run in runs {
            paint_run(&painter, area, cell, run);
        }

        let row = cursor.point.line.0 + offset;
        if row >= 0 {
            let rect = cell_rect(area, cell, cursor.point.column.0, row as usize, 1);
            if rect.bottom() <= area.bottom() + 1.0 {
                paint_cursor(&painter, rect, cursor_shape, cursor_color);
                // Tells Windows where to put its pop-up for typing in scripts
                // such as Telugu or Japanese.
                ui.output_mut(|output| {
                    if !focused {
                        return;
                    }
                    output.ime = Some(eframe::egui::output::IMEOutput {
                        purpose: eframe::egui::IMEPurpose::Terminal,
                        rect: area,
                        cursor_rect: rect,
                        should_interrupt_composition: false,
                    });
                });
            }
        }
    }
}

/// The rows that hold the welcome, with its words and whether it is the large
/// line. Not while you select text, so that you see what you get.
fn greeted_rows(term: &Term<Listener>, session: &Session, cursor: Point, selecting: bool) -> HashMap<usize, (String, bool)> {
    let mut rows = HashMap::new();
    if selecting || session.greeting.is_empty() || term.mode().contains(TermMode::ALT_SCREEN) {
        return rows;
    }
    let offset = term.grid().display_offset() as i32;
    let wanted: Vec<(String, bool)> = session.greeting[greeting::WELCOME..]
        .iter()
        .enumerate()
        .map(|(i, line)| (line.iter().map(|(c, _)| c).collect(), i == 0))
        .collect();
    for row in 0..term.screen_lines() {
        let line = Line(row as i32 - offset);
        let cells = &term.grid()[line];
        for (words, big) in &wanted {
            let long = words.chars().count();
            let same = line != cursor.line
                && long < term.columns()
                && words.chars().enumerate().all(|(column, c)| cells[Column(column)].c == c)
                && cells[Column(long)].c == ' ';
            if same {
                rows.insert(row, (words.clone(), *big));
            }
        }
    }
    rows
}

/// What it takes to put cards around commands.
struct Place<'a> {
    area: Rect,
    whole: Rect,
    cell: Cell,
    /// The command each row belongs to, and where its text ends.
    owners: &'a [Option<u32>],
    ends: &'a [usize],
    /// The command that the line above the topmost row belongs to.
    from_above: Option<u32>,
}

/// A card for each command that needs one: it still runs after a while, took
/// long, or failed. All others stay plain text.
fn paint_cards(ui: &Ui, place: &Place, session: &Session, look: &Look) -> Shape {
    let theme = look.theme;
    let mut shapes = Vec::new();
    let mut numbers: Vec<u32> = place.owners.iter().flatten().copied().collect();
    numbers.dedup();
    let painter = ui.painter().with_clip_rect(place.whole);
    for number in numbers {
        let running = session.running.as_ref().filter(|run| run.number == number);
        let (words, color, age) = if let Some(run) = running {
            let since = run.since.elapsed();
            if since < LONG || !is_job(&run.command) {
                continue;
            }
            (clock_words(since), theme.accent, since - LONG)
        } else if let Some(end) = session.outcomes.get(&number) {
            let took = duration_words(end.took);
            match end.code {
                None | Some(0) => (took, theme.muted, end.at.elapsed()),
                Some(1) => ("failed".to_owned(), theme.bad, end.at.elapsed()),
                Some(code) => (format!("failed, exit {code}"), theme.bad, end.at.elapsed()),
            }
        } else {
            continue;
        };
        let bad = color == theme.bad;
        let on = if look.config.motion == Motion::Off { 1.0 } else { (age.as_secs_f32() / 0.25).min(1.0) };
        if on < 1.0 {
            ui.ctx().request_repaint();
        }
        let first = place.owners.iter().position(|owner| *owner == Some(number)).unwrap_or(0);
        let last = place.owners.iter().rposition(|owner| *owner == Some(number)).unwrap_or(first);
        let cell = place.cell.size;
        let side = (place.area.left() - place.whole.left() - 8.0).clamp(2.0, 18.0);
        let mut rect = Rect::from_min_max(
            pos2(place.area.left() - side, place.area.top() + first as f32 * cell.y - 8.0),
            pos2(place.area.right() + side, place.area.top() + (last + 1) as f32 * cell.y + 8.0),
        );
        // Without an empty line between them, neighbours share the edge.
        let taken = |row: usize| place.owners.get(row).is_some_and(|owner| owner.is_some());
        if first > 0 && taken(first - 1) {
            rect.min.y += 8.0;
        }
        if taken(last + 1) {
            rect.max.y -= 8.0;
        }
        if first == 0 && place.from_above == Some(number) {
            // It goes on above the edge.
            rect.min.y -= 60.0;
        }
        let round = 14.0_f32.min(rect.height() / 2.0);
        let ink = if bad { theme.bad } else { theme.text };
        shapes.push(Shape::rect_filled(rect, round, fade(ink, if bad { 0.075 } else { 0.045 } * on)));
        let edge = Stroke::new(place.cell.pixel, fade(ink, if bad { 0.2 } else { 0.09 } * on));
        shapes.push(Shape::rect_stroke(rect, round, edge, StrokeKind::Inside));
        // How it is going, at the right end of its first line.
        let galley = painter.layout_no_wrap(words, label(13.0), color);
        let at = pos2(place.area.right() - galley.size().x, place.area.top() + (first as f32 + 0.5) * cell.y);
        let free = place.area.left() + (place.ends[first] as f32 + 3.0) * cell.x;
        if at.x - 16.0 > free {
            let pulse = if running.is_some() { 0.6 + 0.4 * (ui.input(|input| input.time) as f32 * 4.0).sin() } else { 1.0 };
            shapes.push(Shape::circle_filled(at - vec2(11.0, 0.0), 3.0, fade(color, pulse * on)));
            shapes.push(Shape::galley_with_override_text_color(at - vec2(0.0, galley.size().y / 2.0), galley, fade(color, on)));
        }
        // How far it is, if it says so.
        if let (true, Some(percent)) = (running.is_some(), session.progress) {
            let line =
                Rect::from_min_max(pos2(rect.left() + round, rect.bottom() - 2.0), pos2(rect.right() - round, rect.bottom()));
            shapes.push(Shape::rect_filled(line, 1.0, fade(theme.text, 0.1)));
            let done = line.with_max_x(line.left() + line.width() * percent as f32 / 100.0);
            shapes.push(Shape::rect_filled(done, 1.0, theme.accent));
        }
    }
    let clip = place.whole;
    Shape::Vec(shapes.into_iter().filter(|shape| shape.visual_bounding_rect().intersects(clip)).collect())
}

fn paint_run(painter: &Painter, area: Rect, cell: Cell, run: Run) {
    let mut format = TextFormat {
        font_id: FontId::monospace(cell.font_size),
        color: run.color,
        extra_letter_spacing: cell.letter_spacing,
        italics: run.flags.contains(Flags::ITALIC),
        ..TextFormat::default()
    };
    let bold = run.flags.contains(Flags::BOLD);
    if bold {
        format.coords = VariationCoords::new([(b"wght", 700.0)]);
    }
    let mut job = LayoutJob::single_section(run.text, format);
    job.wrap.max_width = f32::INFINITY;
    let galley = painter.layout_job(job);
    let corner = cell_rect(area, cell, run.column, run.row, 1).min + vec2(0.0, cell.text_top);
    if bold && cell.single_weight {
        // The pixel font has one weight. Drawing it twice, a pixel apart, is how
        // old terminals made bold.
        painter.galley(corner + vec2(cell.pixel, 0.0), galley.clone(), run.color);
    }
    painter.galley(corner, galley, run.color);
}

/// Matches in the part of the output that is on screen.
fn visible_matches(term: &Term<Listener>, regex: &mut RegexSearch) -> Vec<Match> {
    let top = -(term.grid().display_offset() as i32);
    let start = Point::new(Line(top), Column(0));
    let end = Point::new(Line(top + term.screen_lines() as i32 - 1), term.last_column());
    // A match may begin above the screen, on a line that wraps into it.
    let start = term.line_search_left(start);
    RegexIter::new(start, end, Direction::Right, term, regex).take(2000).collect()
}

/// Jumps to the next match, and scrolls it into view.
pub fn find_next(session: &Session, search: &mut Search, up: bool) {
    let mut term = session.term.lock();
    let bottom = Point::new(term.bottommost_line(), term.last_column());
    let (direction, side) = if up { (Direction::Left, Side::Left) } else { (Direction::Right, Side::Right) };
    let origin = match (&search.current, up) {
        (Some(found), true) => found.start().sub(&*term, alacritty_terminal::index::Boundary::None, 1),
        (Some(found), false) => found.end().add(&*term, alacritty_terminal::index::Boundary::None, 1),
        (None, _) => bottom,
    };
    search.current = term.search_next(&mut search.regex, origin, direction, side, None);
    if let Some(found) = &search.current {
        term.scroll_to_point(*found.start());
    }
}

/// A search for exactly these words. Capital letters only matter if you type one.
pub fn search_for(words: &str) -> Option<Search> {
    if words.is_empty() {
        return None;
    }
    let mut escaped = String::new();
    for c in words.chars() {
        if r"\.+*?()|[]{}^$#&-~".contains(c) {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    Some(Search { regex: RegexSearch::new(&escaped).ok()?, current: None })
}

fn paint_cursor(painter: &Painter, rect: Rect, shape: CursorShape, color: Color32) {
    match shape {
        CursorShape::Beam => {
            painter.rect_filled(rect.with_max_x(rect.left() + 2.0), 0.0, color);
        }
        CursorShape::Underline => {
            painter.rect_filled(rect.with_min_y(rect.bottom() - 2.0), 0.0, color);
        }
        CursorShape::HollowBlock => {
            painter.rect_stroke(rect, 0, Stroke::new(1.0, color), StrokeKind::Inside);
        }
        // The full block is painted as the cell's background.
        CursorShape::Block | CursorShape::Hidden => {}
    }
}

/// Sends typed text, and jumps back to the newest line so you can see it.
pub fn type_into(session: &Session, bytes: Vec<u8>) {
    let mut term = session.term.lock();
    term.scroll_display(Scroll::Bottom);
    term.selection = None;
    drop(term);
    session.send(bytes);
}

fn grid_size(session: &Session) -> (usize, usize) {
    let term = session.term.lock();
    (term.columns(), term.screen_lines())
}

fn cell_rect(area: Rect, cell: Cell, column: usize, row: usize, width: usize) -> Rect {
    let min = area.min + vec2(column as f32 * cell.size.x, row as f32 * cell.size.y);
    Rect::from_min_size(min, vec2(cell.size.x * width as f32, cell.size.y))
}

/// The column and row under a point on screen, kept inside the grid.
fn cell_at(at: Pos2, area: Rect, cell: Cell, columns: usize, rows: usize) -> (usize, usize) {
    let inside = pos2(at.x.max(area.left()), at.y.max(area.top())) - area.min;
    let column = (inside.x / cell.size.x) as usize;
    let row = (inside.y / cell.size.y) as usize;
    (column.min(columns - 1), row.min(rows - 1))
}
