//! The marks of a path down beside the altitude tape, and what the tape itself is marked with.

use sim_glass::{Rect, Rgba8, Theme, pt};

use sim3x_avionics::Command;
use sim3x_avionics::command::{NavCommand, RadioCommand, Select, TunerId, VnavCommand};
use sim3x_avionics::demo::LOCALIZER_KHZ;
use sim3x_avionics::suite::nav::NavSource;
use sim3x_avionics::suite::vnav::VnavProfile;

use super::super::album::instruments::approaching;
use super::super::painted::{Mark, Shape};
use super::{Crew, follow_localizer, full, layout};

/// The marks in `colour` with `corners` corners wholly within `area`, but for level bars.
fn pointed(crew: &Crew, area: Rect, colour: Rgba8, corners: usize) -> Vec<Mark> {
    let mut marks = crew.painted_in(area, colour);
    marks.retain(|mark| {
        let within = mark.at.iter().all(|at| area.contains(*at));
        within && mark.at.len() == corners && mark.at[0].y != mark.at[1].y
    });
    marks
}

/// The scale left of the altitude tape.
fn deviations() -> Rect {
    let at = layout();
    Rect::centred(pt(at.altitude.x - 10.0, at.centre.y), 24.0, 260.0)
}

/// A descent to 800 feet two miles before the threshold, on the way there `nm` before the
/// field and `high` feet high.
fn descending(nm: f64, high: f64) -> Crew {
    let mut crew = approaching("I09", nm, 0.0, high);
    let profile = VnavProfile {
        waypoint: "RW09".to_owned(),
        rate_fpm: 500.0,
        altitude_ft: 800.0,
        above_waypoint: false,
        before_nm: 2.0,
    };
    let set = VnavCommand::Set(Some(profile));
    crew.flier.send(Command::Vnav(set));
    follow_satellites(&mut crew);
    crew
}

/// The needle follows the satellites, though the localizer of the approach is heard.
fn follow_satellites(crew: &mut Crew) {
    let source = NavCommand::Source(NavSource::Gps);
    crew.flier.send(Command::Nav(source));
    crew.pass(0.1);
    assert_eq!(crew.flier.suite.nav.source, NavSource::Gps);
}

/// Minutes from here to where the descent ends, at the present ground speed.
fn minutes_left(crew: &Crew) -> f64 {
    let suite = &crew.flier.suite;
    let mut legs = suite.fms.plan.legs.iter();
    let runway = legs.find(|leg| leg.ident() == "RW09").unwrap();
    let left_nm = runway.place().unwrap().distance_nm(crew.flier.at) - 2.0;
    left_nm / suite.sensed.gps.unwrap().ground_speed_kt * 60.0
}

/// Page 63: a magenta chevron on the vertical speed at the rate that reaches the target
/// altitude in time, another on the deviation scale at the path, which is in the middle on
/// the path, and a magenta V over that scale.
#[test]
fn the_chevrons_of_a_descent_show_its_path_and_the_rate_it_takes() {
    let on_path = |nm: f64| {
        let probe = descending(nm, 2_000.0);
        800.0 + 500.0 * minutes_left(&probe)
    };
    let path_ft = on_path(8.5);
    let speeds = Rect::new(
        layout().vertical.x - 1.0,
        layout().vertical.y,
        26.0,
        layout().vertical.h,
    );
    for off_ft in [0.0, 150.0, -150.0] {
        let crew = descending(8.5, path_ft + off_ft);
        let [path] = &pointed(&crew, deviations(), Theme::MAGENTA, 3)[..] else {
            panic!("{off_ft}");
        };
        // The aircraft above its path sees the path beneath the middle.
        let below = path.at[1].y - layout().centre.y;
        let expected = if off_ft == 0.0 { 0.0 } else { off_ft.signum() };
        assert!(
            if off_ft == 0.0 {
                below.abs() < 2.0
            } else {
                below * expected as f32 > 10.0
            },
            "{below} at {off_ft}"
        );
        let [rate] = &pointed(&crew, speeds, Theme::MAGENTA, 3)[..] else {
            panic!("{off_ft}");
        };
        let down = f64::from(rate.at[1].y - layout().centre.y);
        // As far below rest, in shares of the figure of 500, as the rate that is needed.
        let half = crew.words(".5").into_iter().map(|word| word.at[0].y);
        let half = f64::from(half.fold(f32::MIN, f32::max) - layout().centre.y);
        let needed = (path_ft + off_ft - 800.0) / minutes_left(&crew);
        let shown = down / half * 500.0;
        if needed <= 500.0 {
            assert!((shown - needed).abs() < 15.0, "{shown} for {needed}");
        } else {
            assert!(shown > 500.0, "{shown} for {needed}");
        }
        assert_eq!(letter(&crew), [("V".to_owned(), Theme::MAGENTA)]);
        // The target stands in magenta over the selected altitude.
        let mut targets = crew.words("800");
        targets.retain(|word| word.colour == Theme::MAGENTA);
        let [target] = &targets[..] else {
            panic!("{targets:?}");
        };
        let selected = crew.words("2000");
        let selected = selected.iter().filter(|word| word.colour == Theme::CYAN);
        let highest = selected.map(|word| word.at[0].y).fold(f32::MAX, f32::min);
        assert!(target.at[0].y < highest && target.at[0].x > layout().altitude.x);
    }
    let mut crew = approaching("I09", 8.5, 0.0, path_ft);
    follow_satellites(&mut crew);
    assert!(pointed(&crew, speeds, Theme::MAGENTA, 3).is_empty());
    assert_eq!(letter(&crew), [("G".to_owned(), Theme::WHITE)]);
}

/// The letter over the deviation scale and its colour.
fn letter(crew: &Crew) -> Vec<(String, Rgba8)> {
    let head = deviations();
    let head = Rect::new(head.x, layout().centre.y - 125.0, head.w, 26.0);
    let marks = crew.painted().into_iter();
    let letters = marks.filter_map(|mark| match mark.shape {
        Shape::Word(word) if head.contains(mark.at[0]) => Some((word, mark.colour)),
        _ => None,
    });
    letters.collect()
}

/// Pages 61, 62 and 76: a green diamond and a green G for a glide slope, magenta ones for a
/// glidepath, and white ones for either ahead of time.
#[test]
fn a_path_down_has_a_g_in_its_colour_and_is_white_ahead_of_time() {
    let diamond = |crew: &Crew| {
        let colours = [Theme::GREEN, Theme::MAGENTA, Theme::WHITE];
        colours.map(|colour| pointed(crew, deviations(), colour, 4).len())
    };
    let g = |colour| vec![("G".to_owned(), colour)];
    let mut crew = approaching("I09", 8.5, 0.0, 2_300.0);
    let tune = RadioCommand::Active(TunerId::Nav(0), LOCALIZER_KHZ);
    crew.flier.send(Command::Radio(tune));
    follow_satellites(&mut crew);
    assert_eq!(diamond(&crew), [0, 0, 1], "a glide slope ahead of time");
    assert_eq!(letter(&crew), g(Theme::WHITE));
    follow_localizer(&mut crew);
    assert_eq!(diamond(&crew), [1, 0, 0]);
    assert_eq!(letter(&crew), g(Theme::GREEN));
    let crew = approaching("R09", 5.0, 0.0, 1_500.0);
    assert_eq!(diamond(&crew), [0, 1, 0]);
    assert_eq!(letter(&crew), g(Theme::MAGENTA));
}

/// Page 49, whose list of the parts knows no trend of the altitude: nothing magenta comes up
/// beside the tape in a climb.
#[test]
fn the_altitude_has_no_trend() {
    let mut crew = full();
    crew.flier.fault = |sensed| {
        if let Some(air) = &mut sensed.air {
            air.vs_fpm = 1_500.0;
            air.pressure_alt_ft += (sensed.uptime_s - 1_900.0) * 25.0;
        }
    };
    let before = crew.flier.suite.flight.altitude_ft.unwrap();
    crew.pass(8.0);
    assert!(crew.flier.suite.flight.altitude_ft.unwrap() > before + 150.0);
    let tape = layout().altitude;
    let wide = layout().vertical.x - 1.0 - (tape.x - 24.0);
    let around = Rect::new(tape.x - 24.0, tape.y, wide, tape.h);
    assert_eq!(crew.painted_in(around, Theme::MAGENTA), []);
}

/// Page 54: a mark each twenty feet and a figure each hundred.
#[test]
fn the_altitude_has_a_mark_each_twenty_feet() {
    let crew = full();
    let tape = layout().altitude;
    let figure = |text: &str| {
        let words = crew.words(text).into_iter();
        let mut on_tape = words.filter(|word| tape.contains(word.at[0]));
        on_tape.next().unwrap().at[0].y
    };
    // The aircraft is at 3000 feet, where every figure begins with a large 3 or 2.
    let [upper, lower] = [figure("200"), figure("100")];
    let mut marks = crew.painted_in(tape, Theme::WHITE);
    marks.retain(|mark| mark.shape == Shape::Filled && mark.at.len() == 4);
    marks.retain(|mark| (mark.at[0].x - tape.x).abs() < 0.1 && mark.at[1].x - mark.at[0].x < 14.0);
    let mut between: Vec<f32> = marks.iter().map(|mark| mark.middle().y).collect();
    between.retain(|y| (upper - 1.0..lower + 1.0).contains(y));
    between.sort_by(f32::total_cmp);
    assert_eq!(between.len(), 6, "{between:?}");
    for pair in between.windows(2) {
        let step = pair[1] - pair[0];
        assert!((step - (lower - upper) / 5.0).abs() < 0.2, "{between:?}");
    }
}

/// Page 54: the cyan bug stands at the selected altitude, and waits at the end of the tape
/// while that lies beyond it.
#[test]
fn the_bug_of_the_altitude_waits_at_the_end_of_the_tape() {
    let mut crew = full();
    let tape = layout().altitude;
    let mut bug = |ft: f64| {
        crew.flier.send(Command::Select(Select::Altitude(ft)));
        crew.pass(0.1);
        let mut marks = crew.painted_in(tape, Theme::CYAN);
        marks.retain(|mark| mark.shape == Shape::Filled);
        let [bug] = &marks[..] else {
            panic!("{ft}: {marks:?}");
        };
        bug.middle().y
    };
    // Sixty pixels are a hundred feet.
    assert!((bug(3_100.0) - (layout().centre.y - 60.0)).abs() < 3.0);
    assert!((bug(2_950.0) - (layout().centre.y + 30.0)).abs() < 3.0);
    assert!((bug(9_000.0) - tape.y).abs() < 14.0);
    assert!((bug(500.0) - tape.bottom()).abs() < 14.0);
}
