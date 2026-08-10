use std::io::{self, Stdout};
use std::time::{Duration, Instant};

use anyhow::Result;
use chrono::{Datelike, NaiveDate};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};

use crate::calendar::Year;
use crate::particles::Field;
use crate::ui;

pub struct App {
    pub year: Year,
    pub today: NaiveDate,
    pub animate: bool,
    pub paused: bool,
    /// Whether to advertise the keybindings — pointless in a static frame.
    pub hints: bool,
    pub field: Field,
    /// Set once per animation tick; the renderer advances particles only then.
    pub step: bool,
    pub frame: u64,
}

impl App {
    pub fn new(year: i32, today: NaiveDate, animate: bool) -> Self {
        Self {
            year: Year::new(year, today),
            today,
            animate,
            paused: false,
            hints: true,
            field: Field::new(0x9E37_79B9 ^ year as u32),
            step: false,
            frame: 0,
        }
    }

    pub fn set_year(&mut self, year: i32) {
        self.year = Year::new(year, self.today);
        self.field.reseed(0x9E37_79B9 ^ year as u32);
    }

    fn shift_year(&mut self, delta: i32) {
        self.set_year(self.year.year + delta);
    }

    pub fn animating(&self) -> bool {
        self.animate && !self.paused
    }
}

type Tui = Terminal<CrosstermBackend<Stdout>>;

pub fn run(mut app: App, tick: Duration) -> Result<()> {
    let mut terminal = enter()?;
    let result = event_loop(&mut terminal, &mut app, tick);
    leave(&mut terminal)?;
    result
}

fn event_loop(terminal: &mut Tui, app: &mut App, tick: Duration) -> Result<()> {
    let mut last = Instant::now();
    loop {
        terminal.draw(|f| ui::draw(f, app))?;
        app.step = false;

        let timeout = tick.saturating_sub(last.elapsed());
        if event::poll(timeout)? {
            if let Event::Key(key) = event::read()? {
                if key.kind != KeyEventKind::Release {
                    match key.code {
                        KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                        KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                            return Ok(());
                        }
                        KeyCode::Char(' ') => app.paused = !app.paused,
                        KeyCode::Left | KeyCode::Char('h') => app.shift_year(-1),
                        KeyCode::Right | KeyCode::Char('l') => app.shift_year(1),
                        KeyCode::Char('t') | KeyCode::Home => {
                            let now = app.today.year();
                            app.set_year(now);
                        }
                        _ => {}
                    }
                }
            }
        }

        if last.elapsed() >= tick {
            last = Instant::now();
            app.frame += 1;
            app.step = app.animating();
        }
    }
}

fn enter() -> Result<Tui> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout))?;
    terminal.hide_cursor()?;
    terminal.clear()?;
    Ok(terminal)
}

fn leave(terminal: &mut Tui) -> Result<()> {
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    Ok(())
}
