//! Where on the display things stand: to which side, above what, and which way they point.

use sim_glass::{Point, Rect, Rgba8, Theme, pt};

use sim3x_avionics::Command;
use sim3x_avionics::command::{NavCommand, RadioCommand, Select, TunerId};
use sim3x_avionics::demo::{VARIATION_DEG, VOR_KHZ};
use sim3x_avionics::sensed::{Sensed, Traffic};
use sim3x_avionics::suite::afcs::{AfcsKey, Lateral};
use sim3x_avionics::suite::nav::NavSource;

use super::super::album::instruments::approaching;
use super::super::painted::{Mark, Shape};
use super::{Crew, faulty, follow_localizer, full, hold_attitude, layout, set_up};

/// The two ends of the line of the horizon, the left one first: the longest white line.
fn horizon(crew: &Crew) -> [Point; 2] {
    // It reaches beyond the display at both ends.
    let painted = crew.painted().into_iter();
    let lines = painted.filter(|mark| {
        mark.shape == Shape::Stroke && mark.at.len() == 2 && mark.colour == Theme::WHITE
    });
    let long = |mark: &Mark| (mark.at[0].x - mark.at[1].x).hypot(mark.at[0].y - mark.at[1].y);
    let line = lines.max_by(|a, b| long(a).total_cmp(&long(b))).unwrap();
    let mut ends = [line.at[0], line.at[1]];
    ends.sort_by(|a, b| a.x.total_cmp(&b.x));
    ends
}

/// The corners of the broad bands of the sky, which are blue, or of the ground, which are
/// brown.
fn bands(crew: &Crew, sky: bool) -> Vec<Point> {
    let mut marks = crew.painted();
    let wide = |mark: &Mark| {
        let across = mark.at.iter().map(|at| at.x);
        // Every bar and page is narrower than the screen, which has 1280 pixels.
        across.clone().fold(f32::MIN, f32::max) - across.fold(f32::MAX, f32::min) > 1_300.0
    };
    marks.retain(|mark| {
        let [red, blue] = [mark.colour.r, mark.colour.b];
        let coloured = if sky { blue > red } else { red > blue };
        mark.shape == Shape::Filled && mark.at.len() == 4 && wide(mark) && coloured
    });
    marks.into_iter().flat_map(|mark| mark.at).collect()
}

/// From the seat the ground stands higher on the side of the lower wing, and the sky is
/// above it.
#[test]
fn the_sky_is_over_the_ground_and_the_horizon_rises_toward_the_lower_wing() {
    for (terrain, right_wing_down_deg) in [
        (false, 0.0),
        (false, 20.0),
        (false, -35.0),
        (true, 20.0),
        (true, -35.0),
    ] {
        let mut crew = full();
        set_up(&mut crew, |pfd| pfd.synthetic_vision = terrain);
        hold_attitude(&mut crew, right_wing_down_deg, 0.0);
        let [left, right] = horizon(&crew);
        let rises = f64::from((left.y - right.y).atan2(right.x - left.x)).to_degrees();
        assert!((rises - right_wing_down_deg).abs() < 0.5, "{rises}");
        let [sky, ground] = [true, false].map(|sky| bands(&crew, sky));
        assert!(!sky.is_empty() && !ground.is_empty(), "{terrain}");
        let line = |at: &Point| height_of(at.x, [left, right]);
        assert!(sky.iter().all(|corner| corner.y < line(corner) + 0.5));
        assert!(ground.iter().all(|corner| corner.y > line(corner) - 0.5));
        // The scale beside the symbol of the aircraft is banked as much.
        let scale = Rect::centred(layout().centre, 170.0, 170.0);
        let mut steps = crew.painted_in(scale, Theme::WHITE);
        steps.retain(|mark| mark.shape == Shape::Stroke && mark.at.len() == 2);
        steps.retain(|mark| (mark.at[1].x - mark.at[0].x).abs() > 20.0);
        assert!(steps.len() > 4, "{}", steps.len());
        for step in steps {
            let [from, to] = [step.at[0], step.at[1]];
            let rise = f64::from((from.y - to.y) / (to.x - from.x)).atan();
            let rises = rise.to_degrees();
            assert!((rises - right_wing_down_deg).abs() < 0.5, "a step {rises}");
        }
    }
}

/// How high the line through two places is at `x`.
fn height_of(x: f32, [left, right]: [Point; 2]) -> f32 {
    left.y + (right.y - left.y) * (x - left.x) / (right.x - left.x)
}

/// How far the diamond of `colour` on the deviation scale stands above its middle, pixels.
fn diamond(crew: &Crew, colour: Rgba8) -> f32 {
    let at = layout();
    let middle = pt(at.altitude.x - 17.0, at.centre.y);
    let mut marks = crew.painted_in(Rect::centred(middle, 26.0, 200.0), colour);
    marks.retain(|mark| mark.at.len() == 4 && mark.at[0].y != mark.at[1].y);
    let [mark] = &marks[..] else {
        panic!("one diamond: {marks:?}");
    };
    middle.y - mark.middle().y
}

/// The symbol is the path and the middle of the scale the aircraft.
#[test]
fn the_path_down_is_above_the_middle_while_the_aircraft_is_below_it() {
    // Five miles before the middle of a runway of a mile, whose elevation is 50 feet, a path
    // of three degrees to its threshold is about 1500 feet high.
    for (key, colour) in [("R09", Theme::MAGENTA), ("I09", Theme::GREEN)] {
        let above = |altitude_ft: f64| {
            let mut crew = approaching(key, 5.0, 0.0, altitude_ft);
            if key == "I09" {
                follow_localizer(&mut crew);
            }
            diamond(&crew, colour)
        };
        let (below, over) = (above(1_350.0), above(1_650.0));
        assert!(below > 5.0, "{key} from below: {below}");
        assert!(over < -5.0, "{key} from above: {over}");
    }
}

/// An aircraft `right_deg` of the nose, two miles off and `above_ft` higher.
fn traffic(sensed: &mut Sensed, right_deg: f64, above_ft: f64) {
    let Some(fix) = sensed.gps else { return };
    let heading = sensed.attitude.and_then(|attitude| attitude.heading_deg);
    let nose = heading.unwrap_or_default() + VARIATION_DEG;
    sensed.traffic = Some(vec![Traffic {
        at: fix.at.moved(nose + right_deg, 2.0),
        altitude_ft: sensed.air.map(|air| air.pressure_alt_ft + above_ft),
        track_deg: Some(fix.track_deg),
        ground_speed_kt: 110.0,
        ..Traffic::default()
    }]);
}

#[test]
fn traffic_is_seen_on_the_side_it_is_on_and_as_high_as_it_flies() {
    type Fault = fn(&mut Sensed);
    let cases: [(Fault, bool, bool); 2] = [
        (|sensed| traffic(sensed, 10.0, 900.0), true, true),
        (|sensed| traffic(sensed, -10.0, -900.0), false, false),
    ];
    for (fault, right, high) in cases {
        let mut crew = full().over_ground();
        set_up(&mut crew, |pfd| pfd.flight_path_marker = false);
        crew.flier.fault = fault;
        hold_attitude(&mut crew, 0.0, 0.0);
        let line = horizon(&crew);
        let [at] = symbols(&mut crew)[..] else {
            panic!("one symbol");
        };
        assert_eq!(at.x > layout().centre.x, right, "{at:?}");
        assert_eq!(at.y < height_of(at.x, line), high, "{at:?}");
    }
}

/// The places of the white symbols of traffic.
fn symbols(crew: &mut Crew) -> Vec<Point> {
    let drawn = |crew: &Crew| {
        let mut marks = crew.painted_in(layout().between_tapes(), Theme::WHITE);
        marks.retain(|mark| mark.shape == Shape::Filled && mark.at.len() == 4);
        // They stand on a corner.
        marks.retain(|mark| (mark.at[0].x - mark.at[2].x).abs() < 0.1);
        marks
    };
    let mut marks = drawn(crew);
    set_up(crew, |pfd| pfd.traffic = false);
    let others = drawn(crew);
    marks.retain(|mark| !others.contains(mark));
    marks.iter().map(Mark::middle).collect()
}

/// What flies as high as the aircraft lies on the horizon, on either side of the nose and in
/// a bank to either side.
#[test]
fn what_is_outside_is_banked_with_the_horizon() {
    type Fault = fn(&mut Sensed);
    let sides: [Fault; 2] = [
        |sensed| traffic(sensed, 7.0, 0.0),
        |sensed| traffic(sensed, -7.0, 0.0),
    ];
    for fault in sides {
        for right_wing_down_deg in [30.0, -30.0] {
            let mut crew = full().over_ground();
            crew.flier.fault = fault;
            hold_attitude(&mut crew, right_wing_down_deg, 0.0);
            let line = horizon(&crew);
            let [at] = symbols(&mut crew)[..] else {
                panic!("one symbol");
            };
            let off = at.y - height_of(at.x, line);
            assert!(off.abs() < 3.0, "{right_wing_down_deg}: {off} at {at:?}");
        }
    }
}

/// Which side of the word the arrow on the plate of a traffic alert is, right of it or not.
fn arrow_is_right(fault: fn(&mut Sensed)) -> bool {
    let mut crew = full().over_ground();
    crew.flier.fault = fault;
    crew.pass(7.0);
    let word = crew.words("TRAFFIC")[0].middle();
    let plate = Rect::centred(word, 130.0, 18.0);
    let ink = [Theme::BLACK, Theme::WHITE].map(|ink| crew.painted_in(plate, ink));
    let mut heads = ink.concat();
    heads.retain(|mark| mark.shape == Shape::Filled && mark.at.len() == 3);
    let [head] = &heads[..] else {
        panic!("one arrow: {heads:?}");
    };
    head.middle().x > word.x
}

#[test]
fn the_arrow_of_a_traffic_alert_is_on_the_side_the_traffic_is_on() {
    fn beside(sensed: &mut Sensed, right_deg: f64) {
        traffic(sensed, right_deg, 100.0);
        let Some(fix) = sensed.gps else { return };
        for other in sensed.traffic.iter_mut().flatten() {
            other.at = fix.at.moved(fix.track_deg + right_deg, 0.15);
        }
    }
    assert!(arrow_is_right(|sensed| beside(sensed, 120.0)));
    assert!(!arrow_is_right(|sensed| beside(sensed, -120.0)));
}

/// The legs of the red chevrons near the middle.
fn red_legs(crew: &mut Crew, pitch_deg: f64) -> Vec<Point> {
    hold_attitude(crew, 0.0, pitch_deg);
    let round = Rect::centred(layout().centre, 150.0, 150.0);
    let mut legs = crew.painted_in(round, Theme::RED);
    legs.retain(|mark| mark.shape == Shape::Filled);
    legs.into_iter().flat_map(|mark| mark.at).collect()
}

/// The tip of a chevron lies toward the horizon, its open side away from it.
#[test]
fn the_red_chevrons_point_to_the_horizon_from_where_they_begin() {
    let middle = layout().centre;
    for terrain in [true, false] {
        let mut crew = full();
        set_up(&mut crew, |pfd| pfd.synthetic_vision = terrain);
        for (pitch_deg, horizon_is_below) in [(50.0, true), (-30.0, false)] {
            let mut corners = red_legs(&mut crew, pitch_deg);
            assert!(!corners.is_empty(), "{pitch_deg}");
            corners.sort_by(|a, b| a.y.total_cmp(&b.y));
            if horizon_is_below {
                corners.reverse();
            }
            let (tip, open) = (corners[0], corners[corners.len() - 1]);
            assert!((tip.y - middle.y).abs() < 1.0, "{pitch_deg}: {tip:?}");
            assert!((tip.x - middle.x).abs() < 7.0, "{pitch_deg}: {tip:?}");
            assert!((open.x - middle.x).abs() > 12.0, "{pitch_deg}: {open:?}");
        }
    }
}

#[test]
fn a_lost_attitude_is_crossed_through_the_middle_without_sky_or_ground() {
    let crew = faulty(|sensed| sensed.attitude = None);
    assert!(crew.reads("ATTITUDE FAIL", Theme::YELLOW));
    assert!(bands(&crew, true).is_empty() && bands(&crew, false).is_empty());
    let red = crew.painted_in(layout().between_tapes(), Theme::RED);
    let arms: Vec<&Mark> = red
        .iter()
        .filter(|mark| mark.shape == Shape::Stroke && mark.at.len() == 2)
        .filter(|mark| (mark.at[0].x - mark.at[1].x).abs() > 200.0)
        .collect();
    let [one, other] = arms[..] else {
        panic!("{arms:?}");
    };
    let falls = |arm: &Mark| (arm.at[1].y - arm.at[0].y) * (arm.at[1].x - arm.at[0].x) > 0.0;
    assert_ne!(falls(one), falls(other));
    for arm in [one, other] {
        let off = (arm.middle().x - layout().centre.x).abs();
        assert!(off < 5.0, "{arm:?}");
    }
}

/// The mode that lost its station flashes in yellow, and roll hold stands in its place.
#[test]
fn a_mode_that_lost_its_station_flashes_yellow_beside_roll_hold() {
    let mut crew = full();
    crew.flier = sim3x_avionics::demo::Flier::at(180.0, 25.0, 0.0);
    let station = |khz| Command::Radio(RadioCommand::Active(TunerId::Nav(0), khz));
    crew.flier.send(station(VOR_KHZ));
    crew.flier
        .send(Command::Nav(NavCommand::Source(NavSource::Vloc(0))));
    crew.pass(0.2);
    crew.flier.send(Command::Select(Select::CentreCourse));
    crew.pass(0.2);
    crew.flier.send(Command::Afcs(AfcsKey::Autopilot));
    crew.flier.send(Command::Afcs(AfcsKey::Navigation));
    crew.pass(12.0);
    assert_eq!(crew.flier.suite.afcs.lateral(), Some(Lateral::Vor));
    let area = layout().area;
    let place = Rect::new(area.x, area.y, area.w, 40.0);
    let colours = |crew: &Crew, word: &str| {
        let mut words = crew.words(word);
        words.retain(|mark| place.contains(mark.middle()));
        words.iter().map(|mark| mark.colour).collect::<Vec<_>>()
    };
    assert_eq!(colours(&crew, "VOR"), [Theme::GREEN]);
    crew.flier.send(station(113_000));
    let plate = |crew: &Crew| {
        let marks = crew.painted_in(place, Theme::YELLOW);
        marks.iter().any(|mark| mark.shape == Shape::Filled)
    };
    let (mut lit, mut dark) = (0, 0);
    for _ in 0..80 {
        crew.pass(0.1);
        assert_eq!(colours(&crew, "ROL"), [Theme::GREEN]);
        // The armed mode is lettered beside it, as the station may come back.
        let words = colours(&crew, "VOR");
        if plate(&crew) {
            assert!(words.contains(&Theme::BLACK), "{words:?}");
            lit += 1;
        } else {
            assert!(!words.contains(&Theme::GREEN), "{words:?}");
            dark += 1;
        }
    }
    assert!(lit > 20 && dark > 20, "{lit} {dark}");
    crew.pass(4.0);
    assert!(!plate(&crew) && !colours(&crew, "VOR").contains(&Theme::YELLOW));
}
