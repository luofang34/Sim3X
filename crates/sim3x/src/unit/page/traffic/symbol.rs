//! The symbols of other aircraft and of vehicles, as large on every page and map: page 237 of
//! the pilot's guide has them at the scale of the display, page 241 has their outlines.

use std::f32::consts::PI;

use sim_glass::{Canvas, PageCaps, Point, Rgba8, Text, Theme, polar, pt};

use sim3x_avionics::suite::hazards::{Threat, TrafficTrack};

use super::super::super::style::bold;
use super::super::chart_frame::dashed;
pub(super) const IN_SCENE: usize = 40;

/// What stands on the ground.
const GROUND: Rgba8 = Rgba8::rgb(140, 85, 33);
/// The vectors of how traffic moves seen from the aircraft.
pub(super) const RELATIVE: Rgba8 = Rgba8::rgb(64, 214, 92);
/// The half of a symbol off the scale that is not lit.
const UNLIT: Rgba8 = Rgba8::rgb(72, 76, 82);
/// Radius of the disc of an alert and of the white one behind what is picked out, and the dark
/// edge round either, pixels.
const ALERT_PX: f32 = 9.5;

const EDGE_PX: f32 = 1.8;
/// From the middle of a symbol to the letters above or beneath it, and between two lines.
const WORDS_PX: f32 = 13.6;
const LINES_PX: f32 = 3.0;
/// Where the line along the track begins and ends, from the middle of a symbol.
const AHEAD_PX: [f32; 2] = [10.5, 44.0];
/// How much smaller what stands back is: page 246 has its arrowheads 12 to 13 pixels long and
/// wide and its diamonds 13.5, with the same line.
const BACK: f32 = 0.85;

/// A closed line of a symbol that points up, from its middle.
type Outline<const N: usize> = [[f32; 2]; N];

/// The middle of the line round each symbol. Page 248 has the arrowhead on a chart, a pixel of
/// the display to a pixel, page 237 the diamond.
const DIAMOND: Outline<4> = [[0.0, -7.6], [7.6, 0.0], [0.0, 7.6], [-7.6, 0.0]];
const HEAD: Outline<4> = [[0.0, -7.6], [6.0, 6.6], [0.0, 4.0], [-6.0, 6.6]];
/// How wide that line and those of the trend are: the dark inside and the edge carry the sign.
const LINE_PX: f32 = 1.3;
/// The arrowhead on the disc of an alert.
const ALERT_HEAD: [Outline<4>; 2] = [
    [[0.0, -7.8], [6.8, 6.5], [0.0, 3.3], [-6.8, 6.5]],
    [[0.0, -5.6], [4.8, 4.5], [0.0, 2.2], [-4.8, 4.5]],
];
const BOX: [Outline<5>; 2] = [
    [
        [-6.9, 8.0],
        [-6.9, -8.0],
        [0.0, -8.0],
        [6.9, -8.0],
        [6.9, 8.0],
    ],
    [
        [-4.9, 6.0],
        [-4.9, -6.0],
        [0.0, -6.0],
        [4.9, -6.0],
        [4.9, 6.0],
    ],
];
const POINTED_BOX: [Outline<5>; 2] = [
    [
        [-6.5, 10.3],
        [-6.5, -4.1],
        [0.0, -10.3],
        [6.5, -4.1],
        [6.5, 10.3],
    ],
    [
        [-4.5, 8.3],
        [-4.5, -3.3],
        [0.0, -7.5],
        [4.5, -3.3],
        [4.5, 8.3],
    ],
];

/// Rate from which on a climb or descent is told, feet per minute.
const TREND_FPM: f64 = 500.0;

/// The line that says where traffic goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Vector {
    /// Along its track over the ground.
    Absolute,
    /// To where it will stand seen from the aircraft.
    Relative(Point),
}

/// How one aircraft is shown.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Mark<'a> {
    pub(crate) track: &'a TrafficTrack,
    /// It stands back behind another that is picked out, and is drawn smaller.
    pub(crate) back: bool,
    /// Where its track points on the screen, when it tells it.
    pub(crate) turned_rad: Option<f32>,
    pub(crate) vector: Option<Vector>,
    /// Its relative altitude and trend are written beside it.
    pub(crate) label: bool,
    /// Its name is written beneath it.
    pub(crate) ident: bool,
    /// The pilot has picked it out.
    pub(crate) chosen: bool,
    /// It is farther away than what is shown: this is only its direction, on the screen.
    pub(crate) off_scale: Option<f32>,
    /// It stands on a map or in a small window, whose letters are smaller.
    pub(crate) small: bool,
}

impl Mark<'_> {
    const fn selection_radius(&self) -> f32 {
        if self.small { 19.0 } else { 21.0 }
    }

    /// The heights of the letters of its altitude and of its name.
    const fn caps(&self) -> [f32; 2] {
        if self.small {
            [PageCaps::SMALL, PageCaps::UNIT]
        } else {
            [PageCaps::LABEL, PageCaps::SMALL]
        }
    }
}

/// Draws an aircraft at `at`.
pub(crate) fn draw(c: &mut Canvas<'_>, place: Point, mark: &Mark<'_>) {
    let at = pt(place.x.floor() + 0.5, place.y.floor() + 0.5);
    let vector_to = |to: Point| pt(to.x + at.x - place.x, to.y + at.y - place.y);
    let mark = &Mark {
        vector: mark.vector.map(|vector| match vector {
            Vector::Relative(to) => Vector::Relative(vector_to(to)),
            Vector::Absolute => vector,
        }),
        ..*mark
    };
    let colour = colour(mark);
    vector(c, at, mark, colour);
    if mark.chosen {
        c.disc(at, mark.selection_radius() + EDGE_PX, Theme::BLACK);
        c.disc(at, mark.selection_radius(), Theme::WHITE);
    }
    shape(c, at, mark, colour);
    words(c, at, mark, colour);
}

/// The points of an outline at a symbol, turned and as large as it is.
fn placed<const N: usize>(at: Point, mark: &Mark<'_>, outline: &Outline<N>) -> [Point; N] {
    let scale = if mark.back { BACK } else { 1.0 };
    let (sin, cos) = mark.turned_rad.unwrap_or(0.0).sin_cos();
    outline.map(|[x, y]| {
        let [x, y] = [x * scale, y * scale];
        pt(at.x + x * cos - y * sin, at.y + x * sin + y * cos)
    })
}

/// The symbol itself.
fn shape(c: &mut Canvas<'_>, at: Point, mark: &Mark<'_>, colour: Rgba8) {
    if mark.track.threat == Threat::Alert {
        alert(c, at, mark);
    } else if mark.track.traffic.vehicle {
        vehicle(c, at, mark, colour);
    } else {
        let sign = if mark.turned_rad.is_some() {
            HEAD
        } else {
            DIAMOND
        };
        let sign = placed(at, mark, &sign);
        // One that is no concern is dark inside, so that it shows over a chart full of lines.
        let is_near = mark.track.threat == Threat::Near;
        let inside = if is_near { colour } else { Theme::BLACK };
        c.outline(&sign, LINE_PX + 2.0 * EDGE_PX, Theme::BLACK);
        c.edged_polygon(&sign, inside, LINE_PX, colour);
    }
}

/// White with a dark edge on every ground: page 248 has it so on a light chart, and page 151
/// the aircraft itself on a white one.
const fn colour(mark: &Mark<'_>) -> Rgba8 {
    match mark.track.threat {
        Threat::Alert => Theme::YELLOW,
        Threat::Ground => GROUND,
        _ => Theme::WHITE,
    }
}

/// A yellow disc, with the arrowhead in it. Off the scale only the half toward the middle is
/// lit, as on page 230.
fn alert(c: &mut Canvas<'_>, at: Point, mark: &Mark<'_>) {
    c.disc(at, ALERT_PX + EDGE_PX, Theme::BLACK);
    if let Some(out) = mark.off_scale {
        c.disc(at, ALERT_PX, UNLIT);
        let lit: Vec<Point> = (0..=16_u8)
            .map(|step| {
                let turn = std::f32::consts::FRAC_PI_2 + f32::from(step) / 16.0 * PI;
                polar(at, ALERT_PX, out + turn)
            })
            .collect();
        c.polygon(&lit, Theme::YELLOW);
    } else {
        c.disc(at, ALERT_PX, Theme::YELLOW);
    }
    if mark.turned_rad.is_some() {
        let [outer, inner] = ALERT_HEAD;
        c.polygon(&placed(at, mark, &outer), Theme::BLACK);
        c.polygon(&placed(at, mark, &inner), Theme::YELLOW);
    }
}

/// A box on two pairs of wheels, pointed toward where it goes when that is known.
fn vehicle(c: &mut Canvas<'_>, at: Point, mark: &Mark<'_>, colour: Rgba8) {
    /// How far the wheels reach to the side, and the side of what is open in each.
    const REACH: f32 = 10.9;
    const OPEN: f32 = 2.0;
    let pointed = mark.turned_rad.is_some();
    let [outer, inner] = if pointed { POINTED_BOX } else { BOX };
    let (front, rear, open) = if pointed {
        (-2.7, 8.3, [0.5, 5.0])
    } else {
        (-5.9, 5.9, [-3.0, 3.0])
    };
    let block = |[left, right]: [f32; 2], [top, foot]: [f32; 2]| {
        let corners = [[left, top], [right, top], [right, foot], [left, foot]];
        placed(at, mark, &corners)
    };
    let wheels = block([-REACH, REACH], [front, rear]);
    let outer = placed(at, mark, &outer);
    c.outline(&wheels, 2.0 * EDGE_PX, Theme::BLACK);
    c.outline(&outer, 2.0 * EDGE_PX, Theme::BLACK);
    c.polygon(&wheels, colour);
    for x in [-7.9_f32, 7.9] {
        for y in open {
            let half = OPEN / 2.0;
            let hole = block([x - half, x + half], [y - half, y + half]);
            c.polygon(&hole, Theme::BLACK);
        }
    }
    c.polygon(&outer, colour);
    c.polygon(&placed(at, mark, &inner), Theme::BLACK);
}

fn vector(c: &mut Canvas<'_>, at: Point, mark: &Mark<'_>, colour: Rgba8) {
    match (mark.vector, mark.turned_rad) {
        (Some(Vector::Absolute), Some(turned)) => {
            let [from, to] = AHEAD_PX.map(|far| polar(at, far, turned));
            c.edged_line(from, to, 1.8, colour);
        }
        (Some(Vector::Relative(to)), _) => {
            c.line(
                at,
                to,
                2.2 + 2.0 * crate::unit::symbols::EDGE_PX,
                Theme::BLACK,
            );
            dashed(c, &[at, to], 2.2, RELATIVE);
        }
        _ => {}
    }
}

/// Relative altitude in hundreds of feet, above the symbol of what is above; the trend
/// beside it; and the name beneath.
fn words(c: &mut Canvas<'_>, at: Point, mark: &Mark<'_>, colour: Rgba8) {
    let [altitude, name] = mark.caps();
    let mut under = at.y + WORDS_PX;
    let hundreds = mark.track.above_ft.map(|above| (above / 100.0).round());
    if let Some(hundreds) = hundreds.filter(|_| mark.label) {
        let y = if hundreds >= 0.0 {
            at.y - WORDS_PX - altitude / 2.0
        } else {
            let y = under + altitude / 2.0;
            under += altitude + LINES_PX;
            y
        };
        let told = format!("{hundreds:+03.0}");
        letters(c, pt(at.x, y), bold(altitude, colour), &told);
    }
    if mark.label && mark.track.traffic.vs_fpm.abs() >= TREND_FPM {
        // Clear of the white disc of what is picked out.
        let aside = if mark.chosen {
            mark.selection_radius() + 8.0
        } else {
            16.5
        };
        let climbs = mark.track.traffic.vs_fpm > 0.0;
        trend(c, pt(at.x + aside, at.y), climbs, colour);
    }
    if mark.ident {
        let at = pt(at.x, under + name / 2.0);
        let ident = &mark.track.traffic.ident;
        letters(c, at, bold(name, colour), ident);
    }
}

/// Letters round `middle`, beginning on a whole pixel. The digits of a height are in the middle
/// and its `+` or `-` stands out to the left, as on pages 237 and 248. The edge hides the line
/// along the track and the rings.
fn letters(c: &mut Canvas<'_>, middle: Point, style: Text, text: &str) {
    let digits = text.trim_start_matches(['+', '-']);
    let right = middle.x + c.width(style, digits) / 2.0;
    let left = (right - c.width(style, text)).round();
    let foot = (middle.y + style.size / 2.0).round();
    c.rimmed_text(
        pt(left, foot - style.size / 2.0),
        style.left(),
        (1.6, Theme::BLACK),
        text,
    );
}

/// An arrow up or down: page 248.
fn trend(c: &mut Canvas<'_>, at: Point, climbs: bool, colour: Rgba8) {
    let up = if climbs { -1.0 } else { 1.0 };
    let tip = pt(at.x, at.y + up * 5.5);
    let head = [
        pt(at.x - 4.0, tip.y - up * 4.0),
        tip,
        pt(at.x + 4.0, tip.y - up * 4.0),
    ];
    let shaft = [pt(at.x, at.y - up * 5.5), tip];
    for part in [&shaft[..], &head] {
        c.path(part, LINE_PX + 2.0 * EDGE_PX, Theme::BLACK);
    }
    c.path(&shaft, LINE_PX, colour);
    c.path(&head, LINE_PX, colour);
}
