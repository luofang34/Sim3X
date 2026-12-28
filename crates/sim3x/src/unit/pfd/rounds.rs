//! The flight instruments as round gauges: airspeed, altimeter, turn rate and vertical speed
//! round the attitude indicator, after the picture the maker shows of this presentation.
//!
//! A pointer passes over the figures and the names of its scale, as it does there: it is
//! read at its tip, and what it hides is known from the figures beside it.

use std::f32::consts::{FRAC_PI_2, PI};

use sim_glass::{
    Align, Canvas, FlightCaps, GroupId, LayerId, PageCaps, Point, Rect, Rgba8, Theme, Ui, polar, pt,
};

use sim3x_avionics::aircraft::SpeedMarks;

use super::super::act::Act;
use super::super::drum::{self, Window};
use super::super::style::{FACE, PLATE_EDGE, bold, flight};
use super::airspeed::{self, ALIVE_KT, OVER_COLOUR, OVER_WHITE, RESTS_KT};
use super::corners::{self, ROUND, SHARP};
use super::{Layout, Scene, altitude, slip, vertical};

/// How far the gauges stand left and right of the aircraft symbol where there is room, and
/// what the plates at their corners leave free at the edge of the pane.
const ASIDE: f32 = 387.0;
const FREE: f32 = 17.0;
/// Radius of the upper gauges and of the lower ones.
const LARGE: f32 = 133.0;
const SMALL: f32 = 123.0;
/// Half the way from the plate above a gauge to the one beneath it: they stand at its outer
/// upper and lower corner.
const ENDS: f32 = 142.0;
/// Radii between which the coloured ranges of the airspeed lie, and inside them that of the
/// flaps.
const RANGE: [f32; 2] = [121.0, 130.0];
const FLAPS: [f32; 2] = [113.0, 121.0];
/// The first and the last airspeed of the scale, knots, and how many degrees a knot takes.
const SPEEDS_KT: [f64; 2] = [30.0, 190.0];
const DEG_PER_KT: f64 = 2.0;
/// The airspeed the scale has at its top, where it has no marks.
const TOP_KT: f64 = 20.0;
/// How long and how wide the long marks are.
const LONG: [f32; 2] = [20.0, 4.4];

/// How far the gauges stand left and right of the aircraft symbol.
fn aside(at: &Layout) -> f32 {
    (at.area.w / 2.0 - ENDS - FREE).min(ASIDE)
}

/// A gauge.
#[derive(Clone, Copy)]
struct Dial {
    centre: Point,
    radius: f32,
}

impl Dial {
    fn face(&self, ui: &mut Ui<'_, '_, Act>) {
        ui.canvas.disc(self.centre, self.radius, FACE);
    }

    /// Letters `text` this far below the centre.
    fn named(&self, ui: &mut Ui<'_, '_, Act>, down: f32, size: f32, text: &str) {
        let at = pt(self.centre.x, self.centre.y + down);
        ui.canvas.text(at, flight(size, Theme::WHITE), text);
    }

    /// Letters how much a figure of the scale stands for, this far below the centre.
    fn times(&self, ui: &mut Ui<'_, '_, Act>, down: f32, text: &str) {
        let at = pt(self.centre.x, self.centre.y + down);
        // The face of the instruments lacks the sign.
        let sign = bold(PageCaps::UNIT, Theme::WHITE);
        let rest = flight(FlightCaps::UNIT, Theme::WHITE);
        ui.canvas
            .runs(at, Align::Centre, &[(sign, "×"), (rest, text)]);
    }

    /// A mark at the rim, `long` and `wide`.
    fn mark(&self, ui: &mut Ui<'_, '_, Act>, angle: f32, [long, wide]: [f32; 2]) {
        let outer = self.radius - 1.0;
        self.stroke(ui, angle, [outer - long, outer], wide);
    }

    /// The same between two radii.
    fn stroke(&self, ui: &mut Ui<'_, '_, Act>, angle: f32, along: [f32; 2], wide: f32) {
        let [from, to] = along.map(|radius| polar(self.centre, radius, angle));
        ui.canvas.edged_line(from, to, wide, Theme::WHITE);
    }

    /// Letters a figure of the scale.
    fn figure(&self, ui: &mut Ui<'_, '_, Act>, (angle, radius): (f32, f32), size: f32, text: &str) {
        let style = flight(size, Theme::WHITE);
        ui.canvas
            .text(polar(self.centre, radius, angle), style, text);
    }

    /// The pointer, from the hub almost to the rim.
    fn hand(&self, ui: &mut Ui<'_, '_, Act>, angle: f32) {
        ui.canvas.placed(self.centre, angle, |c| {
            let bar = Rect::new(-5.5, 13.0 - self.radius, 11.0, self.radius - 13.0);
            c.fill(bar.inset(-1.8), Theme::BLACK);
            c.fill(bar, Theme::WHITE);
        });
        ui.canvas.disc(self.centre, 14.0, Theme::BLACK);
    }

    /// Draws `mark` at the rim: its edge of the scale is at 0, and the scale to the right.
    fn at_rim(&self, ui: &mut Ui<'_, '_, Act>, angle: f32, mark: impl FnOnce(&mut Canvas<'_>)) {
        let rim = polar(self.centre, self.radius + 2.0, angle);
        ui.canvas.placed(rim, angle + FRAC_PI_2, mark);
    }

    /// The square whose cross says that the gauge has no data.
    fn square(&self) -> Rect {
        Rect::centred(self.centre, 1.4 * self.radius, 1.4 * self.radius)
    }

    /// Crosses out the gauge, with `words` over the cross.
    fn failed(&self, ui: &mut Ui<'_, '_, Act>, words: &str) {
        airspeed::crossed(ui, self.square(), ("", FlightCaps::LABEL));
        ui.canvas.layer(LayerId::Failure);
        let plate = Rect::centred(self.centre, 92.0, 40.0);
        ui.canvas.fill(plate, Theme::BLACK);
        let style = flight(FlightCaps::LABEL, Theme::YELLOW);
        ui.lines(plate.inset(3.0), words, style);
        ui.canvas.layer(LayerId::Annunciation);
    }

    /// Where a tape would stand whose plates are those of this gauge: at its `side`.
    fn between_plates(&self, side: f32) -> Rect {
        let middle = pt(self.centre.x + side * 89.0, self.centre.y);
        Rect::centred(middle, 98.0, 2.0 * ENDS)
    }
}

/// Where the tape of the airspeed would stand, between the plates of its gauge.
pub(super) fn airspeed_tape(scene: &Scene<'_>) -> Rect {
    let upper = scene.at.centre;
    let dial = Dial {
        centre: pt(upper.x - aside(&scene.at), upper.y),
        radius: LARGE,
    };
    dial.between_plates(-1.0)
}

pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>) {
    ui.canvas.layer(LayerId::Tapes);
    let (upper, lower) = (scene.at.centre, scene.at.compass);
    let aside = aside(&scene.at);
    let dial = |x: f32, y: f32, radius: f32| Dial {
        centre: pt(x, y),
        radius,
    };
    airspeed(ui, scene, dial(upper.x - aside, upper.y, LARGE));
    altimeter(ui, scene, dial(upper.x + aside, upper.y, LARGE));
    turn(ui, scene, dial(lower.x - aside, lower.y, SMALL));
    climb(ui, scene, dial(lower.x + aside, lower.y, SMALL));
    let beside_the_altimeter = upper.x + aside - LARGE - 12.0;
    vertical::deviation(ui, scene, beside_the_altimeter, false);
    ui.canvas.layer(LayerId::Annunciation);
}

fn airspeed(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>, dial: Dial) {
    let suite = scene.suite;
    let speeds = &suite.aircraft.speeds;
    let unit = suite.aircraft.speed_unit;
    let factor = if unit == sim3x_avionics::aircraft::SpeedUnit::KilometresPerHour {
        2.0
    } else {
        1.0
    };
    let angle = |kt: f64| ((unit.of_kt(kt) / factor - TOP_KT) * DEG_PER_KT).to_radians() as f32;
    dial.face(ui);
    ranges(ui, &dial, speeds, &angle);
    let [first, last] = SPEEDS_KT;
    let steps = ((last - first) / 5.0) as u8;
    for step in 0..=steps {
        let value = first + f64::from(step) * 5.0;
        let kt = unit.to_kt(value * factor);
        speed_mark(ui, &dial, speeds, (kt, angle(kt)), step % 2 == 0);
        if value % 20.0 == 0.0 {
            let place = (angle(kt), 92.0);
            dial.figure(
                ui,
                place,
                FlightCaps::MARK,
                &format!("{:.0}", value * factor),
            );
        }
    }
    let [first, last] = [first, last].map(|n| unit.to_kt(n * factor));
    let red = angle(speeds.never_exceed_kt);
    let [inner, outer] = [103.0, 132.0].map(|radius| polar(dial.centre, radius, red));
    ui.canvas.line(inner, outer, 5.0, Theme::RED);
    dial.named(ui, -57.5, FlightCaps::UNIT, unit.label());
    dial.named(ui, -33.0, FlightCaps::LABEL, "AIRSPEED");
    for flag in &suite.aircraft.flags {
        let tip = polar(dial.centre, dial.radius + 0.5, angle(flag.kt));
        airspeed::lettered(ui, tip, angle(flag.kt), flag.letter);
    }
    let plates = dial.between_plates(-1.0);
    airspeed::ends(ui, scene, plates, false);
    let Some(air) = suite.sensed.air else {
        return dial.failed(ui, "AIRSPEED\nFAIL");
    };
    if let Some(kt) = airspeed::held_kt(suite) {
        let shown = kt.clamp(first, last);
        dial.at_rim(ui, angle(shown), altitude::bug_mark);
        airspeed::held_figure(ui, scene, plates, kt);
    }
    // Slower than the scale begins, the airspeed is not known.
    let shown = if air.ias_kt < ALIVE_KT {
        RESTS_KT
    } else {
        air.ias_kt.min(last + 5.0)
    };
    dial.hand(ui, angle(shown));
}

/// The coloured ranges of the airspeed. Where the flaps alone keep the aircraft flying,
/// white has the whole width.
fn ranges(ui: &mut Ui<'_, '_, Act>, dial: &Dial, speeds: &SpeedMarks, angle: &impl Fn(f64) -> f32) {
    let mut band = |[from, to]: [f64; 2], [inner, outer]: [f32; 2], colour| {
        let sweep = [angle(from), angle(to) - angle(from)];
        let middle = (inner + outer) / 2.0;
        ui.canvas
            .arc(dial.centre, middle, sweep, outer - inner, colour);
    };
    let [slow, clean] = [speeds.stall_flaps_kt, speeds.stall_clean_kt];
    let [rough, never] = [speeds.rough_air_kt, speeds.never_exceed_kt];
    band([clean, rough], RANGE, Theme::DARK_GREEN);
    band([rough, never], RANGE, Theme::YELLOW);
    band([slow, clean], RANGE, Theme::WHITE);
    band([slow, speeds.full_flaps_kt], FLAPS, Theme::WHITE);
}

/// A mark of the airspeed's scale: across a coloured range it lightens the colour, and
/// darkens the white, as on the tape.
fn speed_mark(
    ui: &mut Ui<'_, '_, Act>,
    dial: &Dial,
    speeds: &SpeedMarks,
    (kt, angle): (f64, f32),
    long: bool,
) {
    let wide = if long { LONG[1] } else { 3.4 };
    let flaps = (speeds.stall_flaps_kt..=speeds.full_flaps_kt).contains(&kt);
    let coloured = (speeds.stall_flaps_kt..=speeds.never_exceed_kt).contains(&kt);
    let slow = coloured && kt < speeds.stall_clean_kt;
    let [inside, rim] = [FLAPS[0], RANGE[1]];
    let mut across = |along: [f32; 2], on: Option<Rgba8>| match on {
        None => dial.stroke(ui, angle, along, wide),
        Some(colour) => {
            let [from, to] = along.map(|radius| polar(dial.centre, radius, angle));
            ui.canvas.line(from, to, wide, colour);
        }
    };
    if long {
        across([inside - 4.5, inside], None);
        across(FLAPS, flaps.then_some(OVER_WHITE));
    }
    let over = if slow { OVER_WHITE } else { OVER_COLOUR };
    across([RANGE[0], rim], coloured.then_some(over));
}

fn altimeter(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>, dial: Dial) {
    let suite = scene.suite;
    let angle = |ft: f64| (ft.rem_euclid(1_000.0) * 0.36).to_radians() as f32;
    dial.face(ui);
    for step in 0..50_u8 {
        let at = angle(f64::from(step) * 20.0);
        let long = step % 5 == 0;
        dial.mark(ui, at, if long { LONG } else { [10.0, 3.4] });
        // The readout stands where 4 and 6 would.
        let hundreds = step / 5;
        if long && ![4, 6].contains(&hundreds) {
            let text = hundreds.to_string();
            dial.figure(ui, (at, 92.5), FlightCaps::TAPE, &text);
        }
    }
    dial.times(ui, -57.5, "100 FEET");
    dial.named(ui, -33.0, FlightCaps::LABEL, "ALTITUDE");
    if let Some(ft) = suite.selections.minimums_ft {
        let colour = altitude::minimums_colour(suite);
        let near = suite
            .flight
            .altitude_ft
            .is_some_and(|now| (now - ft).abs() < 500.0);
        if near {
            dial.at_rim(ui, angle(ft), |c| altitude::minimums_mark(c, colour));
        }
    }
    let plates = dial.between_plates(1.0);
    vertical::target(ui, scene, plates);
    altitude::ends(ui, scene, plates, false);
    let Some(ft) = suite.flight.altitude_ft else {
        return dial.failed(ui, "ALTITUDE\nFAIL");
    };
    if let Some(selected) = suite.selections.altitude_ft {
        dial.at_rim(ui, angle(selected), altitude::bug_mark);
    }
    dial.hand(ui, angle(ft));
    readout(ui, dial.centre, ft);
}

/// The altitude in figures beneath the hub.
fn readout(ui: &mut Ui<'_, '_, Act>, centre: Point, ft: f64) {
    let place = |right: f32, down: f32| pt(centre.x + right, centre.y + 50.0 + down);
    let ([left, split, right], [head, tail]) = ([-43.0, 28.5, 67.5], [26.0, 42.5]);
    let body = corners::outline(&[
        (place(left, -head), ROUND),
        (place(split, -head), SHARP),
        (place(split, -tail), ROUND),
        (place(right, -tail), ROUND),
        (place(right, tail), ROUND),
        (place(split, tail), ROUND),
        (place(split, head), SHARP),
        (place(left, head), ROUND),
    ]);
    ui.canvas
        .edged_polygon(&body, Theme::BLACK, 1.5, PLATE_EDGE);
    let style = flight(FlightCaps::DIAL, Theme::WHITE).of(GroupId::Altitude);
    let from = place(left, 1.0 - head);
    let last = place(split + 0.5, 1.0 - tail);
    drum::altitude(
        ui.canvas,
        Rect::new(from.x, from.y, split - left, 2.0 * head - 2.0),
        &Window {
            at: Rect::new(last.x, last.y, right - split - 1.5, 2.0 * tail - 2.0),
            ground: Theme::BLACK,
            shade_px: 12.0,
        },
        [style, style.sized(FlightCaps::READOUT)],
        ft,
    );
}

fn turn(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>, dial: Dial) {
    dial.face(ui);
    let Some(attitude) = scene.suite.sensed.attitude else {
        return airspeed::crossed(ui, dial.square(), ("", FlightCaps::MARK));
    };
    // At the standard rate, three degrees a second, the wing is at the lower long mark.
    for (deg, size) in [
        (0.0_f32, [21.0, 6.0]),
        (15.0, [12.0, 4.0]),
        (30.0, [21.0, 6.0]),
    ] {
        for side in [-1.0, 1.0] {
            dial.mark(ui, side * (90.0 + deg).to_radians(), size);
        }
    }
    dial.named(ui, -53.0, FlightCaps::LABEL, "TURN RATE");
    dial.named(ui, 38.0, FlightCaps::UNIT, "NO PITCH");
    dial.named(ui, 52.0, FlightCaps::UNIT, "INFORMATION");
    dial.named(ui, 112.0, FlightCaps::UNIT, "2 MIN");
    let tube = Rect::centred(pt(dial.centre.x, dial.centre.y + 78.0), 122.0, 26.0);
    slip::ball(ui, &attitude, tube);
    let tip = (attitude.turn_rate_dps * 10.0).clamp(-45.0, 45.0) as f32;
    ui.canvas.placed(dial.centre, tip.to_radians(), aeroplane);
}

/// The aeroplane of the turn rate, seen from behind.
fn aeroplane(c: &mut Canvas<'_>) {
    c.edged_line(pt(0.0, -44.0), pt(0.0, -14.0), 4.5, Theme::WHITE);
    let mut shape = vec![pt(-97.0, 2.0), pt(-17.0, 5.0)];
    let round = (0..=8_u8).map(|step| (f32::from(step) / 8.0 - 0.5) * PI);
    shape.extend(round.map(|angle| polar(pt(0.0, 1.0), 16.5, angle)));
    shape.extend([
        pt(17.0, 5.0),
        pt(97.0, 2.0),
        pt(97.0, 4.5),
        pt(14.0, 14.0),
        pt(0.0, 17.5),
        pt(-14.0, 14.0),
        pt(-97.0, 4.5),
    ]);
    c.edged_polygon(&shape, Theme::WHITE, 1.4, Theme::BLACK);
}

/// Where a vertical speed lies on its scale, radians clockwise from up: it begins at the
/// left and is closer beyond a thousand feet per minute.
fn climb_angle(fpm: f64) -> f32 {
    let size = fpm.abs().min(2_000.0);
    let deg = size.min(1_000.0) * 0.09 + (size - 1_000.0).max(0.0) * 0.072;
    (deg.copysign(fpm) - 90.0).to_radians() as f32
}

fn climb(ui: &mut Ui<'_, '_, Act>, scene: &Scene<'_>, dial: Dial) {
    let suite = scene.suite;
    dial.face(ui);
    for hundreds in -20..=20_i8 {
        let size = match hundreds.unsigned_abs() {
            10 | 20 => LONG,
            5 | 15 => [12.0, 4.0],
            0..=9 => [6.0, 2.8],
            _ => continue,
        };
        dial.mark(ui, climb_angle(f64::from(hundreds) * 100.0), size);
    }
    let ends = [-2_000.0, 2_000.0].map(climb_angle);
    let [down, up] = ends;
    let between = [up, down + 2.0 * PI - up];
    ui.canvas
        .arc(dial.centre, 112.0, between, 3.0, Theme::WHITE);
    for (fpm, text) in [(1_000.0, "1"), (2_000.0, "2")] {
        for sign in [-1.0, 1.0] {
            let place = (climb_angle(sign * fpm), 84.0);
            dial.figure(ui, place, FlightCaps::VALUE, text);
        }
    }
    for (sign, text) in [(-1.0_f32, "UP"), (1.0, "DN")] {
        way(ui, &dial, sign);
        let at = pt(dial.centre.x - 66.0, dial.centre.y + sign * 22.0);
        ui.canvas
            .text(at, flight(FlightCaps::UNIT, Theme::WHITE), text);
    }
    dial.times(ui, -55.5, "1000 FPM");
    dial.named(ui, -32.0, FlightCaps::LABEL, "VERTICAL");
    dial.named(ui, 31.0, FlightCaps::LABEL, "SPEED");
    let Some(air) = suite.sensed.air else {
        return airspeed::crossed(ui, dial.square(), ("", FlightCaps::MARK));
    };
    if let Some(fpm) = vertical::held_fpm(suite) {
        dial.at_rim(ui, climb_angle(fpm), altitude::bug_mark);
        let top = dial.centre.y - dial.radius - vertical::HELD_H - 3.0;
        let left = dial.centre.x - vertical::HELD_W / 2.0;
        let plate = Rect::new(left, top, vertical::HELD_W, vertical::HELD_H);
        vertical::held_on(ui, plate, true, fpm);
    }
    dial.hand(ui, climb_angle(air.vs_fpm));
    if let Some(fpm) = vertical::required_fpm(suite) {
        let rim = polar(dial.centre, dial.radius - 2.0, climb_angle(fpm));
        let inward = climb_angle(fpm) + FRAC_PI_2;
        ui.canvas.placed(rim, inward, |c| {
            vertical::chevron(c, pt(0.0, 0.0), [7.0, 7.0]);
        });
    }
}

/// The arrow from rest toward up or down.
fn way(ui: &mut Ui<'_, '_, Act>, dial: &Dial, sign: f32) {
    let along = |deg: f32, radius: f32| {
        let angle = -FRAC_PI_2 - sign * deg.to_radians();
        polar(dial.centre, radius, angle)
    };
    let stem: Vec<_> = (0..=4_u8)
        .map(|step| along(12.0 + 2.0 * f32::from(step), 88.0))
        .collect();
    ui.canvas.path(&stem, 3.0, Theme::WHITE);
    let head = [along(27.0, 88.0), along(19.5, 93.0), along(19.5, 83.0)];
    ui.canvas.polygon(&head, Theme::WHITE);
}
