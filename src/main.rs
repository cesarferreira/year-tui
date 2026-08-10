mod app;
mod calendar;
mod particles;
mod snapshot;
mod theme;
mod ui;

use std::io::Write;
use std::time::Duration;

use anyhow::Result;
use chrono::{Datelike, Local};
use clap::Parser;

#[derive(Parser, Debug)]
#[command(name = "year", version, about = "Watch your year fill up, day by day")]
struct Cli {
    /// Year to show (defaults to the current one)
    #[arg(short, long, value_name = "YEAR")]
    year: Option<i32>,

    /// Draw a single frame to stdout and exit
    #[arg(short, long)]
    print: bool,

    /// Frame size for --print, as WIDTHxHEIGHT (defaults to the terminal)
    #[arg(long, value_name = "WxH", value_parser = parse_size)]
    size: Option<(u16, u16)>,

    /// Hold still — no snow, petals, sparkles or leaves
    #[arg(long)]
    no_anim: bool,

    /// Milliseconds between animation frames
    #[arg(long, default_value_t = 110, value_name = "MS")]
    tick: u64,
}

fn parse_size(raw: &str) -> Result<(u16, u16), String> {
    let (w, h) = raw
        .split_once(['x', 'X'])
        .ok_or_else(|| format!("expected WIDTHxHEIGHT, got `{raw}`"))?;
    let parse = |s: &str| s.trim().parse::<u16>().map_err(|e| e.to_string());
    Ok((parse(w)?, parse(h)?))
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let today = Local::now().date_naive();
    let year = cli.year.unwrap_or_else(|| today.year());
    let mut app = app::App::new(year, today, !cli.no_anim);

    if cli.print {
        app.hints = false;
        let frame = snapshot::render(&mut app, cli.size)?;
        let mut stdout = std::io::stdout().lock();
        stdout.write_all(frame.as_bytes())?;
        stdout.flush()?;
        return Ok(());
    }

    app::run(app, Duration::from_millis(cli.tick.max(16)))
}
