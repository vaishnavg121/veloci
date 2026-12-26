//! The dashboard drops from the top edge: the time, Milo up close, how this
//! session went, how busy the computer is, and your latest commands.

use std::time::{Duration, Instant};

use eframe::egui::{Align2, Rect, Ui, pos2, vec2};
use sysinfo::System;

use super::pixel::{Kit, heading};
use super::window::{Layout, dinosaur};
use crate::app::{App, duration_words};
use crate::config::Motion;
use crate::milo::sprite::{HEIGHT, STILL, WIDTH};
use crate::platform;
use crate::theme::fade;

/// Processor and memory use, read once a second while the dashboard is open.
#[derive(Default)]
pub struct Gauges {
    system: Option<System>,

    read: Option<Instant>,
}

impl Gauges {
    /// Each with a name, how full it is from 0 to 1, and words.
    fn read(&mut self) -> Vec<(&'static str, f32, String)> {
        if self.system.is_none() {
            self.system = System::new().ok();
        }
        // Windows may refuse to tell. Then there is nothing to show.
        let Some(system) = &mut self.system else { return Vec::new() };
        if self.read.is_none_or(|at| at.elapsed() > Duration::from_secs(1)) {
            system.refresh_cpu_usage();
            system.refresh_memory();
            self.read = Some(Instant::now());
        }
        let processor = system.global_cpu_usage() / 100.0;
        let (used, total) = (system.used_memory() as f32, system.total_memory().max(1) as f32);
        const GB: f32 = 1024.0 * 1024.0 * 1024.0;
        vec![
            ("Processor", processor, format!("{:.0}%", processor * 100.0)),
            ("Memory", used / total, format!("{:.1} of {:.0} GB", used / GB, total / GB)),
        ]
    }
}

impl App {
    pub fn show_dashboard(&mut self, ui: &Ui, layout: &Layout, come: f32) {
        let theme = self.theme.clone();
        let kit = Kit::new(ui, &theme);
        let size = vec2(820.0_f32.min(layout.window.width() - 24.0), 318.0);
        let top = layout.hole.top() + 8.0 - (1.0 - come) * (size.y + 60.0);
        let rect = Rect::from_min_size(pos2(layout.window.center().x - size.x / 2.0, top), size);
        kit.hit(rect, "dashboard");
        self.sheet(ui, layout, rect);
        let inner = rect.shrink(14.0);
        let card = |x: f32, width: f32| Rect::from_min_size(pos2(inner.left() + x, inner.top()), vec2(width, inner.height()));
        let roomy = inner.width() > 700.0;

        // The time, and Milo.
        let left = card(0.0, 220.0);
        kit.pen.fill(left, 5, fade(theme.text, 0.06));
        let clock = platform::now();
        kit.pen.text(
            left.center_top() + vec2(0.0, 10.0),
            Align2::CENTER_TOP,
            format!("{:02}:{:02}", clock.hour, clock.minute),
            kit.font(51.0),
            theme.accent,
        );
        kit.pen.text(left.center_top() + vec2(0.0, 74.0), Align2::CENTER_TOP, clock.date, kit.font(12.0), theme.muted);
        let px = super::pixel::art_pixel(kit.scale, 5.0);
        let act = self.milo.act(self.around(), self.now);
        let frame =
            if self.config.motion == Motion::Off { STILL } else { ((self.now - self.started).as_millis() / 110) as usize };
        let corner = pos2(left.center().x - WIDTH as f32 * px / 2.0, left.bottom() - (HEIGHT as f32 + 2.0) * px);
        let ground = Rect::from_min_max(
            pos2(left.left() + 14.0, left.bottom() - 3.0 * px),
            pos2(left.right() - 14.0, left.bottom() - 2.0 * px),
        );
        kit.pen.fill(ground, 0, theme.milo.shade);
        dinosaur(ui.painter(), corner, px, act, frame, false, &theme);
        if kit.hit(Rect::from_min_max(corner, left.max), "big milo").clicked() {
            self.milo.pet(self.now);
        }

        // This session, and the computer.
        let middle = card(232.0, if roomy { 240.0 } else { inner.width() - 232.0 });
        kit.pen.fill(middle, 5, fade(theme.text, 0.06));
        let at = |y: f32| middle.min + vec2(16.0, y);
        kit.pen.text(at(12.0), Align2::LEFT_TOP, "This session", heading(18.0), theme.text);
        let longest = self.stats.longest.as_ref().map_or_else(|| "none yet".to_owned(), |done| duration_words(done.took));
        let rows = [
            ("Commands", self.stats.ran.to_string(), theme.text),
            ("Worked", self.stats.worked.to_string(), theme.good),
            ("Failed", self.stats.failed.to_string(), if self.stats.failed > 0 { theme.bad } else { theme.text }),
            ("Longest", longest, theme.text),
        ];
        for (i, (name, value, color)) in rows.into_iter().enumerate() {
            let y = 48.0 + i as f32 * 25.0;
            kit.pen.text(at(y), Align2::LEFT_TOP, name, kit.font(12.0), theme.muted);
            kit.pen.text(pos2(middle.right() - 16.0, middle.top() + y), Align2::RIGHT_TOP, value, kit.font(12.0), color);
        }
        for (i, (name, full, words)) in self.gauges.read().into_iter().enumerate() {
            let y = 168.0 + i as f32 * 54.0;
            kit.pen.text(at(y), Align2::LEFT_TOP, name, kit.font(12.0), theme.muted);
            kit.pen.text(pos2(middle.right() - 16.0, middle.top() + y), Align2::RIGHT_TOP, words, kit.font(12.0), theme.text);
            let line = Rect::from_min_size(at(y + 22.0), vec2(middle.width() - 32.0, 12.0));
            let blocks = (line.width() / (4.0 * kit.pen.px)) as usize;
            for block in 0..blocks {
                let on = (block as f32) < full * blocks as f32;
                let spot = Rect::from_min_size(
                    line.min + vec2(block as f32 * 4.0 * kit.pen.px, 0.0),
                    vec2(3.0 * kit.pen.px, line.height()),
                );
                let color = if full > 0.85 { theme.warn } else { theme.accent };
                kit.pen.fill(spot, 0, if on { color } else { theme.raised });
            }
        }

        if roomy {
            self.latest_commands(&kit, card(484.0, inner.width() - 484.0));
        }
        ui.ctx().request_repaint_after(Duration::from_millis(500));
    }

    fn latest_commands(&mut self, kit: &Kit, card: Rect) {
        let theme = kit.theme;
        kit.pen.fill(card, 5, fade(theme.text, 0.06));
        kit.pen.text(card.min + vec2(16.0, 12.0), Align2::LEFT_TOP, "Latest commands", heading(18.0), theme.text);
        if self.recent.is_empty() {
            let words = "Commands you run show up here.\nClick one to type it again.";
            kit.pen.text(card.min + vec2(16.0, 48.0), Align2::LEFT_TOP, words, kit.font(12.0), theme.muted);
            return;
        }
        let mut chosen = None;
        for (i, done) in self.recent.iter().take(8).enumerate() {
            let row = Rect::from_min_size(card.min + vec2(6.0, 42.0 + i as f32 * 29.0), vec2(card.width() - 12.0, 28.0));
            let response = kit.hit(row, ("latest", i));
            kit.pen.fill(row, 3, fade(theme.text, 0.09 * kit.ease(("latest hover", i), response.hovered())));
            let color = match done.code {
                _ if done.stopped => theme.warn,
                Some(0) => theme.good,
                Some(_) => theme.bad,
                None => theme.muted,
            };
            kit.pen.fill(Rect::from_center_size(row.left_center() + vec2(13.0, 0.0), vec2(6.0, 6.0)), 0, color);
            let time = kit.pen.text(
                row.right_center() - vec2(8.0, 0.0),
                Align2::RIGHT_CENTER,
                duration_words(done.took),
                kit.font(11.0),
                theme.muted,
            );
            kit.pen.text_within(
                row.left_center() + vec2(24.0, 0.0),
                time.left() - row.left() - 34.0,
                &done.command,
                kit.font(12.0),
                theme.text,
            );
            if response.clicked() {
                chosen = Some(done.command.clone());
            }
        }
        if let Some(command) = chosen {
            self.dismiss();
            // Only typed. You still press Enter yourself.
            self.paste_text(&command);
        }
    }
}
