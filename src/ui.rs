use chrono::Datelike;
use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::widgets::{Block, BorderType, Paragraph};

use crate::app::App;
use crate::calendar::{MILESTONE_ORDER, MONTHS, SEASONS, Season, Year};
use crate::theme;

pub const MIN_WIDTH: u16 = 64;
pub const MIN_HEIGHT: u16 = 26;

const QUOTES: &[&str] = &[
    "Every day is a step forward.",
    "Small days make long years.",
    "The year turns, and so do we.",
    "One cell at a time.",
    "Seasons change; keep going.",
    "What you do today fills the grid.",
    "Time is the one thing everyone spends.",
];

pub fn draw(f: &mut Frame, app: &mut App) {
    let area = f.area();
    f.render_widget(Block::new().style(Style::new().bg(theme::BG)), area);

    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        let msg = format!(
            "year needs at least {MIN_WIDTH}×{MIN_HEIGHT} — this terminal is {}×{}",
            area.width, area.height
        );
        f.render_widget(
            Paragraph::new(msg)
                .style(Style::new().fg(theme::MUTED))
                .alignment(Alignment::Center),
            centered_row(area),
        );
        return;
    }

    let rows = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1), // header
        Constraint::Length(1),
        Constraint::Min(10), // panel
        Constraint::Length(1),
        Constraint::Length(1), // footer
    ])
    .split(area);

    header(f, rows[1], app);
    panel(f, rows[3], app);
    footer(f, rows[5], app);
}

fn centered_row(area: Rect) -> Rect {
    Rect {
        y: area.y + area.height / 2,
        height: 1,
        ..area
    }
}

// ---------------------------------------------------------------- header

fn header(f: &mut Frame, area: Rect, app: &App) {
    let year = &app.year;
    let title = format!("Year {}", year.year);
    let counts = format!(
        "{} / {} days ({:.1}%)",
        year.elapsed,
        year.days,
        year.ratio() * 100.0
    );
    let right = match year.remaining() {
        0 => "complete".to_string(),
        1 => "1 day left".to_string(),
        n => format!("{n} days left"),
    };

    let x0 = area.x + 2;
    let x1 = area.x + area.width.saturating_sub(2);
    let y = area.y;
    let buf = f.buffer_mut();

    buf.set_string(x0, y, &title, Style::new().fg(theme::TEXT).bold());
    let mut x = x0 + width_of(&title) + 3;
    buf.set_string(x, y, &counts, Style::new().fg(theme::MUTED));
    x += width_of(&counts) + 3;

    let right_x = x1.saturating_sub(width_of(&right));
    let bar_color = if year.is_current {
        theme::label(Season::from_month(year.today.month()))
    } else {
        theme::GREEN
    };
    let avail = right_x.saturating_sub(x + 2);
    if avail > 4 {
        let width = avail.min(64);
        bar(
            buf,
            x + (avail - width) / 2,
            y,
            width,
            year.ratio(),
            bar_color,
        );
    }
    let right_style = if year.remaining() == 0 {
        Style::new().fg(theme::GREEN)
    } else {
        Style::new().fg(theme::ACCENT)
    };
    buf.set_string(right_x, y, &right, right_style);
}

fn bar(buf: &mut Buffer, x: u16, y: u16, width: u16, ratio: f64, color: Color) {
    if width < 3 {
        return;
    }
    let inner = width - 2;
    let filled = (ratio * inner as f64).round() as u16;
    put(buf, x, y, '[', theme::DIM, theme::BG);
    for i in 0..inner {
        let (glyph, c) = if i < filled {
            ('█', color)
        } else {
            ('░', theme::DIM)
        };
        put(buf, x + 1 + i, y, glyph, c, theme::BG);
    }
    put(buf, x + 1 + inner, y, ']', theme::DIM, theme::BG);
}

// ---------------------------------------------------------------- panel

/// Where every cell of the grid lands on screen.
struct Geom {
    x0: u16,
    y0: u16,
    cw: u16,
    gx: u16,
    ch: u16,
    gy: u16,
    cols: u16,
}

impl Geom {
    fn x(&self, col: u16) -> u16 {
        self.x0 + col * (self.cw + self.gx)
    }
    fn y(&self, row: u16) -> u16 {
        self.y0 + row * (self.ch + self.gy)
    }
    fn width(&self) -> u16 {
        self.cols * (self.cw + self.gx) - self.gx
    }
    fn height(&self) -> u16 {
        7 * (self.ch + self.gy) - self.gy
    }
    /// Inclusive screen span of a column range.
    fn span(&self, c0: u16, c1: u16) -> (u16, u16) {
        (self.x(c0), self.x(c1) + self.cw - 1)
    }
}

fn panel(f: &mut Frame, area: Rect, app: &mut App) {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(theme::BORDER));
    let bounds = block.inner(area);
    f.render_widget(block, area);

    let inner = Rect {
        x: bounds.x + 1,
        y: bounds.y + 1,
        width: bounds.width.saturating_sub(2),
        height: bounds.height.saturating_sub(2),
    };

    let cols = app.year.cols as u16;
    if inner.width < cols || inner.height < 17 {
        return;
    }

    // Give up the decoration line, then the breathing room, before the grid.
    let stats_h = 6u16;
    let mut head_h = 4u16;
    let mut gap = 1u16;
    let mut grid_h = inner.height.saturating_sub(head_h + gap + 1 + stats_h);
    if grid_h < 7 {
        head_h = 3;
        grid_h = inner.height.saturating_sub(head_h + gap + 1 + stats_h);
    }
    if grid_h < 7 {
        gap = 0;
        grid_h = inner.height.saturating_sub(head_h + gap + 1 + stats_h);
    }
    if grid_h < 7 {
        return;
    }

    let (cw, gx) = if inner.width >= cols * 4 {
        (3, 1)
    } else if inner.width >= cols * 3 {
        (2, 1)
    } else if inner.width >= cols * 2 {
        (1, 1)
    } else {
        (1, 0)
    };
    let (ch, gy) = if grid_h >= 20 {
        (2, 1)
    } else if grid_h >= 14 {
        (2, 0)
    } else if grid_h >= 13 {
        (1, 1)
    } else {
        (1, 0)
    };

    // Centre the grid and its ground line in whatever vertical slack is left.
    let grid_w = cols * (cw + gx) - gx;
    let used_h = 7 * (ch + gy) - gy + 1;
    let slack = (grid_h + 1).saturating_sub(used_h);
    let geom = Geom {
        x0: inner.x + (inner.width - grid_w) / 2,
        y0: inner.y + head_h + gap + slack / 2,
        cw,
        gx,
        ch,
        gy,
        cols,
    };

    // Particles live in grid space, so they need the geometry to exist first.
    if app.step || app.field.particles.is_empty() {
        let target = ((grid_w as usize * geom.height() as usize) / 90).clamp(8, 90);
        let App { year, field, .. } = &mut *app;
        let filled = year.filled_cols();
        field.step(filled, 7, target, &|c| year.season_of_col(c));
    }

    let frame = app.frame;
    let animating = app.animating();
    let buf = f.buffer_mut();

    seasons(buf, &app.year, &geom, inner, head_h, frame);
    months(buf, &app.year, &geom, inner.y + head_h - 1);
    cells(buf, &app.year, &geom, frame, animating);
    ground(buf, &app.year, &geom);
    particles(buf, app, &geom);

    let stats_area = Rect {
        x: inner.x,
        y: inner.y + inner.height - stats_h,
        width: inner.width,
        height: stats_h,
    };
    stats(buf, &app.year, stats_area);
}

fn cells(buf: &mut Buffer, year: &Year, g: &Geom, frame: u64, animating: bool) {
    for ordinal in 1..=year.days {
        let (col, row) = year.pos(ordinal);
        let color = if ordinal <= year.elapsed {
            let season = Season::from_month(year.date(ordinal).month());
            theme::cell(season, year.season_phase(ordinal), jitter(ordinal))
        } else {
            theme::FUTURE
        };
        block(buf, g.x(col as u16), g.y(row as u16), g.cw, g.ch, color);
    }

    if !year.is_current {
        return;
    }
    // Today pulses so you can find yourself in the grid.
    let ordinal = year.today.ordinal();
    let (col, row) = year.pos(ordinal);
    let season = Season::from_month(year.today.month());
    let pulse = if animating {
        18.0 + 16.0 * (frame as f32 * 0.22).sin()
    } else {
        26.0
    };
    let color = theme::cell(season, year.season_phase(ordinal), pulse as i16);
    let (x, y) = (g.x(col as u16), g.y(row as u16));
    block(buf, x, y, g.cw, g.ch, color);
    if g.cw >= 2 {
        put(buf, x + g.cw / 2, y + g.ch / 2, '◆', theme::TEXT, color);
    }
}

fn ground(buf: &mut Buffer, year: &Year, g: &Geom) {
    let filled = year.filled_cols() as u16;
    if filled == 0 {
        return;
    }
    let y = g.y0 + g.height();
    let span = (filled * (g.cw + g.gx)).min(g.width());
    for dx in 0..span {
        let col = dx / (g.cw + g.gx);
        let (color, glyphs) = theme::ground(year.season_of_col(col as u32));
        let h = (dx as u32).wrapping_mul(2_654_435_761) ^ (col as u32).wrapping_mul(40_503);
        let glyph = glyphs[(h >> 11) as usize % glyphs.len()];
        put(buf, g.x0 + dx, y, glyph, color, theme::BG);
    }
}

fn particles(buf: &mut Buffer, app: &App, g: &Geom) {
    let (x_lo, y_lo) = (g.x0, g.y0);
    let (x_hi, y_hi) = (g.x0 + g.width(), g.y0 + g.height());
    for p in &app.field.particles {
        if !app.field.visible(p) {
            continue;
        }
        let fx = x_lo as f32 + p.x * (g.cw + g.gx) as f32;
        let fy = y_lo as f32 + p.y * (g.ch + g.gy) as f32;
        if fx < x_lo as f32 || fy < y_lo as f32 {
            continue;
        }
        let (x, y) = (fx as u16, fy as u16);
        if x >= x_hi || y >= y_hi {
            continue;
        }
        // Keep the day's colour underneath; only the glyph is ours.
        if let Some(cell) = buf.cell_mut((x, y)) {
            cell.set_char(p.glyph);
            cell.set_fg(p.color);
        }
    }
}

fn seasons(buf: &mut Buffer, year: &Year, g: &Geom, inner: Rect, head_h: u16, frame: u64) {
    let deco_y = if head_h == 4 { Some(inner.y) } else { None };
    let name_y = inner.y + head_h - 3;
    let rule_y = inner.y + head_h - 2;
    let current = year
        .is_current
        .then(|| Season::from_month(year.today.month()));

    for (i, season) in SEASONS.iter().copied().enumerate() {
        let (c0, c1) = year.season_cols(season);
        let (sx, ex) = g.span(c0 as u16, c1 as u16);
        if ex <= sx {
            continue;
        }
        let base = theme::label(season);
        let active = current == Some(season);
        let name_color = if active { base } else { shade(base, 0.62) };
        let rule_color = shade(base, if active { 0.85 } else { 0.42 });

        put(buf, sx, rule_y, '└', rule_color, theme::BG);
        for x in sx + 1..ex {
            put(buf, x, rule_y, '─', rule_color, theme::BG);
        }
        put(buf, ex, rule_y, '┘', rule_color, theme::BG);

        let label = format!("{} {} {}", season.glyph(), season.name(), season.glyph());
        let style = if active {
            Style::new().fg(name_color).bold()
        } else {
            Style::new().fg(name_color)
        };
        centered(buf, sx, ex, name_y, &label, style);

        if let Some(y) = deco_y {
            let sparkles = ['·', '✦', '✧', '⋅', '∙'];
            let width = ex - sx + 1;
            let count = (width / 10).clamp(2, 6);
            for k in 0..count {
                let x = sx + (width * (2 * k + 1)) / (2 * count);
                let idx = (k as u64 + frame / 7 + i as u64) as usize % sparkles.len();
                let bright = (k as u64 + frame / 5) % 3 == 0;
                let color = shade(base, if bright { 0.95 } else { 0.5 });
                put(buf, x, y, sparkles[idx], color, theme::BG);
            }
        }
    }
}

fn months(buf: &mut Buffer, year: &Year, g: &Geom, y: u16) {
    let current = year.is_current.then(|| year.today.month());
    for (i, name) in MONTHS.iter().enumerate() {
        let month = i as u32 + 1;
        let (c0, c1) = year.month_cols(month);
        let (sx, ex) = g.span(c0 as u16, c1 as u16);
        let style = if current == Some(month) {
            Style::new().fg(theme::TEXT).bold()
        } else {
            Style::new().fg(theme::MUTED)
        };
        centered(buf, sx, ex, y, name, style);
    }
}

// ---------------------------------------------------------------- stats

fn stats(buf: &mut Buffer, year: &Year, area: Rect) {
    let body = Rect {
        y: area.y + 1,
        height: area.height - 1,
        ..area
    };
    let cols = Layout::horizontal([Constraint::Ratio(1, 4); 4])
        .spacing(3)
        .split(body);

    for c in cols.iter().take(3) {
        let x = c.x + c.width + 1;
        for y in body.y..body.y + body.height {
            put(buf, x, y, '│', theme::DIVIDER, theme::BG);
        }
    }

    column(
        buf,
        cols[0],
        "Today",
        theme::BLUE,
        &today_lines(year, cols[0].width),
    );
    column(
        buf,
        cols[1],
        "Season",
        theme::GREEN,
        &season_lines(year, cols[1].width),
    );
    column(
        buf,
        cols[2],
        "Progress",
        theme::CYAN,
        &progress_lines(year, cols[2].width),
    );
    column(
        buf,
        cols[3],
        "Milestones",
        theme::PURPLE,
        &milestone_lines(year, cols[3].width),
    );
}

/// Prefer the roomy wording, drop to the terse one when the column is narrow.
fn fit(width: u16, long: String, short: impl FnOnce() -> String) -> String {
    if width_of(&long) <= width {
        long
    } else {
        short()
    }
}

fn column(buf: &mut Buffer, area: Rect, title: &str, color: Color, lines: &[(String, Style)]) {
    buf.set_stringn(
        area.x,
        area.y,
        title,
        area.width as usize,
        Style::new().fg(color).bold(),
    );
    for (i, (text, style)) in lines.iter().enumerate() {
        let y = area.y + 1 + i as u16;
        if y >= area.y + area.height {
            break;
        }
        buf.set_stringn(area.x, y, text, area.width as usize, *style);
    }
}

fn today_lines(year: &Year, width: u16) -> Vec<(String, Style)> {
    let today = year.today;
    vec![
        (
            fit(width, today.format("%a, %b %-d, %Y").to_string(), || {
                today.format("%b %-d, %Y").to_string()
            }),
            Style::new().fg(theme::TEXT),
        ),
        (
            format!("Week {}", today.iso_week().week()),
            Style::new().fg(theme::MUTED),
        ),
    ]
}

fn season_lines(year: &Year, width: u16) -> Vec<(String, Style)> {
    match year.season_progress() {
        Some(p) => vec![
            (
                p.season.name().to_string(),
                Style::new().fg(theme::label(p.season)).bold(),
            ),
            (
                fit(
                    width,
                    format!(
                        "{} / {} days ({:.0}%)",
                        p.elapsed,
                        p.total,
                        p.ratio() * 100.0
                    ),
                    || format!("{}/{} ({:.0}%)", p.elapsed, p.total, p.ratio() * 100.0),
                ),
                Style::new().fg(theme::MUTED),
            ),
        ],
        None if year.elapsed == 0 => vec![
            ("Not started".to_string(), Style::new().fg(theme::MUTED)),
            (
                format!("{} days ahead", year.days),
                Style::new().fg(theme::MUTED),
            ),
        ],
        None => vec![
            ("All four".to_string(), Style::new().fg(theme::TEXT)),
            (
                format!("{} days, done", year.days),
                Style::new().fg(theme::MUTED),
            ),
        ],
    }
}

fn progress_lines(year: &Year, width: u16) -> Vec<(String, Style)> {
    let pct = year.ratio() * 100.0;
    let n = year.remaining();
    let left = match n {
        0 => "0 days left".to_string(),
        1 => "1 day left".to_string(),
        n => fit(width, format!("{n} days left"), || format!("{n} left")),
    };
    vec![
        (format!("{pct:.1}%"), Style::new().fg(theme::GREEN).bold()),
        (left, Style::new().fg(theme::MUTED)),
    ]
}

fn milestone_lines(year: &Year, width: u16) -> Vec<(String, Style)> {
    MILESTONE_ORDER
        .iter()
        .copied()
        .map(|season| {
            let date = season.milestone(year.year);
            let started = year.elapsed > 0 && date.ordinal() <= year.elapsed;
            let verb = if started { "started" } else { "starts" };
            let day = date.format("%b %-d");
            let text = fit(
                width,
                format!("{} {} {} {}", season.glyph(), season.name(), verb, day),
                || {
                    fit(
                        width,
                        format!("{} {} {}", season.glyph(), season.name(), day),
                        || format!("{} {}", season.glyph(), day),
                    )
                },
            );
            let style = if started {
                Style::new().fg(theme::TEXT)
            } else {
                Style::new().fg(theme::DIM)
            };
            (text, style)
        })
        .collect()
}

// ---------------------------------------------------------------- footer

fn footer(f: &mut Frame, area: Rect, app: &App) {
    let quote = QUOTES[app.year.reference().ordinal() as usize % QUOTES.len()];
    let spark = "▁▃▂▅▇▄▂";
    let total = width_of(quote) + 1 + width_of(spark);
    if total >= area.width {
        return;
    }
    let x = area.x + (area.width - total) / 2;
    let buf = f.buffer_mut();
    buf.set_string(x, area.y, quote, Style::new().fg(theme::DIM));
    buf.set_string(
        x + width_of(quote) + 1,
        area.y,
        spark,
        Style::new().fg(shade(theme::GREEN, 0.7)),
    );

    let hint = if app.paused {
        "space resume · ←/→ year · q quit"
    } else {
        "space pause · ←/→ year · q quit"
    };
    let hint_x = area.x + area.width.saturating_sub(width_of(hint) + 2);
    if app.hints && hint_x > x + total + 2 {
        buf.set_string(
            hint_x,
            area.y,
            hint,
            Style::new().fg(shade(theme::DIM, 0.7)),
        );
    }
}

// ---------------------------------------------------------------- helpers

fn put(buf: &mut Buffer, x: u16, y: u16, glyph: char, fg: Color, bg: Color) {
    if let Some(cell) = buf.cell_mut((x, y)) {
        cell.set_char(glyph);
        cell.set_fg(fg);
        cell.set_bg(bg);
    }
}

fn block(buf: &mut Buffer, x: u16, y: u16, w: u16, h: u16, color: Color) {
    for dy in 0..h {
        for dx in 0..w {
            if let Some(cell) = buf.cell_mut((x + dx, y + dy)) {
                cell.set_char(' ');
                cell.set_bg(color);
                cell.set_fg(color);
                cell.modifier = Modifier::empty();
            }
        }
    }
}

fn centered(buf: &mut Buffer, x0: u16, x1: u16, y: u16, text: &str, style: Style) {
    let span = x1.saturating_sub(x0) + 1;
    let w = width_of(text);
    if w > span {
        return;
    }
    buf.set_stringn(x0 + (span - w) / 2, y, text, span as usize, style);
}

fn width_of(s: &str) -> u16 {
    s.chars().count() as u16
}

fn shade(color: Color, k: f32) -> Color {
    match color {
        Color::Rgb(r, g, b) => Color::Rgb(
            (r as f32 * k) as u8,
            (g as f32 * k) as u8,
            (b as f32 * k) as u8,
        ),
        other => other,
    }
}

/// Deterministic per-day noise so the seasonal ramps look woven, not flat.
fn jitter(ordinal: u32) -> i16 {
    let h = ordinal.wrapping_mul(2_654_435_761) >> 22;
    (h % 15) as i16 - 7
}
