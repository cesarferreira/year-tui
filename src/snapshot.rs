use std::fmt::Write as _;

use anyhow::Result;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier};

use crate::app::App;
use crate::ui;

/// Render one frame to an ANSI string — useful for screenshots, pipes and docs.
pub fn render(app: &mut App, size: Option<(u16, u16)>) -> Result<String> {
    let (w, h) = size.unwrap_or_else(default_size);
    let mut terminal = Terminal::new(TestBackend::new(
        w.max(ui::MIN_WIDTH),
        h.max(ui::MIN_HEIGHT),
    ))?;
    terminal.draw(|f| ui::draw(f, app))?;
    Ok(to_ansi(terminal.backend().buffer()))
}

fn default_size() -> (u16, u16) {
    ratatui::crossterm::terminal::size()
        .map(|(w, h)| (w, h.saturating_sub(1)))
        .unwrap_or((170, 40))
}

fn to_ansi(buf: &Buffer) -> String {
    let mut out = String::new();
    for y in 0..buf.area.height {
        let mut fg = Color::Reset;
        let mut bg = Color::Reset;
        let mut modifier = Modifier::empty();
        out.push_str("\x1b[0m");
        for x in 0..buf.area.width {
            let cell = &buf[(x, y)];
            if cell.modifier != modifier {
                out.push_str("\x1b[0m");
                fg = Color::Reset;
                bg = Color::Reset;
                modifier = cell.modifier;
                if modifier.contains(Modifier::BOLD) {
                    out.push_str("\x1b[1m");
                }
                if modifier.contains(Modifier::DIM) {
                    out.push_str("\x1b[2m");
                }
                if modifier.contains(Modifier::ITALIC) {
                    out.push_str("\x1b[3m");
                }
            }
            if cell.fg != fg {
                fg = cell.fg;
                push_color(&mut out, fg, true);
            }
            if cell.bg != bg {
                bg = cell.bg;
                push_color(&mut out, bg, false);
            }
            out.push_str(cell.symbol());
        }
        out.push_str("\x1b[0m\n");
    }
    out
}

fn push_color(out: &mut String, color: Color, foreground: bool) {
    let layer = if foreground { 38 } else { 48 };
    match color {
        Color::Rgb(r, g, b) => {
            let _ = write!(out, "\x1b[{layer};2;{r};{g};{b}m");
        }
        Color::Indexed(i) => {
            let _ = write!(out, "\x1b[{layer};5;{i}m");
        }
        _ => {
            let _ = write!(out, "\x1b[{}m", if foreground { 39 } else { 49 });
        }
    }
}
