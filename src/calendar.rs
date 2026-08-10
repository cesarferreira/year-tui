use std::cmp::Ordering;

use chrono::{Datelike, NaiveDate};

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Season {
    Winter,
    Spring,
    Summer,
    Autumn,
}

/// Calendar order across the grid, left to right.
pub const SEASONS: [Season; 4] = [
    Season::Winter,
    Season::Spring,
    Season::Summer,
    Season::Autumn,
];

/// Order the milestones panel reads in.
pub const MILESTONE_ORDER: [Season; 4] = [
    Season::Spring,
    Season::Summer,
    Season::Autumn,
    Season::Winter,
];

impl Season {
    pub fn from_month(month: u32) -> Self {
        match month {
            1..=3 => Season::Winter,
            4..=6 => Season::Spring,
            7..=9 => Season::Summer,
            _ => Season::Autumn,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Season::Winter => "Winter",
            Season::Spring => "Spring",
            Season::Summer => "Summer",
            Season::Autumn => "Autumn",
        }
    }

    pub fn glyph(self) -> char {
        match self {
            Season::Winter => '❄',
            Season::Spring => '❀',
            Season::Summer => '☀',
            Season::Autumn => '❧',
        }
    }

    /// Inclusive month range the season covers on the grid.
    pub fn months(self) -> (u32, u32) {
        match self {
            Season::Winter => (1, 3),
            Season::Spring => (4, 6),
            Season::Summer => (7, 9),
            Season::Autumn => (10, 12),
        }
    }

    /// Astronomical start date, used for the milestones panel.
    pub fn milestone(self, year: i32) -> NaiveDate {
        let (m, d) = match self {
            Season::Spring => (3, 20),
            Season::Summer => (6, 20),
            Season::Autumn => (9, 22),
            Season::Winter => (12, 21),
        };
        NaiveDate::from_ymd_opt(year, m, d).expect("valid milestone date")
    }
}

pub struct SeasonProgress {
    pub season: Season,
    pub elapsed: u32,
    pub total: u32,
}

impl SeasonProgress {
    pub fn ratio(&self) -> f64 {
        self.elapsed as f64 / self.total as f64
    }
}

/// One year laid out as a GitHub-style grid: columns are weeks, rows are weekdays.
pub struct Year {
    pub year: i32,
    pub days: u32,
    pub today: NaiveDate,
    pub is_current: bool,
    /// Days completed, counting today.
    pub elapsed: u32,
    /// Weekday of Jan 1, Monday = 0. Shifts the first column down.
    pub offset: u32,
    pub cols: u32,
}

impl Year {
    pub fn new(year: i32, today: NaiveDate) -> Self {
        let start = NaiveDate::from_ymd_opt(year, 1, 1).expect("valid year");
        let days = if is_leap(year) { 366 } else { 365 };
        let offset = start.weekday().num_days_from_monday();
        let cols = (days + offset).div_ceil(7);

        let (is_current, elapsed) = match today.year().cmp(&year) {
            Ordering::Less => (false, 0),
            Ordering::Equal => (true, today.ordinal()),
            Ordering::Greater => (false, days),
        };

        Self {
            year,
            days,
            today,
            is_current,
            elapsed,
            offset,
            cols,
        }
    }

    /// The day the grid is "as of": today, or the year's edge for other years.
    pub fn reference(&self) -> NaiveDate {
        if self.is_current {
            self.today
        } else if self.elapsed == 0 {
            self.date(1)
        } else {
            self.date(self.days)
        }
    }

    pub fn date(&self, ordinal: u32) -> NaiveDate {
        NaiveDate::from_yo_opt(self.year, ordinal).expect("ordinal within year")
    }

    /// Grid position of a day, as (column, row).
    pub fn pos(&self, ordinal: u32) -> (u32, u32) {
        let slot = ordinal - 1 + self.offset;
        (slot / 7, slot % 7)
    }

    pub fn col_of(&self, ordinal: u32) -> u32 {
        self.pos(ordinal).0
    }

    /// Rightmost column holding a completed day, if any.
    pub fn filled_cols(&self) -> u32 {
        if self.elapsed == 0 {
            0
        } else {
            self.col_of(self.elapsed) + 1
        }
    }

    pub fn remaining(&self) -> u32 {
        self.days - self.elapsed
    }

    pub fn ratio(&self) -> f64 {
        self.elapsed as f64 / self.days as f64
    }

    /// First ordinal of a 1-indexed month.
    pub fn month_start(&self, month: u32) -> u32 {
        NaiveDate::from_ymd_opt(self.year, month, 1)
            .expect("valid month")
            .ordinal()
    }

    /// Column span of a month, clipped so neighbours never overlap.
    pub fn month_cols(&self, month: u32) -> (u32, u32) {
        let start = self.col_of(self.month_start(month));
        let end = if month == 12 {
            self.cols - 1
        } else {
            self.col_of(self.month_start(month + 1)).saturating_sub(1)
        };
        (start, end.max(start))
    }

    /// Column span of a season, clipped the same way.
    pub fn season_cols(&self, season: Season) -> (u32, u32) {
        let (first, last) = season.months();
        let (start, _) = self.month_cols(first);
        let (_, end) = self.month_cols(last);
        (start, end.max(start))
    }

    /// Season of the day sitting in the middle of a column.
    pub fn season_of_col(&self, col: u32) -> Season {
        let slot = col * 7 + 3;
        let ordinal = (slot.saturating_sub(self.offset))
            .clamp(1, self.days)
            .max(1);
        Season::from_month(self.date(ordinal).month())
    }

    /// How far into its season a day sits, 0.0 at the first day, 1.0 at the last.
    pub fn season_phase(&self, ordinal: u32) -> f32 {
        let date = self.date(ordinal);
        let season = Season::from_month(date.month());
        let (first, last) = season.months();
        let start = self.month_start(first);
        let end = if last == 12 {
            self.days
        } else {
            self.month_start(last + 1) - 1
        };
        let span = (end - start).max(1) as f32;
        (ordinal - start) as f32 / span
    }

    pub fn season_progress(&self) -> Option<SeasonProgress> {
        if !self.is_current {
            return None;
        }
        let ordinal = self.today.ordinal();
        let season = Season::from_month(self.today.month());
        let (first, last) = season.months();
        let start = self.month_start(first);
        let end = if last == 12 {
            self.days
        } else {
            self.month_start(last + 1) - 1
        };
        Some(SeasonProgress {
            season,
            elapsed: ordinal - start + 1,
            total: end - start + 1,
        })
    }
}

pub fn is_leap(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

pub const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn ymd(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn leap_years_get_an_extra_cell() {
        assert_eq!(Year::new(2025, ymd(2025, 12, 31)).days, 365);
        assert_eq!(Year::new(2024, ymd(2024, 12, 31)).days, 366);
        assert_eq!(Year::new(2100, ymd(2100, 12, 31)).days, 365);
        assert_eq!(Year::new(2000, ymd(2000, 12, 31)).days, 366);
    }

    #[test]
    fn every_day_lands_in_the_grid() {
        for y in 2020..2032 {
            let year = Year::new(y, ymd(y, 6, 1));
            let mut seen = std::collections::HashSet::new();
            for ordinal in 1..=year.days {
                let (col, row) = year.pos(ordinal);
                assert!(col < year.cols, "{y}: column {col} beyond {}", year.cols);
                assert!(row < 7);
                assert!(seen.insert((col, row)), "{y}: collision at {col},{row}");
            }
        }
    }

    #[test]
    fn rows_follow_the_weekday() {
        // 2026-01-01 is a Thursday, so it sits on row 3 of the first column.
        let year = Year::new(2026, ymd(2026, 8, 10));
        assert_eq!(year.pos(1), (0, 3));
        assert_eq!(year.offset, 3);
    }

    #[test]
    fn elapsed_counts_today() {
        let year = Year::new(2026, ymd(2026, 8, 10));
        assert_eq!(year.elapsed, 222);
        assert_eq!(year.remaining(), 143);
        assert!(year.is_current);

        let past = Year::new(2024, ymd(2026, 8, 10));
        assert_eq!(past.elapsed, past.days);
        assert_eq!(past.remaining(), 0);

        let future = Year::new(2030, ymd(2026, 8, 10));
        assert_eq!(future.elapsed, 0);
        assert_eq!(future.filled_cols(), 0);
    }

    #[test]
    fn season_spans_never_overlap() {
        let year = Year::new(2026, ymd(2026, 8, 10));
        let mut prev_end = None;
        for season in SEASONS {
            let (start, end) = year.season_cols(season);
            assert!(start <= end);
            if let Some(p) = prev_end {
                assert!(start > p, "{season:?} overlaps the previous season");
            }
            prev_end = Some(end);
        }
        assert_eq!(prev_end, Some(year.cols - 1));
    }

    #[test]
    fn season_progress_matches_the_quarter() {
        let year = Year::new(2026, ymd(2026, 8, 10));
        let p = year.season_progress().expect("current year");
        assert_eq!(p.season, Season::Summer);
        assert_eq!(p.total, 92); // Jul 31 + Aug 31 + Sep 30
        assert_eq!(p.elapsed, 41);

        assert!(
            Year::new(2024, ymd(2026, 8, 10))
                .season_progress()
                .is_none()
        );
    }

    #[test]
    fn season_phase_runs_end_to_end() {
        let year = Year::new(2026, ymd(2026, 8, 10));
        let jul1 = year.month_start(7);
        let sep30 = year.month_start(10) - 1;
        assert_eq!(year.season_phase(jul1), 0.0);
        assert_eq!(year.season_phase(sep30), 1.0);
        assert!((0.0..=1.0).contains(&year.season_phase(year.today.ordinal())));
    }

    #[test]
    fn columns_report_a_plausible_season() {
        let year = Year::new(2026, ymd(2026, 8, 10));
        assert_eq!(year.season_of_col(0), Season::Winter);
        assert_eq!(year.season_of_col(year.cols - 1), Season::Autumn);
    }
}
