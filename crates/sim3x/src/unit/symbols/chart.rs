//! What a chart marks airports, navaids and fixes with.

use std::f32::consts::{FRAC_PI_2, TAU};

use sim_glass::{Canvas, Point, Rgba8, Theme, polar, pt};

use sim3x_avionics::navdata::{AirportMark, NavPoint, NavaidKind, PointKind, Site, Surface, Usage};

use super::super::style::bold;

/// Blue of an airport with a tower. This, the magenta and the cyan of a navaid are those of the
/// screens of 190-02472-00 Rev. F, section 5.4; its tables are made for print and are paler.
const BLUE: Rgba8 = Rgba8::rgb(48, 120, 240);
/// Blue of an airport with an instrument approach, on a white ground.
const EQUIPPED: Rgba8 = Rgba8::rgb(72, 118, 188);
/// Magenta of an airport without a tower.
const UNTOWERED: Rgba8 = Theme::MAGENTA;
/// Purple of what is finely drawn.
const LILAC: Rgba8 = Rgba8::rgb(202, 158, 224);
/// Brown of an airport for flight by sight, on a white ground.
const BROWN: Rgba8 = Rgba8::rgb(124, 92, 78);
/// Colour of a navaid.
const NAVAID: Rgba8 = Rgba8::rgb(0, 240, 240);
/// Orange of a visual reporting point.
const ORANGE: Rgba8 = Rgba8::rgb(247, 147, 32);
/// The dark edge of a symbol.
const DARK: Rgba8 = Rgba8::rgb(32, 38, 38);
const GREY: Rgba8 = Rgba8::rgb(140, 146, 146);

/// What a symbol stands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ground {
    /// Dark or coloured ground.
    Coloured,
    /// The white of a chart for flight by instruments.
    White,
}

impl Ground {
    /// What stands out from it: the white of a symbol on dark ground.
    pub(crate) const fn ink(self) -> Rgba8 {
        match self {
            Self::Coloured => Theme::WHITE,
            Self::White => Theme::BLACK,
        }
    }

    /// What sets a line in its ink off from what lies beneath.
    pub(crate) const fn edge(self) -> Rgba8 {
        match self {
            Self::Coloured => Theme::BLACK,
            Self::White => Theme::WHITE,
        }
    }

    /// A shade of it, for what is drawn in its ink.
    pub(crate) const fn shade(self) -> Rgba8 {
        match self {
            Self::Coloured => Theme::DARK_SHADE,
            Self::White => Theme::with_alpha(Theme::WHITE, 210),
        }
    }
}

/// The corners of an upright triangle round `at`, each `half` from it.
pub(crate) fn triangle(at: Point, half: f32) -> [Point; 3] {
    [0.0_f32, 120.0, 240.0].map(|deg| polar(at, half, deg.to_radians()))
}

/// The corners of an upright square round `at`, `half` its side.
pub(crate) fn square(at: Point, half: f32) -> [Point; 4] {
    [
        pt(at.x - half, at.y - half),
        pt(at.x + half, at.y - half),
        pt(at.x + half, at.y + half),
        pt(at.x - half, at.y + half),
    ]
}

/// How the stroke for the runway leans in the symbol of an airport whose runways are not
/// known, radians clockwise from upright.
const LEANING: f32 = 0.2;

/// How the stroke for a runway with the true course `course_deg` lies where true north is
/// `north_rad` clockwise from up. It is drawn in steps of an eighth of a turn: on the
/// screens of 190-02472-00 Rev. F, section 5.4, one ten degrees off level is level.
pub(crate) fn stroke(course_deg: Option<f64>, north_rad: f32) -> f32 {
    const STEP_DEG: f64 = 45.0;
    course_deg.map_or(LEANING, |course| {
        let stepped = (course / STEP_DEG).round() * STEP_DEG;
        stepped.to_radians() as f32 + north_rad
    })
}

/// An airport. `half` is half the width of one with services; the others are smaller. The
/// stroke for its runway lies `runway_rad` clockwise from upright.
pub(crate) fn airport(
    c: &mut Canvas<'_>,
    (at, half): (Point, f32),
    mark: &AirportMark,
    runway_rad: f32,
    ground: Ground,
) {
    let colour = match ground {
        Ground::Coloured if mark.point.towered => BLUE,
        Ground::Coloured => UNTOWERED,
        Ground::White if mark.instrument == Some(true) => EQUIPPED,
        Ground::White => BROWN,
    };
    // A military airport shows its runway and its services like a public one.
    let private = mark.usage == Usage::Private;
    let runways = mark.site == Site::Land && !private;
    let soft = mark.surface == Surface::Soft;
    let served = runways && mark.serviced;
    let radius = half
        * match (served, soft) {
            (true, false) => 0.74,
            (true, true) => 0.64,
            _ => 0.6,
        };
    if served {
        let [wide, long] = [half * 0.34, half * if soft { 0.86 } else { 1.0 }];
        for [width, more] in [[wide + 2.4, 0.0], [wide, -1.2]] {
            let ink = if more < 0.0 { colour } else { DARK };
            for turn in [0.0, FRAC_PI_2] {
                let end = |side: f32| polar(at, side * (long + more - width / 2.0), turn);
                c.line(end(-1.0), end(1.0), width, ink);
            }
        }
    }
    if runways && soft {
        // The ground shows through the middle.
        c.ring(at, radius * 0.74, radius * 0.52 + 2.4, DARK);
        c.ring(at, radius * 0.74, radius * 0.52, colour);
        return;
    }
    if !served {
        c.disc(at, radius + 1.2, DARK);
    }
    c.disc(at, radius, colour);
    let letter = |c: &mut Canvas<'_>, text: &str| {
        c.text(at, bold(radius * 1.35, Theme::WHITE), text);
    };
    match mark.site {
        Site::Heliport => {
            c.disc(at, radius * 0.72, DARK);
            letter(c, "H");
        }
        Site::Water => anchor(c, at, radius * 0.72),
        Site::Land if private => {
            if soft {
                c.disc(at, radius * 0.72, DARK);
            }
            letter(c, "R");
        }
        Site::Land if mark.surface == Surface::Hard => runway(c, at, radius, runway_rad),
        Site::Land => {}
    }
}

fn runway(c: &mut Canvas<'_>, at: Point, radius: f32, lies_rad: f32) {
    let end = |side: f32| polar(at, side * radius * 0.62, lies_rad);
    let ends = [end(-1.0), end(1.0)];
    c.path(&ends, radius * 0.24 + 1.6, DARK);
    c.path(&ends, radius * 0.24, Theme::WHITE);
}

fn anchor(c: &mut Canvas<'_>, at: Point, size: f32) {
    let place = |x: f32, y: f32| pt(at.x + x * size, at.y + y * size);
    c.line(place(0.0, -0.7), place(0.0, 0.8), 1.4, Theme::WHITE);
    c.line(place(-0.4, -0.35), place(0.4, -0.35), 1.4, Theme::WHITE);
    c.ring(place(0.0, -0.85), size * 0.16, 1.0, Theme::WHITE);
    let flukes = [place(-0.75, 0.2), place(-0.45, 0.7), place(0.0, 0.85)];
    c.path(&flukes, 1.4, Theme::WHITE);
    let flukes = [place(0.75, 0.2), place(0.45, 0.7), place(0.0, 0.85)];
    c.path(&flukes, 1.4, Theme::WHITE);
}

/// A navaid, `half` its size.
pub(crate) fn navaid(c: &mut Canvas<'_>, at: Point, half: f32, kind: NavaidKind, ground: Ground) {
    let white = ground == Ground::White;
    let body = if white { Theme::WHITE } else { NAVAID };
    let hexagon = |size: f32| -> [Point; 6] {
        [30.0_f32, 90.0, 150.0, 210.0, 270.0, 330.0].map(|deg| polar(at, size, deg.to_radians()))
    };
    let lobes = |size: f32| -> [Point; 8] {
        [
            (-0.64, -0.88),
            (-0.4, -0.78),
            (0.4, -0.78),
            (0.64, -0.88),
            (1.0, -0.3),
            (0.42, 0.88),
            (-0.42, 0.88),
            (-1.0, -0.3),
        ]
        .map(|(x, y)| pt(at.x + x * size, at.y + y * size))
    };
    match kind {
        NavaidKind::Ndb => return beacon(c, at, half, ground),
        NavaidKind::Locator => return locator(c, at, half, ground),
        NavaidKind::Vor => {
            c.edged_polygon(&hexagon(half * 0.8), body, 1.4, DARK);
            c.polygon(&hexagon(half * 0.44), DARK);
        }
        NavaidKind::VorDme => {
            let [wide, tall] = [half * 0.9, half * 0.7];
            c.edged_polygon(&block(at, wide, tall), body, 1.4, DARK);
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let place = |across: f32, down: f32| pt(at.x + x * across, at.y + y * down);
                let corner = [
                    place(wide * 0.42, tall * 0.68),
                    place(wide * 0.72, tall * 0.68),
                    place(wide * 0.72, tall * 0.3),
                ];
                c.path(&corner, 1.1, DARK);
            }
            c.polygon(&hexagon(half * 0.44), DARK);
        }
        NavaidKind::Dme if white => {
            c.outline(&square(at, half * 0.66), 1.2, DARK);
            c.disc(at, (half * 0.14).max(1.2), DARK);
        }
        NavaidKind::Dme => {
            c.outline(&square(at, half * 0.66), 3.6, DARK);
            c.outline(&square(at, half * 0.66), 1.6, body);
            c.polygon(&square(at, half * 0.2), DARK);
            c.polygon(&square(at, half * 0.09), body);
            return;
        }
        NavaidKind::Vortac => {
            let inside = if white { DARK } else { body };
            c.edged_polygon(&lobes(half), inside, 1.4, DARK);
            if white {
                c.polygon(&hexagon(half * 0.56), Theme::WHITE);
            }
            c.polygon(&hexagon(half * if white { 0.26 } else { 0.42 }), DARK);
        }
        NavaidKind::Tacan => {
            c.edged_polygon(&lobes(half), body, 1.4, DARK);
            c.polygon(&lobes(half * if white { 0.3 } else { 0.58 }), DARK);
        }
    }
    if !white {
        c.disc(at, half * 0.18, body);
    }
}

fn block(at: Point, wide: f32, tall: f32) -> [Point; 4] {
    [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .map(|(x, y)| pt(at.x + x * wide, at.y + y * tall))
}

/// A beacon: rings of dots that thin out from its middle.
fn beacon(c: &mut Canvas<'_>, at: Point, half: f32, ground: Ground) {
    let ink = if ground == Ground::White {
        BROWN
    } else {
        c.disc(at, half, DARK);
        LILAC
    };
    // Smaller dots than this fade into the ground.
    let dot = (half * 0.075).max(0.85);
    for (count, radius) in [(6_u8, 0.38_f32), (12, 0.6), (18, 0.84)] {
        for step in 0..count {
            let turn = (f32::from(step) + 0.5) * TAU / f32::from(count);
            c.disc(polar(at, half * radius, turn), dot, ink);
        }
    }
    c.ring(at, half * 0.13, half * 0.1, ink);
}

/// A compass locator: a beacon's dots in the shape of the marker it stands at.
fn locator(c: &mut Canvas<'_>, at: Point, half: f32, ground: Ground) {
    let [wide, tall] = [half * 0.82, half * 0.44];
    // The upper and the lower edge meet in a point at either side.
    let edge = |share: f32, side: f32, size: f32| {
        let rise = side * tall * (1.0 - share * share);
        pt(at.x + share * wide * size, at.y + rise * size)
    };
    let ink = if ground == Ground::White {
        BROWN
    } else {
        let over = (-5_i8..=5).map(|step| edge(f32::from(step) / 5.0, -1.0, 1.0));
        let under = (-4_i8..=4).map(|step| edge(f32::from(-step) / 5.0, 1.0, 1.0));
        c.polygon(&over.chain(under).collect::<Vec<Point>>(), DARK);
        LILAC
    };
    let dot = (half * 0.065).max(0.8);
    for step in -2_i8..=2 {
        for side in [-1.0, 1.0] {
            c.disc(edge(f32::from(step) * 0.36, side, 0.74), dot, ink);
        }
    }
    for share in [-0.86_f32, -0.42, 0.42, 0.86] {
        c.disc(pt(at.x + share * wide, at.y), dot, ink);
    }
    c.ring(at, half * 0.12, half * 0.09, ink);
}

/// A fix, a reporting point, a stored waypoint or a place, `half` its size.
pub(crate) fn place(c: &mut Canvas<'_>, at: Point, half: f32, point: &NavPoint, ground: Ground) {
    match point.kind {
        PointKind::VisualPoint => {
            for step in 0..7_u8 {
                let from = f32::from(step) * TAU / 7.0 - 0.22;
                c.arc(at, half * 0.86, [from, 0.44], 1.8, ORANGE);
            }
            c.polygon(&triangle(at, half * 0.6), ORANGE);
        }
        PointKind::User => super::super::user_symbols::draw(c, at, half, point.symbol),
        PointKind::City => {
            c.disc(at, half * 0.5, Theme::BLACK);
            c.disc(at, half * 0.36, Theme::WHITE);
        }
        PointKind::Centre | PointKind::FlightService => {
            c.outline(&square(at, half * 0.8), 2.0, NAVAID);
        }
        _ => {
            let flat = [(0.0, -0.48), (0.78, 0.42), (-0.78, 0.42)]
                .map(|(x, y)| pt(at.x + x * half, at.y + y * half));
            let body = if ground == Ground::White {
                GREY
            } else {
                NAVAID
            };
            c.edged_polygon(&flat, body, 1.2, DARK);
        }
    }
}
