use ratatui::style::Color;

use crate::calendar::Season;

pub const BG: Color = Color::Rgb(12, 12, 14);
pub const BORDER: Color = Color::Rgb(52, 55, 62);
pub const DIVIDER: Color = Color::Rgb(40, 43, 49);
pub const MUTED: Color = Color::Rgb(108, 114, 126);
pub const DIM: Color = Color::Rgb(64, 68, 78);
pub const TEXT: Color = Color::Rgb(216, 220, 228);
pub const FUTURE: Color = Color::Rgb(38, 40, 45);
pub const ACCENT: Color = Color::Rgb(250, 204, 21);
pub const GREEN: Color = Color::Rgb(74, 222, 128);
pub const BLUE: Color = Color::Rgb(96, 165, 250);
pub const CYAN: Color = Color::Rgb(45, 212, 191);
pub const PURPLE: Color = Color::Rgb(192, 132, 252);

type Rgb = (u8, u8, u8);

/// Each season fades from its first day to its last.
fn ramp(season: Season) -> (Rgb, Rgb) {
    match season {
        Season::Winter => ((28, 62, 130), (112, 178, 250)),
        Season::Spring => ((46, 132, 66), (144, 214, 90)),
        Season::Summer => ((234, 158, 20), (255, 216, 70)),
        Season::Autumn => ((236, 122, 32), (152, 48, 22)),
    }
}

/// Bright representative colour for labels and headings.
pub fn label(season: Season) -> Color {
    match season {
        Season::Winter => Color::Rgb(125, 185, 255),
        Season::Spring => Color::Rgb(134, 210, 92),
        Season::Summer => Color::Rgb(252, 211, 77),
        Season::Autumn => Color::Rgb(236, 116, 44),
    }
}

/// Colour of a filled day, `phase` being how far into the season it falls.
pub fn cell(season: Season, phase: f32, jitter: i16) -> Color {
    let (a, b) = ramp(season);
    let t = phase.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| {
        let v = x as f32 + (y as f32 - x as f32) * t;
        (v as i16 + jitter).clamp(0, 255) as u8
    };
    Color::Rgb(mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2))
}

/// Ground texture drawn under the filled part of the grid.
pub fn ground(season: Season) -> (Color, &'static [char]) {
    match season {
        Season::Winter => (Color::Rgb(226, 238, 255), &['▁', '▂', '▃', '▂', '▁', '▂']),
        Season::Spring => (Color::Rgb(106, 190, 74), &['▁', '▂', '▁', '▃', '▂', '▁']),
        Season::Summer => (Color::Rgb(226, 172, 62), &['▁', '▁', '▂', '▁', '▂', '▃']),
        Season::Autumn => (Color::Rgb(196, 88, 34), &['▁', '▃', '▂', '▁', '▂', '▁']),
    }
}

/// Particle palette per season.
pub fn particle(season: Season) -> &'static [Color] {
    match season {
        Season::Winter => &[
            Color::Rgb(235, 245, 255),
            Color::Rgb(186, 216, 255),
            Color::Rgb(146, 192, 250),
        ],
        Season::Spring => &[
            Color::Rgb(250, 205, 226),
            Color::Rgb(236, 172, 208),
            Color::Rgb(214, 238, 190),
        ],
        Season::Summer => &[
            Color::Rgb(255, 240, 160),
            Color::Rgb(255, 216, 92),
            Color::Rgb(255, 252, 214),
        ],
        Season::Autumn => &[
            Color::Rgb(250, 168, 64),
            Color::Rgb(226, 96, 38),
            Color::Rgb(190, 62, 30),
        ],
    }
}

pub fn particle_glyphs(season: Season) -> &'static [char] {
    match season {
        Season::Winter => &['❄', '✦', '✧', '·', '❅'],
        Season::Spring => &['✿', '❀', '✽', '·', '❁'],
        Season::Summer => &['✦', '✧', '·', '∗', '⁕'],
        Season::Autumn => &['❧', '❦', '✤', '·', '❋'],
    }
}
