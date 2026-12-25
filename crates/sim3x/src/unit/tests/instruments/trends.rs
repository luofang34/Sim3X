//! What the instruments foretell: the airspeed and the heading in six seconds.

use sim_glass::{Point, Rect, Theme};

use sim3x_avionics::sensed::Sensed;

use super::super::painted::Shape;
use super::{Crew, faulty, full, layout};

/// How large the compass is, pixels.
const RADIUS: f32 = 134.5;

/// The magenta line right of the airspeed, from the middle: how far up it leads.
fn airspeed_trend(crew: &Crew) -> Option<f32> {
    let tape = layout().airspeed;
    let middle = layout().centre.y;
    let beside = Rect::new(tape.right() - 1.0, tape.y, 12.0, tape.h);
    let mut lines = crew.painted_in(beside, Theme::MAGENTA);
    lines.retain(|mark| mark.shape == Shape::Filled);
    let [line] = &lines[..] else {
        assert!(lines.is_empty(), "{lines:?}");
        return None;
    };
    // It stands wholly beside the coloured ranges, which end with the tape.
    assert!(line.at.iter().all(|at| at.x >= tape.right()));
    let ups: Vec<f32> = line.at.iter().map(|at| middle - at.y).collect();
    let [low, high] = [
        ups.iter().copied().fold(f32::MAX, f32::min),
        ups.iter().copied().fold(f32::MIN, f32::max),
    ];
    assert!(
        low.abs() < 0.1 || high.abs() < 0.1,
        "it begins at the speed"
    );
    Some(if high > 0.1 { high } else { low })
}

/// The airspeed goes from 90 knots by `rate` knots a second for ten seconds.
fn flown(crew: &mut Crew, rate: fn(&mut Sensed)) {
    crew.flier.fault = rate;
    crew.flier.fly(9.9);
    crew.pass(0.1);
}

/// Page 50: a vertical magenta line right of the coloured strip, whose end is the airspeed in
/// six seconds; none while the speed stays.
#[test]
fn a_magenta_line_leads_to_the_airspeed_in_six_seconds() {
    fn changing(sensed: &mut Sensed, rate: f64) {
        let since = sensed.uptime_s - 1_900.0;
        if let Some(air) = &mut sensed.air {
            air.ias_kt = 100.0 + rate * since;
        }
    }
    let mut crew = full();
    flown(&mut crew, |sensed| changing(sensed, 0.0));
    assert_eq!(airspeed_trend(&crew), None);
    // Two knots a second are twelve knots, and ten knots of the tape take forty pixels.
    let mut crew = full();
    flown(&mut crew, |sensed| changing(sensed, 2.0));
    let up = airspeed_trend(&crew).unwrap();
    assert!((up - 48.0).abs() < 2.0, "{up}");
    let mut crew = full();
    flown(&mut crew, |sensed| changing(sensed, -1.0));
    let up = airspeed_trend(&crew).unwrap();
    assert!((up + 24.0).abs() < 2.0, "{up}");
}

/// The direction of `at` from the middle of the compass, degrees clockwise from up, and its
/// distance.
fn on_card(at: Point) -> [f32; 2] {
    let centre = layout().compass;
    let (right, up) = (at.x - centre.x, centre.y - at.y);
    [right.atan2(up).to_degrees(), right.hypot(up)]
}

fn turn(sensed: &mut Sensed, right_dps: f64) {
    if let Some(attitude) = &mut sensed.attitude {
        attitude.turn_rate_dps = right_dps;
    }
}

/// The marks outside the card near its top, in the grey of its marks.
fn rate_marks(crew: &Crew) -> Vec<f32> {
    let mut found = Vec::new();
    for mark in crew.painted() {
        let ends = mark.at.iter().map(|at| on_card(*at)[1]);
        let nearest = ends.clone().fold(f32::MAX, f32::min);
        let long = ends.fold(f32::MIN, f32::max) - nearest;
        let [deg, _] = on_card(mark.middle());
        let outside = nearest > RADIUS + 1.0 && nearest < RADIUS + 10.0;
        if mark.shape == Shape::Filled && mark.at.len() == 4 && outside && long < 15.0 {
            found.push(deg);
        }
    }
    found.retain(|deg| deg.abs() < 40.0);
    found.sort_by(f32::total_cmp);
    found
}

/// Where the magenta line along the edge of the card ends, and whether an arrowhead is there.
fn rate_line(crew: &Crew) -> Option<(f32, bool)> {
    let marks = crew.painted();
    let mut magenta = marks.iter().filter(|mark| mark.colour == Theme::MAGENTA);
    let line = magenta
        .clone()
        .find(|mark| matches!(mark.shape, Shape::Arc(r) if (r - RADIUS).abs() < 1.0))?;
    let ends = [line.at[0], line.at[1]].map(|at| on_card(at)[0]);
    assert!(ends[0].abs() < 0.1, "it begins at the heading: {ends:?}");
    let head = magenta.any(|mark| {
        let corners = mark.at.iter().map(|at| on_card(*at));
        let mut far = corners.map(|[deg, r]| (deg - ends[1]).abs() < 6.0 && r > RADIUS - 12.0);
        mark.shape == Shape::Filled && mark.at.len() == 3 && far.all(|near| near)
    });
    Some((ends[1], head))
}

/// Page 73: marks at half and at standard rate, which is three degrees a second, to the left
/// and to the right of the heading; the end of the line is the heading in six seconds, and
/// beyond four degrees a second it has an arrowhead.
#[test]
fn the_rate_of_turn_leads_to_the_heading_in_six_seconds() {
    type Case = (fn(&mut Sensed), f32, bool);
    let cases: [Case; 6] = [
        (|sensed| turn(sensed, 3.0), 18.0, false),
        (|sensed| turn(sensed, -3.0), -18.0, false),
        (|sensed| turn(sensed, 1.5), 9.0, false),
        (|sensed| turn(sensed, 3.9), 23.4, false),
        (|sensed| turn(sensed, 4.2), 24.0, true),
        (|sensed| turn(sensed, -4.2), -24.0, true),
    ];
    for (rate, end, arrow) in cases {
        let crew = faulty(rate);
        let marks = rate_marks(&crew);
        assert_eq!(marks.len(), 4, "{marks:?}");
        for (deg, at) in marks.into_iter().zip([-18.0, -9.0, 9.0, 18.0]) {
            assert!((deg - at).abs() < 0.2, "{deg} for {at}");
        }
        let (deg, head) = rate_line(&crew).unwrap();
        // Beyond four degrees a second the end foretells nothing.
        assert!((deg - end).abs() < if arrow { 2.0 } else { 0.2 }, "{deg}");
        assert_eq!(head, arrow, "{end}");
    }
    assert_eq!(rate_line(&faulty(|sensed| turn(sensed, 0.0))), None);
}
