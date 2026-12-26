//! Draws the grid of characters, and handles typing and the mouse over it.

use std::sync::Arc;

use alacritty_terminal::event::WindowSize;
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::CursorShape;
use eframe::egui::epaint::text::VariationCoords;
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{
    Color32, Event, FontId, ImeEvent, Key, Modifiers, MouseWheelUnit, Painter, PointerButton, Pos2,
    Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};

use crate::session::Session;
use crate::{boxdraw, input, theme};

const DEFAULT_FONT_SIZE: f32 = 14.0;
/// Extra space between rows. 1.0 packs them as tightly as the font allows.
const LINE_SPACING: f32 = 1.12;

pub struct View {
    font_size: f32,
    /// Wheel movement too small to be a whole line yet.
    wheel: f32,
    /// The mouse button and cell last reported to a program that tracks the mouse.
    held: Option<u8>,
    last_cell: (usize, usize),
    clipboard: Option<arboard::Clipboard>,
}

/// Size of one character cell, plus what's needed to centre text in it.
#[derive(Clone, Copy)]
struct Cell {
    size: Vec2,
    letter_spacing: f32,
    text_top: f32,
    pixel: f32,
}

/// Text that shares one style, so it can be drawn in one go.
struct Run {
    column: usize,
    text: String,
    color: Color32,
    flags: Flags,
}

impl View {
    pub fn new() -> Self {
        Self {
            font_size: DEFAULT_FONT_SIZE,
            wheel: 0.0,
            held: None,
            last_cell: (0, 0),
            clipboard: arboard::Clipboard::new().ok(),
        }
    }

    pub fn show(&mut self, ui: &mut Ui, area: Rect, session: &Session, focused: bool) {
        let cell = self.measure(ui);
        session.resize(self.fit(ui, area));

        // Not focusable: otherwise Tab would move focus around the window
        // instead of reaching the shell.
        let response = ui.interact(area, ui.scope_id().with("grid"), Sense::CLICK | Sense::DRAG);
        if focused {
            self.keyboard(ui, session);
        }
        self.mouse(ui, &response, area, cell, session);
        self.paint(ui, area, cell, session, focused);
    }

    /// How many columns and lines fit in `area`.
    pub fn fit(&self, ui: &Ui, area: Rect) -> WindowSize {
        let cell = self.measure(ui).size;
        WindowSize {
            num_cols: ((area.width() / cell.x) as u16).max(2),
            num_lines: ((area.height() / cell.y) as u16).max(1),
            cell_width: cell.x as u16,
            cell_height: cell.y as u16,
        }
    }

    pub fn copy_to_clipboard(&mut self, text: String) {
        if let Some(clipboard) = &mut self.clipboard {
            let _ = clipboard.set_text(text);
        }
    }

    /// Works out the cell size from the font, rounded to whole pixels so that
    /// every column and row is the same size on screen.
    fn measure(&self, ui: &Ui) -> Cell {
        let pixel = 1.0 / ui.ctx().pixels_per_point();
        let sample = ui
            .painter()
            .layout_no_wrap("M".repeat(50), self.font(), Color32::WHITE);
        let advance = sample.size().x / 50.0;
        let width = (advance / pixel).round().max(1.0) * pixel;
        let height = (sample.size().y * LINE_SPACING / pixel).round().max(1.0) * pixel;
        Cell {
            size: vec2(width, height),
            letter_spacing: width - advance,
            text_top: ((height - sample.size().y) / 2.0 / pixel).round() * pixel,
            pixel,
        }
    }

    fn font(&self) -> FontId {
        FontId::monospace(self.font_size)
    }

    // ---- Keyboard ----

    fn keyboard(&mut self, ui: &Ui, session: &Session) {
        let events = ui.input(|input| input.events.clone());
        for event in events {
            match event {
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    if self.shortcut(key, modifiers, session) {
                        continue;
                    }
                    let app_cursor = session.term.lock().mode().contains(TermMode::APP_CURSOR);
                    if let Some(bytes) = input::encode_key(key, modifiers, app_cursor) {
                        type_into(session, bytes);
                    }
                }
                Event::Text(text) => {
                    // Alt+B is sent as ESC then B.
                    let alt = ui.input(|input| input.modifiers.alt && !input.modifiers.ctrl);
                    let prefix = if alt { "\x1b" } else { "" };
                    type_into(session, format!("{prefix}{text}").into_bytes());
                }
                Event::Ime(ImeEvent::Commit(text)) => type_into(session, text.into_bytes()),
                _ => {}
            }
        }
    }

    /// Nila's own shortcuts. Returns `true` if the key was one of them.
    fn shortcut(&mut self, key: Key, mods: Modifiers, session: &Session) -> bool {
        let ctrl = mods.ctrl && !mods.alt;
        match key {
            // Ctrl+C copies if text is selected, and otherwise stops the
            // running command.
            Key::C if ctrl => self.copy(session) || mods.shift,
            Key::Copy => self.copy(session) || true,
            Key::V if ctrl => self.paste(session),
            Key::Insert if mods.shift => self.paste(session),
            Key::Paste => self.paste(session),
            Key::Plus | Key::Equals if ctrl => self.zoom(1.0),
            Key::Minus if ctrl && !mods.shift => self.zoom(-1.0),
            Key::Num0 if ctrl => {
                self.font_size = DEFAULT_FONT_SIZE;
                true
            }
            Key::PageUp if mods.shift => scroll(session, Scroll::PageUp),
            Key::PageDown if mods.shift => scroll(session, Scroll::PageDown),
            Key::Home if mods.shift && ctrl => scroll(session, Scroll::Top),
            Key::End if mods.shift && ctrl => scroll(session, Scroll::Bottom),
            _ => false,
        }
    }

    fn zoom(&mut self, change: f32) -> bool {
        self.font_size = (self.font_size + change).clamp(8.0, 40.0);
        true
    }

    /// Copies the selection. Returns `false` if nothing is selected.
    fn copy(&mut self, session: &Session) -> bool {
        let mut term = session.term.lock();
        let text = term.selection_to_string().filter(|text| !text.is_empty());
        term.selection = None;
        drop(term);
        match text {
            Some(text) => {
                self.copy_to_clipboard(text);
                true
            }
            None => false,
        }
    }

    fn paste(&mut self, session: &Session) -> bool {
        if let Some(text) = self.clipboard.as_mut().and_then(|c| c.get_text().ok()) {
            let bracketed = session
                .term
                .lock()
                .mode()
                .contains(TermMode::BRACKETED_PASTE);
            type_into(session, input::encode_paste(&text, bracketed));
        }
        true
    }

    // ---- Mouse ----

    fn mouse(&mut self, ui: &Ui, response: &Response, area: Rect, cell: Cell, session: &Session) {
        let mods = ui.input(|input| input.modifiers);
        let mode = *session.term.lock().mode();
        // Some full-screen programs ask to be told about the mouse. Holding
        // Shift overrides that, so you can still select text in them.
        let program_wants_mouse = mode.intersects(TermMode::MOUSE_MODE)
            && mode.contains(TermMode::SGR_MOUSE)
            && !mods.shift;

        if response.hovered() {
            self.wheel(ui, area, cell, session, mode, program_wants_mouse);
        }
        if program_wants_mouse {
            self.report_mouse(ui, response, area, cell, session, mode);
            return;
        }
        if response.hovered() {
            ui.set_cursor_icon(eframe::egui::CursorIcon::Text);
        }

        let Some(pointer) = response.interact_pointer_pos() else {
            return;
        };
        if response.secondary_clicked() {
            // Right-click copies the selection, or pastes if there is none.
            if !self.copy(session) {
                self.paste(session);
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
            let start = ui
                .input(|input| input.pointer.press_origin())
                .unwrap_or(pointer);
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
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(30));
            }
        }
    }

    fn wheel(
        &mut self,
        ui: &Ui,
        area: Rect,
        cell: Cell,
        session: &Session,
        mode: TermMode,
        program_wants_mouse: bool,
    ) {
        let (lines, zoom) = ui.input(|input| {
            let mut lines = 0.0;
            let mut zoom = 0.0;
            for event in &input.events {
                if let Event::MouseWheel {
                    unit,
                    delta,
                    modifiers,
                    ..
                } = event
                {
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
            self.zoom(zoom);
        }
        self.wheel += lines;
        let whole = self.wheel.trunc();
        self.wheel -= whole;
        let steps = whole as i32;
        if steps == 0 {
            return;
        }

        if program_wants_mouse {
            let pointer = ui
                .input(|input| input.pointer.hover_pos())
                .unwrap_or(area.min);
            let (columns, rows) = grid_size(session);
            let (column, row) = cell_at(pointer, area, cell, columns, rows);
            let button = if steps > 0 { 64 } else { 65 };
            let report = input::encode_mouse(button, Modifiers::NONE, false, true, column, row);
            session.send(report.repeat(steps.unsigned_abs().div_ceil(3) as usize));
        } else if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
            // Full-screen programs such as `less` have no scrollback of their
            // own here, so the wheel presses the arrow keys instead.
            let key = if steps > 0 {
                Key::ArrowUp
            } else {
                Key::ArrowDown
            };
            let app_cursor = mode.contains(TermMode::APP_CURSOR);
            if let Some(bytes) = input::encode_key(key, Modifiers::NONE, app_cursor) {
                session.send(bytes.repeat(steps.unsigned_abs() as usize));
            }
        } else {
            scroll(session, Scroll::Delta(steps));
        }
    }

    fn report_mouse(
        &mut self,
        ui: &Ui,
        response: &Response,
        area: Rect,
        cell: Cell,
        session: &Session,
        mode: TermMode,
    ) {
        let (columns, rows) = grid_size(session);
        let events = ui.input(|input| input.events.clone());
        for event in events {
            match event {
                Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers,
                } => {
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
                    session.send(input::encode_mouse(
                        code, modifiers, false, pressed, column, row,
                    ));
                }
                Event::PointerMoved(pos) => {
                    let wanted = mode.contains(TermMode::MOUSE_MOTION)
                        || mode.contains(TermMode::MOUSE_DRAG) && self.held.is_some();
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

    fn paint(&self, ui: &Ui, area: Rect, cell: Cell, session: &Session, focused: bool) {
        let painter = ui.painter().with_clip_rect(area.expand(2.0));
        let term = session.term.lock();
        let content = term.renderable_content();
        let offset = content.display_offset as i32;
        let cursor = content.cursor;
        let selection = content.selection;
        let mut cursor_shape = cursor.shape;
        if cursor_shape != CursorShape::Hidden && !focused {
            cursor_shape = CursorShape::HollowBlock;
        }

        let mut runs: Vec<(usize, Run)> = Vec::new();
        let mut current: Option<(usize, Run)> = None;
        for item in content.display_iter {
            let flags = item.cell.flags;
            if flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
                continue;
            }
            let row = (item.point.line.0 + offset) as usize;
            let column = item.point.column.0;
            let width = if flags.contains(Flags::WIDE_CHAR) {
                2
            } else {
                1
            };
            let rect = cell_rect(area, cell, column, row, width);

            let mut color = theme::resolve(item.cell.fg, content.colors);
            let mut background = theme::resolve(item.cell.bg, content.colors);
            if flags.contains(Flags::DIM) {
                color = theme::dim(color);
            }
            if flags.contains(Flags::INVERSE) {
                std::mem::swap(&mut color, &mut background);
            }
            if selection.is_some_and(|range| range.contains(item.point)) {
                background = theme::SELECTION;
            }
            if item.point == cursor.point && cursor_shape == CursorShape::Block {
                background = content.colors[256 + 2]
                    .map_or(theme::MOON, |rgb| Color32::from_rgb(rgb.r, rgb.g, rgb.b));
                color = theme::NIGHT;
            }
            if background != theme::NIGHT {
                painter.rect_filled(rect, 0, background);
            }

            let c = item.cell.c;
            let blank = c == ' ' || c == '\t' || flags.contains(Flags::HIDDEN);
            let lined = flags.intersects(Flags::ALL_UNDERLINES | Flags::STRIKEOUT);
            if lined {
                let stroke = Stroke::new(cell.pixel.max(self.font_size / 14.0), color);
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
            if let Some((run_row, run)) = &mut current
                && plain
                && *run_row == row
                && run.column + run.text.len() == column
                && run.text.is_ascii()
                && (blank || (run.color == color && run.flags == style))
            {
                run.text.push(if blank { ' ' } else { c });
                continue;
            }
            runs.extend(current.take());
            if blank {
                continue;
            }
            let mut text = String::from(c);
            text.extend(item.cell.zerowidth().into_iter().flatten());
            current = Some((
                row,
                Run {
                    column,
                    text,
                    color,
                    flags: style,
                },
            ));
        }
        runs.extend(current.take());

        // The grid has been read. Let the background thread carry on.
        drop(term);

        for (row, run) in runs {
            self.paint_run(&painter, area, cell, row, run);
        }

        let row = cursor.point.line.0 + offset;
        if row >= 0 {
            let rect = cell_rect(area, cell, cursor.point.column.0, row as usize, 1);
            if rect.bottom() <= area.bottom() + 1.0 {
                paint_cursor(&painter, rect, cursor_shape);
                // Tells Windows where to put its pop-up for typing in scripts
                // such as Telugu or Japanese.
                ui.output_mut(|output| {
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

    fn paint_run(&self, painter: &Painter, area: Rect, cell: Cell, row: usize, run: Run) {
        let mut format = TextFormat {
            font_id: self.font(),
            color: run.color,
            extra_letter_spacing: cell.letter_spacing,
            italics: run.flags.contains(Flags::ITALIC),
            ..TextFormat::default()
        };
        if run.flags.contains(Flags::BOLD) {
            format.coords = VariationCoords::new([(b"wght", 700.0)]);
        }
        let mut job = LayoutJob::single_section(run.text, format);
        job.wrap.max_width = f32::INFINITY;
        let galley: Arc<_> = painter.layout_job(job);
        let corner = cell_rect(area, cell, run.column, row, 1).min;
        painter.galley(corner + vec2(0.0, cell.text_top), galley, run.color);
    }
}

fn paint_cursor(painter: &Painter, rect: Rect, shape: CursorShape) {
    match shape {
        CursorShape::Beam => {
            painter.rect_filled(rect.with_max_x(rect.left() + 2.0), 0, theme::MOON);
        }
        CursorShape::Underline => {
            painter.rect_filled(rect.with_min_y(rect.bottom() - 2.0), 0, theme::MOON);
        }
        CursorShape::HollowBlock => {
            painter.rect_stroke(rect, 0, Stroke::new(1.0, theme::MOON), StrokeKind::Inside);
        }
        // The full block is painted as the cell's background.
        CursorShape::Block | CursorShape::Hidden => {}
    }
}

/// Sends typed text, and jumps back to the newest line so you can see it.
fn type_into(session: &Session, bytes: Vec<u8>) {
    let mut term = session.term.lock();
    term.scroll_display(Scroll::Bottom);
    term.selection = None;
    drop(term);
    session.send(bytes);
}

fn scroll(session: &Session, by: Scroll) -> bool {
    session.term.lock().scroll_display(by);
    true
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
