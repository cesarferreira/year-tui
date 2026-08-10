use ratatui::style::Color;

use crate::calendar::Season;
use crate::theme;

/// xorshift32 — enough randomness for drifting snow, and no dependency.
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Rng(seed | 1)
    }

    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    pub fn unit(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / (1u32 << 24) as f32
    }

    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + self.unit() * (hi - lo)
    }

    pub fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.next_u32() as usize % items.len()]
    }
}

pub struct Particle {
    /// Position in grid space: x counts columns, y counts rows.
    pub x: f32,
    pub y: f32,
    vx: f32,
    vy: f32,
    sway: f32,
    phase: f32,
    pub glyph: char,
    pub color: Color,
    pub twinkle: bool,
}

/// Drifting overlay of seasonal particles across the filled part of the grid.
pub struct Field {
    rng: Rng,
    pub particles: Vec<Particle>,
    time: f32,
}

impl Field {
    pub fn new(seed: u32) -> Self {
        Self {
            rng: Rng::new(seed),
            particles: Vec::new(),
            time: 0.0,
        }
    }

    pub fn reseed(&mut self, seed: u32) {
        self.rng = Rng::new(seed);
        self.particles.clear();
    }

    /// Advance one frame. `filled` is how many columns are lit; particles only
    /// ever live over the part of the year that has already happened.
    pub fn step(
        &mut self,
        filled: u32,
        rows: u32,
        target: usize,
        season_of_col: &dyn Fn(u32) -> Season,
    ) {
        if filled == 0 || rows == 0 {
            self.particles.clear();
            return;
        }
        let w = filled as f32;
        let h = rows as f32;
        self.time += 0.1;

        self.particles.truncate(target);
        while self.particles.len() < target {
            let p = self.spawn(w, h, season_of_col, false);
            self.particles.push(p);
        }

        let time = self.time;
        let mut respawn = Vec::new();
        for (i, p) in self.particles.iter_mut().enumerate() {
            p.x += p.vx + (time * 1.7 + p.phase).sin() * p.sway * 0.3;
            p.y += p.vy;
            if p.y > h || p.y < -1.0 || p.x < -1.0 || p.x > w {
                respawn.push(i);
            }
        }
        for i in respawn {
            self.particles[i] = self.spawn(w, h, season_of_col, true);
        }
    }

    fn spawn(
        &mut self,
        w: f32,
        h: f32,
        season_of_col: &dyn Fn(u32) -> Season,
        from_top: bool,
    ) -> Particle {
        let x = self.rng.range(0.0, w);
        let season = season_of_col((x as u32).min(w as u32 - 1));
        let glyph = self.rng.pick(theme::particle_glyphs(season));
        let color = self.rng.pick(theme::particle(season));
        let phase = self.rng.range(0.0, std::f32::consts::TAU);

        let (vy, vx, sway, twinkle) = match season {
            Season::Winter => (
                self.rng.range(0.08, 0.24),
                self.rng.range(-0.04, 0.04),
                0.08,
                false,
            ),
            Season::Spring => (
                self.rng.range(0.03, 0.12),
                self.rng.range(-0.10, 0.10),
                0.22,
                false,
            ),
            Season::Summer => (
                self.rng.range(-0.02, 0.02),
                self.rng.range(-0.02, 0.02),
                0.02,
                true,
            ),
            Season::Autumn => (
                self.rng.range(0.05, 0.18),
                self.rng.range(-0.08, 0.08),
                0.28,
                false,
            ),
        };

        let y = if twinkle {
            self.rng.range(0.0, h)
        } else if from_top {
            self.rng.range(-1.0, 0.0)
        } else {
            self.rng.range(0.0, h)
        };

        Particle {
            x,
            y,
            vx,
            vy,
            sway,
            phase,
            glyph,
            color,
            twinkle,
        }
    }

    /// Twinkling particles blink instead of moving.
    pub fn visible(&self, p: &Particle) -> bool {
        !p.twinkle || (self.time * 2.0 + p.phase).sin() > -0.2
    }
}
