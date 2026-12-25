//! The card of the compass, the needle on it and the knobs that turn what it shows.

use sim_glass::{Knob, Point, Rect, Theme, pt};

use sim3x_avionics::Command;
use sim3x_avionics::command::{NavCommand, RadioCommand, Select, TunerId};
use sim3x_avionics::demo::{FIELD, Flier, VARIATION_DEG, VOR_KHZ};
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::suite::afcs::AfcsKey;
use sim3x_avionics::suite::fms::PlanCommand;
use sim3x_avionics::suite::nav::{BearingSource, NavSource};
use sim3x_avionics::suite::settings::KnobAction;

use super::super::album::instruments::approaching;
use super::super::painted::{Mark, Shape};
use super::{Crew, card, follow_localizer, full, layout, set_up};
use crate::unit::act::{Act, Entry, KeyCap, Popup};

/// The direction of `at` from the middle of the compass, degrees clockwise from up, and its
/// distance.
fn polar(at: Point) -> [f32; 2] {
    let centre = layout().compass;
    let (right, up) = (at.x - centre.x, centre.y - at.y);
    [right.atan2(up).to_degrees(), right.hypot(up)]
}

/// How far `deg` is from `at` on a circle.
fn apart(deg: f32, at: f64) -> f32 {
    ((deg - at as f32 + 540.0).rem_euclid(360.0) - 180.0).abs()
}

/// Page 64: the letters of the four quarters, a number each thirty degrees between them, a
/// long mark each ten degrees and a short one at each five, with the heading at the top.
#[test]
fn the_card_has_its_letters_numbers_and_marks_where_the_heading_puts_them() {
    for heading_true in [90.0, 233.0] {
        let mut crew = full();
        crew.flier = Flier::at(180.0, 20.0, heading_true);
        crew.pass(0.1);
        let heading = heading_true - VARIATION_DEG;
        let labels = [
            "N", "3", "6", "E", "12", "15", "S", "21", "24", "W", "30", "33",
        ];
        for (index, label) in (0_u8..).zip(labels) {
            let mut words = crew.words(label);
            words.retain(|word| polar(word.at[0])[1] < 110.0);
            words.retain(|word| polar(word.at[0])[1] > 80.0);
            let deg = f64::from(index) * 30.0 - heading;
            assert_eq!(words.len(), 1, "{label}");
            assert!(apart(polar(words[0].at[0])[0], deg) < 0.5, "{label}");
        }
        let mut marks = crew.painted();
        marks.retain(|mark| mark.shape == Shape::Filled && mark.at.len() == 4);
        let mut ticks: Vec<[f32; 2]> = Vec::new();
        for mark in &marks {
            let far = mark.at.iter().map(|at| polar(*at)[1]);
            let [near, far] = [
                far.clone().fold(f32::MAX, f32::min),
                far.fold(f32::MIN, f32::max),
            ];
            if (125.0..133.0).contains(&far) && near > 100.0 {
                ticks.push([polar(mark.middle())[0], far - near]);
            }
        }
        assert_eq!(ticks.len(), 72, "one each five degrees");
        for index in 0..72_u8 {
            let deg = f64::from(index) * 5.0 - heading;
            let mut here = ticks.iter().filter(|tick| apart(tick[0], deg) < 0.5);
            let long = here.next().unwrap()[1];
            assert_eq!(long > 8.0, index % 2 == 0, "{index}: {long}");
        }
    }
}

/// Pages 56 and 60: the selected heading left of the heading in cyan, the selected course
/// right of it, magenta with the satellites and green with a receiver.
#[test]
fn the_selected_heading_is_cyan_and_the_course_has_the_colour_of_its_source() {
    let mut crew = approaching("I09", 9.0, 0.0, 2_000.0);
    crew.flier.send(Command::Select(Select::Heading(123.0)));
    crew.flier
        .send(Command::Nav(NavCommand::Source(NavSource::Gps)));
    crew.pass(0.2);
    let compass = layout().compass;
    let above = Rect::new(compass.x - 170.0, compass.y - 172.0, 340.0, 34.0);
    let beside = |crew: &Crew, text: &str| {
        let mut words = crew.words(text);
        words.retain(|word| above.contains(word.at[0]));
        // The present heading stands between the two.
        words.retain(|word| (word.at[0].x - compass.x).abs() > 40.0);
        assert_eq!(words.len(), 1, "{text}");
        (words[0].at[0].x < compass.x, words[0].colour)
    };
    assert_eq!(beside(&crew, "123°"), (true, Theme::CYAN));
    // The runway lies due east, which is 101 degrees by the compass.
    assert_eq!(beside(&crew, "101°"), (false, Theme::MAGENTA));
    follow_localizer(&mut crew);
    assert_eq!(beside(&crew, "101°"), (false, Theme::GREEN));
}

/// Page 320: the box has the selected track, and its name, while a track is flown.
#[test]
fn the_box_of_the_selected_heading_is_that_of_the_track_while_one_is_flown() {
    let mut crew = full();
    crew.flier.send(Command::Select(Select::Heading(123.0)));
    let compass = layout().compass;
    let left = Rect::new(compass.x - 170.0, compass.y - 172.0, 120.0, 34.0);
    let named = |crew: &Crew| {
        let mut names = Vec::new();
        for name in ["HDG", "TRK"] {
            let words = crew.words(name);
            names.extend(
                words
                    .iter()
                    .any(|word| left.contains(word.at[0]))
                    .then_some(name),
            );
        }
        let figures = crew.words("123°");
        assert!(figures.iter().any(|word| left.contains(word.at[0])));
        names
    };
    for (key, name) in [
        (AfcsKey::Director, "HDG"),
        (AfcsKey::Track, "TRK"),
        (AfcsKey::Heading, "HDG"),
    ] {
        crew.flier.send(Command::Afcs(key));
        crew.pass(0.1);
        assert_eq!(named(&crew), [name], "{key:?}");
    }
}

/// Pages 56 and 57: the knob of the instruments turns the heading and its press takes the
/// present one; `Set To Current` fills that in for Enter to take.
#[test]
fn the_selected_heading_is_turned_and_set_to_the_present_one() {
    let mut crew = full();
    set_up(&mut crew, |pfd| pfd.press_toggles_knob = false);
    crew.flier.send(Command::Select(Select::Heading(20.0)));
    let selected = |crew: &Crew| crew.flier.suite.selections.heading_deg;
    crew.turn(Knob::Left, true, 3);
    assert!((selected(&crew) - 23.0).abs() < 1e-6);
    crew.turn(Knob::Left, true, -5);
    assert!((selected(&crew) - 18.0).abs() < 1e-6);
    // The aircraft heads 70 degrees by the map, 81 by the compass.
    crew.press(Knob::Left);
    assert!((selected(&crew) - 81.0).abs() < 1.0, "{}", selected(&crew));
    crew.flier.send(Command::Select(Select::Heading(200.0)));
    crew.pass(0.1);
    crew.tap(&Act::Enter(Entry::Heading));
    let fills = |act: &Act| matches!(act, Act::Fill(_));
    assert!(crew.is_called(fills, "Set To Current"));
    crew.tap_on(fills);
    assert!(
        (selected(&crew) - 200.0).abs() < 1e-6,
        "until it is entered"
    );
    crew.tap(&Act::Key(KeyCap::Enter));
    assert!((selected(&crew) - 81.0).abs() < 1.0);
    assert_eq!(crew.top(), None);
}

/// Page 75: the knob that has the course turns the one that is held.
#[test]
fn the_knob_of_the_course_turns_the_course_that_is_held() {
    let mut crew = full();
    crew.on_own_plan();
    set_up(&mut crew, |pfd| pfd.other_knob = KnobAction::CourseBaro);
    crew.flier.send(Command::Plan(PlanCommand::Obs(Some(95.0))));
    crew.pass(0.1);
    crew.turn(Knob::Right, true, 4);
    let held = crew.flier.suite.fms.obs_deg().unwrap();
    assert!((held - 99.0).abs() < 1e-6, "{held}");
    assert!(crew.reads("099°", Theme::MAGENTA));
}

/// Page 65: how far off the course stands below the aircraft symbol, once the needle is at
/// the end of its scale, and not before.
#[test]
fn the_distance_off_the_course_comes_below_the_aircraft_beyond_the_scale() {
    let told = |off_nm: f64| {
        let mut crew = approaching("R09", 20.0, off_nm, 3_000.0);
        crew.on_own_plan();
        crew.pass(0.2);
        let right = crew.flier.suite.nav.cdi.right.unwrap().abs();
        let marks = crew.painted_in(card(), Theme::MAGENTA).into_iter();
        let words = marks.filter_map(|mark| match &mark.shape {
            Shape::Word(word) if word.starts_with("XTK") => Some(mark.middle()),
            _ => None,
        });
        (right, words.collect::<Vec<_>>())
    };
    // The scale of a flight on the way is five miles to each side.
    let (right, words) = told(4.7);
    assert!((0.8..1.0).contains(&right) && words.is_empty(), "{right}");
    let (right, words) = told(7.0);
    assert!(right > 1.0 && words.len() == 1, "{right}");
    // It begins left of the middle and ends right of it.
    let [left, below] = [
        layout().compass.x - words[0].x,
        words[0].y - layout().compass.y,
    ];
    assert!((20.0..70.0).contains(&left) && (20.0..70.0).contains(&below));
}

/// Nine miles west of the range, on the way to it, which both receivers hear.
fn west_of_range() -> Crew {
    let mut crew = full();
    let station = crew.flier.world.named("TSV", FIELD).remove(0).at;
    crew.flier = Flier::at(270.0, 9.0, 90.0);
    crew.flier.at = station.moved(270.0, 9.0);
    for receiver in [0, 1] {
        let tune = RadioCommand::Active(TunerId::Nav(receiver), VOR_KHZ);
        crew.flier.send(Command::Radio(tune));
    }
    crew.pass(0.5);
    crew
}

fn follow(crew: &mut Crew, receiver: u8, deg: f64) {
    let source = NavCommand::Source(NavSource::Vloc(receiver));
    crew.flier.send(Command::Nav(source));
    crew.flier.send(Command::Select(Select::Course(deg)));
    crew.pass(0.5);
}

/// The green shapes of the needle on the card.
fn needle(crew: &Crew) -> Vec<Mark> {
    let mut marks = crew.painted_in(card(), Theme::GREEN);
    marks.retain(|mark| matches!(mark.shape, Shape::Filled | Shape::Outline));
    marks
}

/// Page 68: the needle of the first receiver is a single line and that of the second a double
/// one; its arrow points along the course while that leads to the station, and back when it
/// leads away.
#[test]
fn the_needle_is_double_for_the_second_receiver_and_its_arrow_points_to_the_station() {
    // The station is due east, 101 degrees by the compass.
    let mut crew = west_of_range();
    for (receiver, shape) in [(0, Shape::Filled), (1, Shape::Outline)] {
        follow(&mut crew, receiver, 101.0);
        let head = |mark: &&Mark| mark.at.len() == 7;
        let shapes = needle(&crew);
        let heads: Vec<_> = shapes.iter().filter(head).collect();
        assert_eq!(heads.len(), 1, "{receiver}");
        assert_eq!(heads[0].shape, shape, "{receiver}");
        // The arrow is the notched shape, whose first corner is its tip. The aircraft heads
        // for the station, so that is up, whichever way the course is set.
        for course in [101.0, 281.0] {
            follow(&mut crew, receiver, course);
            let mut arrows = needle(&crew);
            arrows.retain(|mark| {
                let far = mark.at.iter().map(|at| polar(*at)[1]);
                mark.at.len() == 4 && far.clone().all(|far| far < 45.0) && {
                    let across = mark.at.iter().map(|at| at.x);
                    across.clone().fold(f32::MIN, f32::max) - across.fold(f32::MAX, f32::min) > 15.0
                }
            });
            assert_eq!(arrows.len(), 1, "{receiver} {course}");
            let [deg, far] = polar(arrows[0].at[0]);
            assert!(deg.abs() < 1.0 && far > 40.0, "{receiver} {course}: {deg}");
        }
    }
}

/// Page 69: the scale beneath the ball has the mark of the course on the side of the course,
/// two dots at full scale, pointing up toward the station and down away from it.
#[test]
fn the_deviation_beneath_the_ball_goes_the_way_of_the_course() {
    let mark = |crew: &Crew| {
        let centre = layout().centre;
        let scale = Rect::centred(pt(centre.x, centre.y + 144.6), 210.0, 24.0);
        let mut marks = crew.painted_in(scale, Theme::MAGENTA);
        marks.extend(crew.painted_in(scale, Theme::GREEN));
        marks.retain(|mark| mark.shape == Shape::Filled && mark.at.len() == 3);
        let [mark] = &marks[..] else {
            panic!("{marks:?}");
        };
        let mut dots = crew.painted_in(scale, Theme::WHITE);
        dots.retain(|dot| matches!(dot.shape, Shape::Ring(_)));
        let outer = dots.iter().map(|dot| dot.at[0].x).fold(f32::MIN, f32::max);
        assert_eq!(dots.len(), 4);
        let mut ys: Vec<f32> = mark.at.iter().map(|at| at.y).collect();
        ys.sort_by(f32::total_cmp);
        let up = ys[1] - ys[0] > ys[2] - ys[1];
        ((mark.middle().x - centre.x) / (outer - centre.x), up)
    };
    // The aircraft is north of a course to the east, so the course is to its right.
    for (off_nm, side) in [(0.3, 1.0), (-0.3, -1.0)] {
        let mut crew = approaching("R09", 20.0, off_nm, 3_000.0);
        crew.on_own_plan();
        crew.pass(0.2);
        let (right, up) = mark(&crew);
        assert!(right * side > 0.05 && up, "{off_nm}: {right}");
        let cdi = crew.flier.suite.nav.cdi.right.unwrap() as f32;
        assert!((right - cdi).abs() < 0.02, "{right} for {cdi}");
    }
    let mut crew = west_of_range();
    follow(&mut crew, 0, 281.0);
    let (_, up) = mark(&crew);
    assert!(!up, "the course leads away from the station");
    set_up(&mut crew, |pfd| pfd.lateral_deviation = false);
    let centre = layout().centre;
    let scale = Rect::centred(pt(centre.x, centre.y + 144.6), 190.0, 20.0);
    assert!(crew.painted_in(scale, Theme::GREEN).is_empty());
}

/// Pages 66 to 68: a pointer goes by the satellites, by either receiver, by the nearest
/// airport or by the best one, or is off, and its window names a receiver.
#[test]
fn a_bearing_pointer_has_all_the_sources_of_the_guide() {
    let mut crew = full();
    crew.flier.send(Command::Radio(RadioCommand::Active(
        TunerId::Nav(0),
        VOR_KHZ,
    )));
    for (name, source, called) in [
        ("GPS", BearingSource::Gps, "GPS"),
        ("VLOC 1", BearingSource::Vloc(0), "NAV1"),
        ("VLOC 2", BearingSource::Vloc(1), "NAV2"),
        ("Best Airport", BearingSource::BestAirport, ""),
        ("Nearest Airport", BearingSource::NearestAirport, ""),
        ("Off", BearingSource::Off, ""),
    ] {
        crew.open(Popup::PfdOptions);
        let list = |act: &Act| match act {
            Act::Open(Popup::Choices(choices)) => {
                choices.options.len() == 6 && {
                    let first = &choices.options[0];
                    format!("{first:?}").contains("Bearing(0")
                }
            }
            _ => false,
        };
        crew.tap_on(list);
        crew.choose(name);
        crew.unit.state.popups.clear();
        crew.pass(0.2);
        assert_eq!(crew.flier.suite.nav.bearing_sources[0], source, "{name}");
        let compass = layout().compass;
        let bottom = layout().area.bottom() - 13.0;
        let window = Rect::centred(pt(compass.x - 172.0, bottom), 180.0, 24.0);
        let named = crew.painted_in(window, Theme::WHITE).into_iter();
        let mut named = named.filter(|mark| mark.shape == Shape::Word(called.to_owned()));
        assert_eq!(named.next().is_some(), !called.is_empty(), "{name}");
    }
}
