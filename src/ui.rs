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
pub const MIN_HEIGHT: u16 = 28;

/// Season decorations, names, the rule under them, and the month row.
const HEAD_H: u16 = 4;
/// A blank line, the column headings, and four lines of detail.
const STATS_H: u16 = 6;
/// The panel's border and the padding inside it, both axes.
const CHROME: u16 = 4;
/// Padding, header, padding above the panel; padding and footer below it.
const OUTER_H: u16 = 5;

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

    // Every day is the same size, so the panel is sized to the grid rather than
    // the grid stretched to the window. Surplus space becomes margin.
    let metrics = Metrics::fit(area.width, area.height, app.year.cols as u16);
    let panel_h = metrics.panel_h();
    let body = Rect {
        x: area.x + (area.width - metrics.panel_w()) / 2,
        // Sit a little above centre — a block pinned dead-centre reads as adrift.
        y: area.y + area.height.saturating_sub(panel_h + OUTER_H) / 3,
        width: metrics.panel_w(),
        height: panel_h + OUTER_H,
    };

    let rows = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1), // header
        Constraint::Length(1),
        Constraint::Length(panel_h),
        Constraint::Length(1),
        Constraint::Length(1), // footer
    ])
    .split(body);

    header(f, rows[1], app);
    panel(f, rows[3], app, metrics);
    footer(f, rows[5], app);
}

fn centered_row(area: Rect) -> Rect {
    Rect {
        y: area.y + area.height / 2,
        height: 1,
        ..area
    }
}

// ---------------------------------------------------------------- metrics

/// Uniform day size.
///
/// Vertical measurements are in *half lines*: the grid is rendered with
/// upper-half-block glyphs, which doubles the vertical resolution. Without that,
/// the thinnest possible horizontal gridline would be a whole character cell —
/// twice the width of the gutter between columns — and the grid would read as
/// stripes instead of squares.
#[derive(Copy, Clone)]
struct Metrics {
    cols: u16,
    /// Characters per column: the day, plus its gutter.
    pitch_x: u16,
    cell_w: u16,
    /// Half lines per row: the day, plus its gutter.
    pitch_yh: u16,
    cell_hh: u16,
}

impl Metrics {
    /// Largest uniform day that fits both axes.
    fn fit(area_w: u16, area_h: u16, cols: u16) -> Self {
        let budget = area_h.saturating_sub(OUTER_H + CHROME + HEAD_H + 1 + 1 + STATS_H);
        let mut pitch_x = ((area_w.saturating_sub(CHROME)) / cols).clamp(1, 4);
        loop {
            let m = Self::new(pitch_x, cols);
            if pitch_x == 1 || m.lines() <= budget {
                return m;
            }
            pitch_x -= 1;
        }
    }

    fn new(pitch_x: u16, cols: u16) -> Self {
        // Below two characters per column there's nothing left for a gutter.
        let cell_w = if pitch_x == 1 { 1 } else { pitch_x - 1 };
        // A character is about twice as tall as it is wide, so a half line is
        // about as tall as a character is wide: square days want cell_hh == cell_w.
        let cell_hh = cell_w;
        Self {
            cols,
            pitch_x,
            cell_w,
            pitch_yh: cell_hh + 1,
            cell_hh,
        }
    }

    fn grid_w(&self) -> u16 {
        self.cols * self.pitch_x - (self.pitch_x - self.cell_w)
    }

    fn half_rows(&self) -> u16 {
        7 * self.pitch_yh
    }

    fn lines(&self) -> u16 {
        self.half_rows().div_ceil(2)
    }

    fn panel_w(&self) -> u16 {
        self.grid_w() + CHROME
    }

    fn panel_h(&self) -> u16 {
        HEAD_H + 1 + self.lines() + 1 + STATS_H + CHROME
    }
}

/// Metrics anchored at a screen position.
struct Grid {
    m: Metrics,
    x0: u16,
    y0: u16,
}

impl Grid {
    fn col_x(&self, col: u16) -> u16 {
        self.x0 + col * self.m.pitch_x
    }

    /// Inclusive right edge of a column's day.
    fn col_r(&self, col: u16) -> u16 {
        self.col_x(col) + self.m.cell_w - 1
    }

    /// Inclusive screen span of a column range.
    fn span(&self, c0: u16, c1: u16) -> (u16, u16) {
        (self.col_x(c0), self.col_r(c1))
    }
}

// ---------------------------------------------------------------- half-line canvas

/// A colour buffer at half-line vertical resolution, plus glyphs laid over it.
///
/// On blit, each pair of half lines collapses into one character: `▀` carries
/// the upper half as its foreground and the lower half as its background, so a
/// day can end half way down a character cell.
struct Canvas {
    w: u16,
    h: u16,
    color: Vec<Color>,
    mark: Vec<Option<(char, Color)>>,
}

impl Canvas {
    fn new(w: u16, h: u16) -> Self {
        let n = w as usize * h as usize;
        Self {
            w,
            h,
            color: vec![theme::BG; n],
            mark: vec![None; n],
        }
    }

    fn idx(&self, x: u16, y: u16) -> Option<usize> {
        (x < self.w && y < self.h).then(|| y as usize * self.w as usize + x as usize)
    }

    fn get(&self, x: u16, y: u16) -> Color {
        self.idx(x, y).map_or(theme::BG, |i| self.color[i])
    }

    /// Inclusive rectangle fill.
    fn fill(&mut self, x0: u16, x1: u16, y0: u16, y1: u16, color: Color) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                if let Some(i) = self.idx(x, y) {
                    self.color[i] = color;
                }
            }
        }
    }

    fn mark(&mut self, x: u16, y: u16, glyph: char, color: Color) {
        if let Some(i) = self.idx(x, y) {
            self.mark[i] = Some((glyph, color));
        }
    }

    fn blit(&self, buf: &mut Buffer, ox: u16, oy: u16) {
        for line in 0..self.h.div_ceil(2) {
            let (ty, by) = (line * 2, line * 2 + 1);
            for x in 0..self.w {
                let (top, bottom) = (self.get(x, ty), self.get(x, by));
                let over = self
                    .idx(x, ty)
                    .and_then(|i| self.mark[i])
                    .map(|m| (m, bottom))
                    .or_else(|| self.idx(x, by).and_then(|i| self.mark[i]).map(|m| (m, top)));
                match over {
                    Some(((glyph, fg), bg)) => put(buf, ox + x, oy + line, glyph, fg, bg),
                    None if top == bottom => put(buf, ox + x, oy + line, ' ', top, top),
                    None => put(buf, ox + x, oy + line, '▀', top, bottom),
                }
            }
        }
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

    let x0 = area.x + 1;
    let x1 = area.x + area.width.saturating_sub(1);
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
        bar(buf, x, y, avail, year.ratio(), bar_color);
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

fn panel(f: &mut Frame, area: Rect, app: &mut App, m: Metrics) {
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
    if inner.width < m.grid_w() || inner.height < HEAD_H + 1 + m.lines() + 1 + STATS_H {
        return;
    }

    let g = Grid {
        m,
        x0: inner.x,
        y0: inner.y + HEAD_H + 1,
    };

    // Particles live in grid space, so they need the geometry to exist first.
    if app.step || app.field.particles.is_empty() {
        let target = ((m.grid_w() as usize * m.lines() as usize) / 90).clamp(8, 120);
        let App { year, field, .. } = &mut *app;
        let filled = year.filled_cols();
        field.step(filled, 7, target, &|c| year.season_of_col(c));
    }

    let mut canvas = Canvas::new(m.grid_w(), m.half_rows());
    cells(&mut canvas, &app.year, m, app.frame, app.animating());
    particles(&mut canvas, app, m);

    let frame = app.frame;
    let buf = f.buffer_mut();
    canvas.blit(buf, g.x0, g.y0);

    seasons(buf, &app.year, &g, inner.y, frame);
    months(buf, &app.year, &g, inner.y + HEAD_H - 1);
    ground(buf, &canvas, &app.year, &g);

    let stats_area = Rect {
        x: inner.x,
        y: inner.y + inner.height - STATS_H,
        width: inner.width,
        height: STATS_H,
    };
    stats(buf, &app.year, stats_area);
}

fn cells(canvas: &mut Canvas, year: &Year, m: Metrics, frame: u64, animating: bool) {
    for ordinal in 1..=year.days {
        let (col, row) = year.pos(ordinal);
        let color = if ordinal <= year.elapsed {
            let season = Season::from_month(year.date(ordinal).month());
            theme::cell(season, year.season_phase(ordinal), jitter(ordinal))
        } else {
            theme::FUTURE
        };
        day_rect(canvas, m, col as u16, row as u16, color);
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
    let (col, row) = (col as u16, row as u16);
    day_rect(canvas, m, col, row, color);
    if m.cell_w >= 2 {
        let x = col * m.pitch_x + m.cell_w / 2;
        let y = row * m.pitch_yh + m.cell_hh / 2;
        canvas.mark(x, y, '◆', theme::TEXT);
    }
}

fn day_rect(canvas: &mut Canvas, m: Metrics, col: u16, row: u16, color: Color) {
    let x = col * m.pitch_x;
    let y = row * m.pitch_yh;
    canvas.fill(x, x + m.cell_w - 1, y, y + m.cell_hh - 1, color);
}

fn particles(canvas: &mut Canvas, app: &App, m: Metrics) {
    for p in &app.field.particles {
        if !app.field.visible(p) {
            continue;
        }
        let fx = p.x * m.pitch_x as f32;
        let fy = p.y * m.pitch_yh as f32;
        if fx < 0.0 || fy < 0.0 {
            continue;
        }
        let (x, y) = (fx as u16, fy as u16);
        // Only settle on a day, never in the gutter between them.
        if canvas.get(x, y) == theme::BG {
            continue;
        }
        canvas.mark(x, y, p.glyph, p.color);
    }
}

/// Snow, grass, sand and leaf litter along the floor of the lived part of the
/// year, each stretch keeping the colour of the days above it.
fn ground(buf: &mut Buffer, canvas: &Canvas, year: &Year, g: &Grid) {
    let filled = year.filled_cols() as u16;
    if filled == 0 {
        return;
    }
    let m = g.m;
    let y = g.y0 + m.lines();
    let last_row = 6 * m.pitch_yh;
    let end = filled.min(m.cols) * m.pitch_x;
    for dx in 0..end.min(m.grid_w()) {
        let col = dx / m.pitch_x;
        let (color, glyphs) = theme::ground(year.season_of_col(col as u32));
        let h = (dx as u32).wrapping_mul(2_654_435_761) ^ (col as u32).wrapping_mul(40_503);
        let glyph = glyphs[(h >> 11) as usize % glyphs.len()];
        // Sample at the column's left edge, not at `dx`, so the strip runs
        // unbroken across the gutters instead of gapping at every one.
        let bg = canvas.get(col * m.pitch_x, last_row);
        put(buf, g.x0 + dx, y, glyph, color, bg);
    }
}

fn seasons(buf: &mut Buffer, year: &Year, g: &Grid, top: u16, frame: u64) {
    let deco_y = top;
    let name_y = top + 1;
    let rule_y = top + 2;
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

        let glyphs = theme::particle_glyphs(season);
        let width = ex - sx + 1;
        let count = (width / 9).clamp(3, 9);
        let mid = (sx + ex) / 2;
        for k in 0..count {
            let x = sx + (width * (2 * k + 1)) / (2 * count);
            if x.abs_diff(mid) < 2 {
                continue; // leave room for the emblem
            }
            let idx = (k as u64 + frame / 7 + i as u64) as usize % glyphs.len();
            let bright = (k as u64 + frame / 5) % 3 == 0;
            let color = shade(base, if bright { 0.95 } else { 0.5 });
            put(buf, x, deco_y, glyphs[idx], color, theme::BG);
        }
        // The season's own emblem, centred above its name.
        put(buf, mid, deco_y, season.glyph(), base, theme::BG);
    }
}

fn months(buf: &mut Buffer, year: &Year, g: &Grid, y: u16) {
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
                fit(width, today.format("%b %-d, %Y").to_string(), || {
                    today.format("%b %-d").to_string()
                })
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
    let hint_x = area.x + area.width.saturating_sub(width_of(hint) + 1);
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
        cell.modifier = Modifier::empty();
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
