//! Gates in the sky along the way the needle leads.

use sim_glass::{Point, Rect, Rgba8, Theme, Ui, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::earth::{FEET_PER_NM, LatLon};
use sim3x_avionics::legs::{End, Path};
use sim3x_avionics::navdata::FixRole;
use sim3x_avionics::suite::fms::{ActiveLeg, FlightPhase, LegLine, PlanLeg};
use sim3x_avionics::suite::nav::{NavSource, SourceKind};

use super::super::act::Act;
use super::super::symbols;
use super::Scene;
use super::eye::Eye;

/// Distance between two gates, nautical miles.
const APART_NM: f64 = 0.5;
/// Gates shown on the way at its height, and the most shown off it.
const FEWEST: usize = 4;
const MOST: usize = 8;
/// Greatest width of a gate, feet.
const WIDE_FT: f64 = 700.0;
/// Half its height.
const HALF_TALL_FT: f64 = 100.0;
/// How thick its frame is, as a share of its height on the screen.
const THICK: f32 = 0.057;
/// A gate nearer than this fills the view and is left out, nautical miles.
const NEAREST_NM: f64 = 0.25;
/// Room between the last gate of a leg and the first of the next, nautical miles.
const JOIN_NM: f64 = 0.1;
/// Half the width of a localizer's full scale at the threshold, feet, and what a nautical
/// mile before it adds.
const LOCALIZER_FT: [f64; 2] = [350.0, 265.0];
/// Farthest from the runway a localizer's gates reach, nautical miles.
const LOCALIZER_NM: f64 = 18.0;

/// One gate.
#[derive(Debug, Clone, Copy)]
pub(super) struct Gate {
    /// Its middle on the Earth.
    pub(super) centre: LatLon,
    /// Height of its middle above mean sea level by the satellite receiver, feet.
    pub(super) altitude_ft: f64,
    /// True course through it, degrees.
    pub(super) course_deg: f64,
    pub(super) half_wide_ft: f64,
    pub(super) colour: Rgba8,
    /// Its corners point along the way: the aircraft has yet to meet it.
    pub(super) pointed: bool,
}

/// The altitude the pilot selected, as the satellite receiver measures it: the altimeter
/// may read another altitude than that. Without one the way goes on as high as it is.
fn selected_ft(suite: &Suite, eye: &Eye) -> f64 {
    let indicated = suite.flight.altitude_ft.unwrap_or(eye.altitude_ft);
    let selected = suite.selections.altitude_ft.unwrap_or(indicated);
    selected - indicated + eye.altitude_ft
}

/// The gates ahead, the nearest first.
pub(super) fn gates(suite: &Suite, eye: &Eye) -> Vec<Gate> {
    match (suite.nav.source, suite.nav.cdi.kind) {
        (NavSource::Gps, _) => along_plan(suite, eye),
        (NavSource::Vloc(_), SourceKind::Localizer) => along_localizer(suite, eye),
        // Along a radial there are none.
        (NavSource::Vloc(_), _) => Vec::new(),
    }
}

/// How many gates show the way to an aircraft `off` half gates away from it.
fn count(off: f64) -> usize {
    FEWEST.saturating_add(off.max(0.0) as usize).min(MOST)
}

/// Distances before the end of a leg its gates stand at, for an aircraft `ahead_nm`
/// before that end.
fn stations(ahead_nm: f64) -> impl Iterator<Item = f64> {
    let first = ((ahead_nm - NEAREST_NM) / APART_NM).floor();
    let gates = if first < 0.0 { 0 } else { first as u32 + 1 };
    (0..gates).map(move |gate| (first - f64::from(gate)) * APART_NM)
}

fn along_plan(suite: &Suite, eye: &Eye) -> Vec<Gate> {
    let fms = &suite.fms;
    let (Some(leg), Some(guidance)) = (&fms.leg, fms.guidance) else {
        return Vec::new();
    };
    let selected = selected_ft(suite, eye);
    let half_wide_ft = if guidance.phase == FlightPhase::Approach {
        WIDE_FT.min(guidance.full_scale_nm * FEET_PER_NM / 2.0) / 2.0
    } else {
        WIDE_FT / 2.0
    };
    let across_ft = guidance.across_nm.unwrap_or(0.0).abs() * FEET_PER_NM;
    let high = (selected - eye.altitude_ft).abs() / HALF_TALL_FT;
    let most = count((across_ft / half_wide_ft).max(high) - 1.0);
    let gates = ways(suite, leg).into_iter().flat_map(|way| {
        let gates = stations(way.before_nm);
        gates.filter_map(move |to_go| {
            let place = way.line.before_end(to_go)?;
            let index = way.line.index;
            let published = index.and_then(|index| fms.published_ft(index, place.at));
            let is_active = way.line.is_active;
            Some(Gate {
                centre: place.at,
                altitude_ft: published.map_or(selected, |ft| ft.min(selected)),
                course_deg: place.course_deg,
                half_wide_ft,
                colour: if is_active {
                    Theme::MAGENTA
                } else {
                    Theme::WHITE
                },
                pointed: is_active && across_ft > half_wide_ft,
            })
        })
    });
    gates.take(most).collect()
}

/// A leg gates stand along.
struct WayAhead {
    line: LegLine,
    /// How far before its end the gates begin, nautical miles.
    before_nm: f64,
}

/// Whether gates stand along a leg. Round a hold and a procedure turn, on a heading and along
/// a radial there are none.
const fn has_gates(leg: &PlanLeg) -> bool {
    let is_along = matches!(
        leg.leg().path(),
        Path::Start | Path::Direct | Path::Track | Path::Course { .. } | Path::Arc { .. }
    );
    is_along && !matches!(leg.leg().end(), End::Radial { .. })
}

/// The leg being flown and those behind it, up to the first that has no gates.
fn ways(suite: &Suite, active: &ActiveLeg) -> Vec<WayAhead> {
    let fms = &suite.fms;
    let held = fms.obs_deg().is_some();
    let lines = suite.plan_lines();
    let mut lines: Vec<&LegLine> = lines.iter().collect();
    lines.sort_by_key(|line| (!line.is_active, line.index));
    let mut ways = Vec::new();
    for line in lines {
        // No gates lead on behind a leg that is not flown.
        if line.is_unflown && (line.is_active || line.index > fms.active_index()) {
            break;
        }
        let leg = match line.index {
            _ if line.is_active => Some(&active.to),
            Some(index) if Some(index) > fms.active_index() => fms.plan.legs.get(index),
            _ => continue,
        };
        let Some(leg) = leg.filter(|leg| has_gates(leg)) else {
            break;
        };
        let mut line = line.clone();
        if held {
            // No gates lead beyond the point of a held course.
            line.pieces.truncate(1);
        }
        // The whole of a leg not yet flown is ahead. Where it starts the leg before has its
        // last gate.
        let ahead_nm = line.length_nm() + NEAREST_NM - JOIN_NM;
        let before_nm = line.to_go_nm.unwrap_or(ahead_nm);
        let is_last = held
            || leg.role() == FixRole::MissedApproachPoint
            || (line.is_active && fms.is_suspended());
        ways.push(WayAhead { line, before_nm });
        if is_last {
            break;
        }
    }
    ways
}

/// Down the localizer and the glide slope of the approach in the plan.
fn along_localizer(suite: &Suite, eye: &Eye) -> Vec<Gate> {
    let (Some(path), Some(right)) = (suite.fms.final_path, suite.nav.cdi.right) else {
        return Vec::new();
    };
    let place = eye.at.about(path.end, path.course_deg);
    let out_nm = -place.along_nm;
    if !(0.0..LOCALIZER_NM).contains(&out_nm) {
        return Vec::new();
    }
    let selected = selected_ft(suite, eye);
    let is_led_down = suite.nav.vdi.is_some_and(|vdi| vdi.up.is_some());
    let [at_threshold, a_mile] = LOCALIZER_FT;
    let half_wide = |nm: f64| WIDE_FT.min((at_threshold + a_mile * nm) / 2.0) / 2.0;
    let across_ft = place.across_nm.abs() * FEET_PER_NM;
    let pointed = across_ft > half_wide(out_nm) && right.abs() > 0.1;
    let most = count(across_ft / half_wide(out_nm) - 1.0);
    let gates = stations(out_nm).map(|to_go| {
        let path_ft = path.height_ft(to_go).filter(|_| is_led_down);
        Gate {
            centre: path.end.moved(path.course_deg + 180.0, to_go),
            altitude_ft: path_ft.map_or(selected, |ft| ft.min(selected)),
            course_deg: path.course_deg,
            half_wide_ft: half_wide(to_go),
            colour: Theme::GREEN,
            pointed,
        }
    });
    gates.take(most).collect()
}

impl Gate {
    /// Its four corners, `ahead_nm` farther along the way, from the upper left clockwise.
    fn corners(&self, eye: &Eye, ahead_nm: f64) -> Option<[Point; 4]> {
        let centre = self.centre.moved(self.course_deg, ahead_nm);
        let corner = |side: f64, up: f64| {
            let across = self.half_wide_ft / FEET_PER_NM;
            let at = centre.moved(self.course_deg + 90.0 * side, across);
            eye.place(at, self.altitude_ft + up * HALF_TALL_FT)
        };
        Some([
            corner(-1.0, 1.0)?,
            corner(1.0, 1.0)?,
            corner(1.0, -1.0)?,
            corner(-1.0, -1.0)?,
        ])
    }

    /// The frame as it appears, and its line's width: the nearer the thicker, as if it were
    /// a thing in the sky.
    fn frame(&self, eye: &Eye) -> Option<([Point; 4], f32)> {
        let corners = self.corners(eye, 0.0)?;
        let [top, .., foot] = corners;
        let tall = (top.x - foot.x).hypot(top.y - foot.y);
        Some((corners, (tall * THICK).clamp(2.0, 7.0)))
    }

    /// The arrowheads at the corners of its frame.
    fn heads(&self, eye: &Eye, corners: [Point; 4]) -> Vec<[Point; 3]> {
        let Some(tips) = self.corners(eye, 0.12).filter(|_| self.pointed) else {
            return Vec::new();
        };
        let heads = corners.into_iter().zip(tips).filter_map(|(corner, tip)| {
            let (dx, dy) = (tip.x - corner.x, tip.y - corner.y);
            let long = dx.hypot(dy);
            if long < 1.0 {
                return None;
            }
            // Long enough to show where they point, however near or far the gate.
            let size = long.clamp(7.0, 16.0) / long;
            let (dx, dy) = (dx * size, dy * size);
            Some([
                pt(corner.x + dx, corner.y + dy),
                pt(corner.x - dy * 0.35, corner.y + dx * 0.35),
                pt(corner.x + dy * 0.35, corner.y - dx * 0.35),
            ])
        });
        heads.collect()
    }
}

/// Draws the gates that lie ahead, the farthest first.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>, eye: &Eye) {
    let area = scene.at.area;
    let view = Rect::new(area.x - area.w, area.y - area.h, area.w * 3.0, area.h * 3.0);
    let gates = gates(scene.suite, eye);
    let seen = gates.iter().rev().filter_map(|gate| {
        let middle = eye.place(gate.centre, gate.altitude_ft)?;
        let (corners, width) = gate.frame(eye).filter(|_| view.contains(middle))?;
        Some((gate.colour, corners, width, gate.heads(eye, corners)))
    });
    let seen: Vec<_> = seen.collect();
    // The edge of one gate must not cover another.
    for (colour, corners, width, heads) in &seen {
        let edge = symbols::edge_colour(*colour);
        let edge_px = 2.0 * symbols::EDGE_PX;
        ui.canvas.outline(corners, width + edge_px, edge);
        for head in heads {
            ui.canvas.outline(head, edge_px, edge);
        }
    }
    for (colour, corners, width, heads) in &seen {
        ui.canvas.outline(corners, *width, *colour);
        for head in heads {
            ui.canvas.polygon(head, *colour);
        }
    }
}
