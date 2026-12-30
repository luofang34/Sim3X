//! What has failed or is not ready, and what the pilot is warned of.

use sim_glass::{Point, Rect, Theme, pt};

use sim3x_avionics::Command;
use sim3x_avionics::command::NavCommand;
use sim3x_avionics::navdata::EmptyNavDb;
use sim3x_avionics::sensed::{Sensed, Standby};
use sim3x_avionics::suite::afcs::{AfcsKey, SpeedLimit};
use sim3x_avionics::suite::nav::BearingSource;

use super::super::album::instruments::{much_fails, ridge};
use super::super::painted::{Shape, marks};
use super::{Crew, card, faulty, full, hold_attitude, layout, set_up};
use crate::unit::Key;
use crate::unit::act::{Act, Entry, Popup, Tool};

/// Lines of the pitch scale: they are as wide as those of nothing else there.
fn pitch_scale(crew: &Crew) -> usize {
    crew.words("5").len() + crew.words("10").len()
}

#[test]
fn a_reference_that_finds_its_level_says_how_far_it_is() {
    let mut crew = faulty(|sensed| {
        sensed.on_ground = true;
        (sensed.attitude, sensed.aligning) = (None, Some(0.25));
    });
    assert!(crew.reads("AHRS ALIGN", Theme::YELLOW));
    assert!(crew.words("KEEP WINGS LEVEL").is_empty() && crew.words("ATTITUDE FAIL").is_empty());
    assert_eq!(pitch_scale(&crew), 0);
    let bar = |crew: &Crew, word: &str| {
        let word = crew.words(word)[0].middle();
        let at = Rect::centred(pt(word.x, word.y + 23.0), 180.0, 18.0);
        let dim = Theme::mix(Theme::YELLOW, Theme::BLACK, 0.55);
        let done = crew.painted_in(at, dim);
        let edges = done[0].at.iter().map(|at| at.x);
        edges.clone().fold(0.0, f32::max) - edges.fold(f32::MAX, f32::min)
    };
    let quarter = bar(&crew, "AHRS ALIGN");
    crew.flier.fault = |sensed| (sensed.attitude, sensed.aligning) = (None, Some(0.75));
    crew.pass(0.5);
    // In flight without an attitude the words are others.
    assert!((bar(&crew, "ALIGNING") / quarter - 3.0).abs() < 0.05);
    assert!(crew.reads("ALIGNING", Theme::YELLOW) && crew.reads("KEEP WINGS LEVEL", Theme::YELLOW));
    // One that aligns again gives an attitude meanwhile, and it is shown.
    crew.flier.fault = |sensed| sensed.aligning = Some(0.5);
    crew.pass(0.5);
    assert!(crew.reads("AHRS ALIGN", Theme::YELLOW) && pitch_scale(&crew) > 0);
    assert!(crew.words("KEEP WINGS LEVEL").is_empty() && crew.words("ALIGNING").is_empty());
}

#[test]
fn a_lost_attitude_leaves_no_marks_of_bank() {
    let crew = faulty(|sensed| sensed.attitude = None);
    assert!(crew.reads("ATTITUDE FAIL", Theme::YELLOW));
    let above = Rect::centred(layout().centre, 300.0, 300.0);
    assert!(crew.painted_in(above, Theme::GREEN).is_empty());
    assert_eq!(pitch_scale(&crew), 0);
}

#[test]
fn what_has_no_data_is_crossed_with_its_name() {
    let crossed_in = |crew: &Crew, name: &str, colour| {
        crew.words(name).iter().any(|word| {
            let near = Rect::centred(word.middle(), 100.0, 31.0);
            let arms = crew.painted_in(near, Theme::RED);
            let arms = arms.iter().filter(|mark| mark.shape == Shape::Stroke);
            word.colour == colour && arms.count() == 2
        })
    };
    let crossed = |crew: &Crew, name: &str| crossed_in(crew, name, Theme::YELLOW);
    // The bar along the bottom keeps its white (p. 392).
    let no_air = |crew: &Crew| crossed_in(crew, "OAT", Theme::WHITE);
    let vertical = |crew: &Crew| {
        let scale = layout().vertical;
        let marks = crew.painted_in(scale, Theme::RED);
        marks.iter().filter(|m| m.shape == Shape::Stroke).count()
    };
    let crew = full();
    assert!(!crossed(&crew, "TAS") && !crossed(&crew, "GS") && !no_air(&crew));
    assert_eq!(vertical(&crew), 0);
    let crew = faulty(|sensed| sensed.air = None);
    assert!(crossed(&crew, "TAS") && no_air(&crew) && !crossed(&crew, "GS"));
    assert_eq!(vertical(&crew), 2);
    // The true airspeed is worked out from the temperature too, and the wind from that.
    for round_gauges in [false, true] {
        let mut crew = faulty(|sensed| sensed.air.as_mut().unwrap().oat_c = None);
        set_up(&mut crew, |pfd| pfd.round_gauges = round_gauges);
        assert!(crossed(&crew, "TAS") && no_air(&crew), "{round_gauges}");
        assert_eq!(crew.words("NO WIND").len(), 1);
        assert_eq!(vertical(&crew), 0);
    }
    let mut crew = full();
    crew.flier.gps = false;
    crew.pass(3.0);
    assert!(crossed(&crew, "GS") && !crossed(&crew, "TAS"));
}

/// The heights at which the crew alerts stand, from the first line down.
fn lines(crew: &Crew) -> Vec<f32> {
    let alerts = crew.flier.suite.alerts.crew.iter();
    let words = alerts.filter_map(|alert| crew.words(&alert.text).first().cloned());
    words.map(|word| word.at[0].y).collect()
}

/// The lines stand as far apart as those of the guide's figure of the whole display.
#[test]
fn more_alerts_than_seven_have_a_yellow_sign_under_the_last_line() {
    let sign = |crew: &Crew| {
        let last = pt(layout().compass.x + 206.0, *lines(crew).last().unwrap());
        let beneath = Rect::new(last.x - 20.0, last.y + 8.0, 40.0, 24.0);
        let marks = crew.painted_in(beneath, Theme::YELLOW);
        let mut arrows = marks.iter().filter(|mark| mark.shape == Shape::Filled);
        arrows.any(|mark| mark.at.len() == 3)
    };
    let crew = faulty(much_fails);
    assert!(crew.flier.suite.alerts.crew.len() > 7);
    let shown = lines(&crew);
    assert_eq!(shown.len(), 7);
    assert!(
        (shown[0] - layout().compass.y + 55.0).abs() < 0.5,
        "{shown:?}"
    );
    assert!(
        shown
            .windows(2)
            .all(|two| (two[1] - two[0] - 21.0).abs() < 0.1)
    );
    assert!(sign(&crew));
    assert!(!sign(&faulty(|sensed| sensed.air = None)));
}

fn contradicted(sensed: &mut Sensed) {
    let mut other = sensed.attitude;
    if let Some(other) = &mut other {
        other.pitch_deg += 9.0;
        other.heading_deg = None;
    }
    sensed.standby = Some(Standby {
        air: None,
        attitude: other,
        baro_inhg: None,
        bugs: None,
    });
}

#[test]
fn a_standby_that_contradicts_or_is_silent_is_told_apart() {
    let crew = faulty(contradicted);
    let corner = layout().area;
    let corner = Rect::new(
        corner.right() - 130.0,
        corner.bottom() - 140.0,
        130.0,
        140.0,
    );
    let word = crew.words("ATT MISCOMP")[0].clone();
    assert!(word.colour == Theme::YELLOW && corner.contains(word.at[0]));
    for name in ["HDG NO COMP", "IAS NO COMP", "ALT NO COMP"] {
        assert!(crew.reads(name, Theme::WHITE), "{name}");
    }
    assert!(full().words("ATT MISCOMP").is_empty());
}

/// The black window round the word `text`.
fn window_of(crew: &Crew, text: &str) -> Rect {
    let word = crew.words(text)[0].middle();
    let mut windows = crew.painted();
    windows.retain(|mark| {
        mark.shape == Shape::Filled && mark.colour == Theme::BLACK && mark.covers(word)
    });
    bounds(&windows.last().unwrap().at)
}

/// The rectangle round `corners`.
fn bounds(corners: &[Point]) -> Rect {
    let least = |of: fn(&Point) -> f32| corners.iter().map(of).fold(f32::MAX, f32::min);
    let most = |of: fn(&Point) -> f32| corners.iter().map(of).fold(f32::MIN, f32::max);
    let (x, y) = (least(|at| at.x), least(|at| at.y));
    Rect::new(x, y, most(|at| at.x) - x, most(|at| at.y) - y)
}

fn apart(a: Rect, b: Rect) -> bool {
    a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y
}

/// Where a touch acknowledges the crew alerts, and where one opens the messages from the
/// plate of a new one.
fn touched(crew: &Crew, wanted: impl Fn(&Act) -> bool) -> Option<Rect> {
    let mut hits = crew.unit.hits.iter().rev();
    hits.find(|hit| wanted(&hit.action)).map(|hit| hit.rect)
}

#[test]
fn alerts_the_comparison_and_a_new_message_leave_each_other_free() {
    let failing: fn(&mut Sensed) = |sensed| {
        much_fails(sensed);
        // The standby says nothing: none of the four can be compared.
        sensed.standby = Some(Standby::default());
    };
    for split in [true, false] {
        let mut crew = Crew::aboard();
        if !split {
            crew.hold(Key::Back);
        }
        crew.flier.fault = failing;
        crew.pass(1.0);
        crew.flier.fault = |sensed| {
            much_fails(sensed);
            sensed.standby = Some(Standby::default());
            sensed.gps = None;
        };
        crew.pass(3.0);
        let compared = window_of(&crew, "ALT NO COMP");
        assert!(compared.contains(crew.words("ATT NO COMP")[0].middle()));
        let alerts = touched(&crew, |act| match act {
            Act::All(acts) => acts.contains(&Act::Open(Popup::Tool(Tool::CrewAlerts))),
            _ => false,
        });
        let alerts = alerts.unwrap();
        let told = touched(&crew, |act| *act == Act::Open(Popup::Messages)).unwrap();
        assert!(!crew.words("Lost Satellite Reception").is_empty());
        assert!(apart(alerts, compared), "{split} {alerts:?} {compared:?}");
        assert!(apart(told, compared), "{split} {told:?} {compared:?}");
        assert!(apart(told, alerts), "{split} {told:?} {alerts:?}");
    }
}

#[test]
fn an_unusual_attitude_leaves_out_what_matters_less() {
    let mut crew = full();
    let other = |crew: &Crew| {
        let far = crew.flier.suite.nav.bearings[0].distance_nm.unwrap();
        let far = format!("{far:.1}");
        let least = ["BARO MIN", &far].map(|word| crew.words(word).len());
        least.into_iter().sum::<usize>()
    };
    let bearing = NavCommand::Bearing(0, BearingSource::NearestAirport);
    crew.flier.send(Command::Nav(bearing));
    crew.pass(0.2);
    assert_eq!(other(&crew), 2);
    for [roll, pitch] in [[66.0, 0.0], [-66.0, 0.0], [0.0, 31.0], [0.0, -21.0]] {
        hold_attitude(&mut crew, roll, pitch);
        assert_eq!(other(&crew), 0, "{roll} {pitch}");
        assert!(crew.words("TAS").len() == 1);
        assert!(crew.offers(|act| *act == Act::Enter(Entry::Heading)));
    }
    for [roll, pitch] in [[64.0, 0.0], [0.0, 29.0], [0.0, -19.0]] {
        hold_attitude(&mut crew, roll, pitch);
        assert_eq!(other(&crew), 2, "{roll} {pitch}");
    }
}

#[test]
fn red_chevrons_begin_at_fifty_up_and_thirty_down() {
    let round = Rect::centred(layout().centre, 150.0, 150.0);
    let chevrons = |crew: &mut Crew, pitch: f64| {
        hold_attitude(crew, 0.0, pitch);
        let marks = crew.painted_in(round, Theme::RED);
        // Each has two legs. Where they lie tells which way they point.
        let lowest = marks.iter().flat_map(|mark| &mark.at).map(|at| at.y);
        (
            marks.len() / 2,
            lowest.fold(0.0, f32::max) - layout().centre.y,
        )
    };
    // The plain scale is closer: they come near the symbol at a lesser pitch.
    let views = [
        (full().over_ground(), [40.0, -22.0]),
        (full(), [35.0, -15.0]),
    ];
    for (mut crew, short_of) in views {
        for pitch in short_of {
            assert_eq!(chevrons(&mut crew, pitch).0, 0, "{pitch}");
        }
        let (count, tip) = chevrons(&mut crew, 50.0);
        assert!(count >= 1 && tip.abs() < 3.0, "its tip is at fifty: {tip}");
        assert!(chevrons(&mut crew, -31.0).0 >= 1);
    }
}

#[test]
fn the_angle_of_attack_shows_in_steps_up_to_the_stall() {
    let shown = |fault: fn(&mut Sensed)| {
        let crew = faulty(fault);
        let at = pt(layout().centre.x - 81.0, layout().centre.y - 25.0);
        let gauge = Rect::centred(at, 38.0, 97.0);
        [Theme::GREEN, Theme::YELLOW, Theme::RED]
            .map(|colour| !crew.painted_in(gauge, colour).is_empty())
    };
    let low = shown(|sensed| set_incidence(sensed, Some(0.3)));
    assert_eq!(low, [false; 3]);
    let approach = shown(|sensed| set_incidence(sensed, Some(0.55)));
    assert_eq!(approach, [true, false, false]);
    let caution = shown(|sensed| set_incidence(sensed, Some(0.75)));
    assert_eq!(caution, [true, true, false]);
    assert_eq!(shown(|sensed| set_incidence(sensed, Some(0.95))), [true; 3]);
    let absent = shown(|sensed| set_incidence(sensed, None));
    assert_eq!(absent, [false; 3], "an aircraft without the probe");
}

fn set_incidence(sensed: &mut Sensed, aoa: Option<f64>) {
    if let Some(air) = &mut sensed.air {
        air.aoa = aoa;
    }
}

#[test]
fn the_timer_opens_from_the_status_bar() {
    let mut crew = full();
    let at = crew.words("TMR")[0].middle();
    crew.finger(&[pt(at.x + 6.0, at.y)]);
    assert_eq!(crew.top(), Some(&Popup::Timer));
    assert!(!crew.offers(|act| *act == Act::Continue));
    assert!(crew.painted_in(card(), Theme::MAGENTA).len() > 1);
}

#[test]
fn trim_is_asked_for_below_the_symbol_with_an_arrow_at_each_side() {
    let mut crew = full();
    crew.flier.send(Command::Afcs(AfcsKey::Autopilot));
    let mut asked = |effort: f64, word: &str| {
        crew.flier.servos.pitch_effort = effort;
        crew.pass(0.3);
        let word = crew.words(word)[0].clone();
        let at = word.middle();
        assert!(word.colour == Theme::BLACK && at.y > layout().centre.y + 30.0);
        let plate = Rect::centred(at, 143.0, 22.0);
        assert!(!crew.painted_in(plate, Theme::YELLOW).is_empty());
        let mut heads = crew.painted_in(plate, Theme::BLACK);
        heads.retain(|mark| mark.shape == Shape::Filled && mark.at.len() == 3);
        // The tip is the corner that stands alone, over or under the other two.
        let up = heads.iter().filter(|m| m.at[0].y < m.at[1].y);
        (heads.len(), up.count())
    };
    assert_eq!(asked(0.9, "TRIM UP"), (2, 2));
    assert_eq!(asked(-0.9, "TRIM DOWN"), (2, 0));
}

#[test]
fn a_failed_pitch_trim_is_told_whatever_the_autopilot_does() {
    let mut crew = full();
    assert!(crew.words("PTRIM").is_empty());
    let plate = |crew: &Crew| {
        let word = crew.words("PTRIM")[0].clone();
        let (at, centre) = (word.middle(), layout().centre);
        // Left of the top of the roll scale: 190-02472-02, figure 5-5.
        assert!((centre.x - at.x - 93.5).abs() < 0.5 && (centre.y - at.y - 132.0).abs() < 0.5);
        let around = Rect::centred(at, 60.0, 22.0);
        let frame = crew.painted_in(around, Theme::WHITE);
        assert!(word.colour == Theme::WHITE && frame.iter().any(|m| m.shape == Shape::Outline));
        !crew.painted_in(around, Theme::RED).is_empty()
    };
    crew.flier.servos.trim_failed = true;
    crew.pass(0.3);
    assert!(plate(&crew), "with the autopilot off");
    crew.flier.send(Command::Afcs(AfcsKey::Autopilot));
    crew.flier.servos.pitch_effort = -0.9;
    crew.pass(0.3);
    assert!(plate(&crew) && crew.reads("TRIM DOWN", Theme::BLACK));
    // The autopilot holds the altitude without power until it must let the nose down.
    crew.flier.send(Command::Afcs(AfcsKey::Altitude));
    crew.flier.thrust = 0.0;
    crew.pass(45.0);
    assert_eq!(
        crew.flier.suite.afcs.shown().speed.beyond,
        Some(SpeedLimit::Slowest)
    );
    assert!(plate(&crew), "with the speed at its limit");
    // Out of trim and at a limit of the speed are two things to do something about.
    let shown = (0..10).any(|_| {
        crew.pass(0.1);
        crew.reads("MIN SPEED", Theme::BLACK)
    });
    assert!(shown && crew.reads("TRIM DOWN", Theme::BLACK));
}

#[test]
fn ground_that_nothing_watches_is_told() {
    let mut crew = full();
    let told = |crew: &Crew| ["TAWS FAIL", "TAWS N/A"].map(|word| crew.words(word).len());
    assert_eq!(told(&crew), [0, 0]);
    crew.flier.gps = false;
    crew.pass(3.0);
    assert_eq!(told(&crew), [1, 0], "without a position");
    assert!(crew.reads("TAWS FAIL", Theme::YELLOW));
    crew.flier.gps = true;
    crew.pass(3.0);
    assert_eq!(told(&crew), [0, 0]);
    let Crew {
        unit, flier, now, ..
    } = &mut crew;
    let frame = unit.draw(&flier.suite, &EmptyNavDb, *now).unwrap();
    let told = marks(&frame);
    let word = Shape::Word("TAWS N/A".to_owned());
    assert!(
        told.iter().any(|mark| mark.shape == word),
        "over ground not aboard"
    );
}

#[test]
fn terrain_that_cannot_be_read_right_warns_of_nothing_and_says_so() {
    let mut crew = ridge(1_100.0, 90.0);
    assert!(crew.flier.suite.hazards.terrain.is_some());
    crew.flier.fault = |sensed| sensed.terrain_failed = true;
    crew.pass(1.5);
    assert_eq!(crew.flier.suite.hazards.terrain, None);
    assert!(crew.reads("TAWS FAIL", Theme::YELLOW));
    crew.flier.fault = |sensed| (sensed.terrain_failed, sensed.gps) = (true, None);
    crew.pass(3.0);
    assert!(crew.reads("TAWS FAIL", Theme::YELLOW) && crew.words("TAWS N/A").is_empty());
    crew.flier.fault = |_| {};
    crew.pass(3.0);
    assert!(crew.words("TAWS FAIL").is_empty());
    assert!(crew.flier.suite.hazards.terrain.is_some());
}

#[test]
fn a_position_without_an_altitude_warns_of_no_terrain_and_says_so() {
    let mut crew = ridge(1_100.0, 90.0);
    for flat in [false, true, false] {
        assert!(crew.flier.failures.switch("gps-three-satellites", flat));
        crew.pass(1.5);
        assert_eq!(crew.flier.suite.hazards.terrain.is_none(), flat);
        assert_eq!(crew.reads("TAWS FAIL", Theme::YELLOW), flat);
    }
}

#[test]
fn unknown_ground_ahead_is_told_unless_known_ground_threatens() {
    let mut crew = ridge(0.0, 90.0);
    crew.flier.altitude_ft = 2_000.0;
    crew.pass(1.5);
    let told = |crew: &Crew| ["TAWS N/A", "TERRAIN"].map(|word| !crew.words(word).is_empty());
    assert_eq!(told(&crew), [false, false]);
    let ahead = crew.flier.at.moved(90.0, 0.8);
    crew.flier.world.uncharted = vec![(ahead, 0.3)];
    crew.pass(1.1);
    assert_eq!(told(&crew), [true, false]);
    assert!(crew.reads("TAWS N/A", Theme::YELLOW));
    crew.flier.world.ridge_ft = 2_100.0;
    crew.pass(1.1);
    assert_eq!(told(&crew), [false, true]);
    crew.flier.world.ridge_ft = 0.0;
    crew.flier.world.uncharted.clear();
    crew.pass(1.1);
    assert_eq!(told(&crew), [false, false]);
}

#[test]
fn envelope_protection_shows_its_limits_in_yellow_while_it_pushes() {
    let mut crew = full();
    let round = Rect::centred(layout().centre, 330.0, 300.0);
    // The symbol of the aircraft is yellow too, and stands still.
    let symbol = crew.painted_in(round, Theme::YELLOW);
    let yellow = |crew: &Crew| {
        let mut marks = crew.painted_in(round, Theme::YELLOW);
        marks.retain(|mark| !symbol.contains(mark));
        marks
    };
    hold_attitude(&mut crew, 52.0, 3.0);
    assert_eq!(yellow(&crew).len(), 2, "a bar at each side");
    hold_attitude(&mut crew, 0.0, 3.0);
    assert!(yellow(&crew).is_empty());
    // Two chevrons of two legs, whose tips point back to the horizon.
    for (pitch_deg, points_down) in [(26.0, true), (-21.0, false)] {
        hold_attitude(&mut crew, 0.0, pitch_deg);
        let legs = yellow(&crew);
        let points = legs.iter().map(|leg| leg.at[0].y > leg.at[2].y);
        assert_eq!(points.collect::<Vec<_>>(), [points_down; 4], "{pitch_deg}");
    }
}

#[test]
fn an_arrow_points_to_ground_out_of_the_view() {
    let mut crew = ridge(1_100.0, 90.0);
    let arrow = |crew: &Crew| {
        let word = crew.words("TERRAIN")[0].middle();
        let plate = Rect::centred(word, 118.0, 18.0);
        let mut heads = crew.painted_in(plate, Theme::BLACK);
        heads.retain(|mark| mark.shape == Shape::Filled && mark.at.len() == 3);
        heads.first().map(|mark| mark.middle().x < word.x)
    };
    assert_eq!(arrow(&crew), None);
    // The nose points far to the right of the way over the ground.
    crew.flier.fault = |sensed| {
        if let Some(heading) = sensed
            .attitude
            .as_mut()
            .and_then(|a| a.heading_deg.as_mut())
        {
            *heading += 85.0;
        }
    };
    crew.pass(0.3);
    assert_eq!(arrow(&crew), Some(true));
}
