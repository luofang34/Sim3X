//! Units that not every aircraft has, as the crew sees them.

pub(super) mod alone;
pub(super) mod probes;
pub(super) mod speeds;
pub(super) mod steering;

use sim_glass::{Point, Rect, Theme};

use sim3x_avionics::Command;
use sim3x_avionics::aircraft::{Aircraft, CoDetector, SpeedMarks, c172s};
use sim3x_avionics::command::{AudioSwitch, RadioCommand, Setting, TunerId};
use sim3x_avionics::demo::Flier;
use sim3x_avionics::sensed::Sensed;
use sim3x_avionics::sensed::failures::{CabinFailure, Failure};
use sim3x_avionics::suite::settings::{DataBarSetup, DataField, FlightField, Side};

use super::crew::Crew;
use super::instruments::layout;
use super::painted::{Mark, Shape};
use crate::unit::Key;
use crate::unit::act::{Act, Entry, Popup, Setup, Tool};
use crate::unit::data_bar::HEIGHT;
use crate::unit::popup::{choose_radio, offer};

const CO: DataField = DataField::Flight(FlightField::CarbonMonoxide);
const CABIN: DataField = DataField::Flight(FlightField::CabinAltitude);

/// Under way in an aircraft that has been changed by `fit`.
pub(super) fn aboard(fit: impl FnOnce(&mut Aircraft)) -> Crew {
    let mut crew = Crew::aboard();
    let mut aircraft = c172s("N642SP");
    fit(&mut aircraft);
    crew.flier = Flier::touring_in(aircraft);
    crew.pass(1.0);
    crew
}

/// With a detector of carbon monoxide, whose fields stand first on the bar.
pub(super) fn with_detector() -> Crew {
    let mut crew = aboard(|aircraft| aircraft.fitted.co_detector = Some(CoDetector::default()));
    set_bar(&mut crew, |bar| {
        for (place, field) in bar.fields.iter_mut().zip([CO, CABIN]) {
            *place = field;
        }
    });
    crew
}

/// With `failure`, a moment later.
pub(super) fn failed(mut crew: Crew, failure: Failure) -> Crew {
    crew.flier.failures.fail(failure);
    crew.pass(1.0);
    crew
}

/// With a retractable landing gear that is down.
pub(super) fn gear_down() -> Crew {
    let mut crew = aboard(|aircraft| aircraft.fitted.retractable_gear = true);
    crew.flier.fault = |sensed| sensed.gear_down = true;
    crew.pass(1.0);
    crew
}

/// At `ias_kt` as high as in the guide's figure, over the ground about as fast as through the
/// air.
pub(super) fn high_up(sensed: &mut Sensed, ias_kt: f64) {
    if let Some(air) = &mut sensed.air {
        (air.ias_kt, air.pressure_alt_ft) = (ias_kt, 22_100.0);
        air.oat_c = Some(-28.8);
    }
    if let Some(fix) = &mut sensed.gps {
        (fix.ground_speed_kt, fix.altitude_ft) = (ias_kt / 0.7, 22_100.0);
    }
}

/// The aircraft of the guide's figure, never to exceed 205 knots indicated nor 270 knots of
/// true airspeed, high up as `flown` has it.
pub(super) fn in_thin_air(flown: fn(&mut Sensed)) -> Crew {
    let mut crew = aboard(|aircraft| {
        aircraft.speeds = SpeedMarks {
            stall_flaps_kt: 62.0,
            stall_clean_kt: 70.0,
            full_flaps_kt: 120.0,
            first_flaps_kt: 150.0,
            rough_air_kt: 167.0,
            never_exceed_kt: 205.0,
            never_exceed_tas_kt: Some(270.0),
            never_exceed_mach: None,
        };
    });
    crew.hold(Key::Back);
    crew.flier.fault = flown;
    crew.pass(12.0);
    crew
}

/// With one communication radio.
pub(super) fn single_com() -> Crew {
    aboard(|aircraft| aircraft.com_radios = 1)
}

/// The bar set up as `change` has it.
pub(super) fn set_bar(crew: &mut Crew, change: impl FnOnce(&mut DataBarSetup)) {
    let mut bar = crew.flier.suite.settings.data_bar.clone();
    change(&mut bar);
    crew.flier.send(Command::Set(Setting::DataBar(bar)));
    crew.look();
}

/// Whether the name of the field for carbon monoxide stands on a yellow plate.
fn on_yellow(crew: &Crew) -> bool {
    let marks = crew.painted();
    let mut on_bar = marks.iter().filter(|mark| mark.middle().y < HEIGHT);
    let plate = on_bar
        .clone()
        .find(|mark| mark.shape == Shape::Filled && mark.colour == Theme::YELLOW);
    let name = on_bar.find(|mark| mark.shape == Shape::Word("CO".to_owned()));
    let name = name.unwrap();
    let black = name.colour == Theme::BLACK;
    let covered = plate.is_some_and(|plate| plate.covers(name.middle()));
    assert_eq!(black, covered, "black letters need the plate");
    covered
}

#[test]
fn the_field_for_carbon_monoxide_flashes_yellow_while_there_is_too_much() {
    let mut crew = with_detector();
    assert_eq!(crew.marked("4"), 1, "without a unit, as in the guide");
    let mut seen = Vec::new();
    for _ in 0..8 {
        crew.pass(0.25);
        seen.push(on_yellow(&crew));
    }
    assert_eq!(seen, [false; 8]);
    crew = failed(crew, Failure::Cabin(CabinFailure::Exhaust));
    assert_eq!(crew.marked("354"), 1);
    assert_eq!(crew.words("CO LEVEL").len(), 1);
    seen.clear();
    for _ in 0..8 {
        crew.pass(0.25);
        seen.push(on_yellow(&crew));
    }
    assert_eq!(seen.iter().filter(|lit| **lit).count(), 4, "{seen:?}");
    crew = failed(crew, Failure::Cabin(CabinFailure::Detector));
    assert!(!on_yellow(&crew));
    assert_eq!(crew.words("CO FAIL").len(), 1);
    assert_eq!(crew.marked("___"), 2);
}

/// The red shapes on the airspeed tape: how far each begins and ends from its right edge,
/// and the heights of its top and its foot.
fn red_at_the_tape(crew: &Crew) -> Vec<[f32; 4]> {
    let tape = layout().airspeed;
    // The ranges end on its edge.
    let around = tape.inset(-1.0);
    let mut red = crew.painted();
    red.retain(|mark| {
        let within = mark.at.iter().all(|at| around.contains(*at));
        mark.shape == Shape::Filled && mark.colour == Theme::RED && within
    });
    let ends = |mark: &Mark, of: fn(&Point) -> f32| {
        let all = mark.at.iter().map(of);
        [
            all.clone().fold(f32::MAX, f32::min),
            all.fold(f32::MIN, f32::max),
        ]
    };
    let red = red.iter().map(|mark| {
        let ([left, right], [top, foot]) = (ends(mark, |at| at.x), ends(mark, |at| at.y));
        [left - tape.right(), right - tape.right(), top, foot]
    });
    red.collect()
}

#[test]
fn a_solid_red_range_reaches_from_the_lowered_limit_to_the_speed_never_to_exceed() {
    let mut crew = in_thin_air(|sensed| high_up(sensed, 180.0));
    // Four pixels are a knot, and the middle is the airspeed.
    let y = |kt: f64| layout().centre.y - ((kt - 180.0) * 4.0) as f32;
    let near = |a: f32, b: f32| (a - b).abs() < 1.5;
    let red = red_at_the_tape(&crew);
    let range = |r: &&[f32; 4]| r[0] == -10.0 && near(r[2], y(205.0)) && near(r[3], y(190.0));
    let mark = |r: &&[f32; 4]| r[1] == -10.0 && near((r[2] + r[3]) / 2.0, y(205.0));
    assert_eq!(red.iter().filter(range).count(), 1, "{red:?}");
    assert_eq!(red.iter().filter(mark).count(), 1, "{red:?}");
    crew.flier.suite.aircraft.speeds.never_exceed_tas_kt = None;
    crew.pass(0.1);
    let red = red_at_the_tape(&crew);
    assert!(!red.iter().any(|r| range(&r) || mark(&r)), "{red:?}");
}

#[test]
fn the_pointer_turns_red_at_the_lowered_limit() {
    let pointer = |crew: &Crew| {
        let tape = layout().airspeed;
        let round = Rect::new(tape.x, layout().centre.y - 20.0, 65.0, 40.0);
        !crew.painted_in(round, Theme::RED).is_empty()
    };
    assert!(!pointer(&in_thin_air(|sensed| high_up(sensed, 188.0))));
    let mut crew = in_thin_air(|sensed| high_up(sensed, 192.0));
    assert!(pointer(&crew));
    crew.flier.suite.aircraft.speeds.never_exceed_tas_kt = None;
    crew.pass(0.1);
    assert!(!pointer(&crew), "it is below 205 knots");
}

#[test]
fn a_single_radio_stands_on_the_side_it_is_set_up_for() {
    let x = |crew: &Crew| {
        let mut names = crew.words("COM 1");
        names.retain(|name| name.middle().y < HEIGHT);
        assert_eq!(names.len(), 1);
        names[0].middle().x
    };
    let mut crew = single_com();
    let row = "COM Radio Screen Side";
    crew.open(Popup::Setup(Setup::DataBar));
    assert_eq!(crew.lettered(row), 1);
    crew.key(Key::Back);
    assert!(x(&crew) < 206.0);
    set_bar(&mut crew, |bar| bar.com_side = Side::Right);
    assert!(x(&crew) > 1_000.0);
    // Two of them have a side each, whatever was set up.
    crew.flier.suite.aircraft.com_radios = 2;
    crew.look();
    assert!(x(&crew) < 206.0);
    crew.open(Popup::Setup(Setup::DataBar));
    assert_eq!(crew.lettered(row), 0);
}

#[test]
fn a_radio_that_is_not_fitted_is_nowhere_to_be_seen() {
    let mut crew = single_com();
    let nowhere = |crew: &Crew| {
        let second = TunerId::Com(1);
        assert_eq!(crew.lettered("COM 2"), 0);
        let asks = |act: &Act| match act {
            Act::Enter(Entry::Frequency(id)) => *id == second,
            Act::Send(Command::Radio(radio)) => {
                let split = RadioCommand::Audio(AudioSwitch::Split);
                let talks = RadioCommand::Microphone(1);
                [split, talks, RadioCommand::Swap(second)].contains(radio)
            }
            _ => false,
        };
        assert!(!crew.offers(asks));
    };
    nowhere(&crew);
    // The box on the bar has nothing to select, and is only the way to the window.
    assert_eq!(crew.marked("MIC"), 0);
    for popup in [Popup::MainMenu, Popup::Audio] {
        crew.open(popup);
        nowhere(&crew);
        crew.unit.state.popups.clear();
    }
}

#[test]
fn a_frequency_goes_to_the_only_radio_without_a_question() {
    let mut crew = single_com();
    let suite = &crew.flier.suite;
    let tune = Command::Radio(RadioCommand::Standby(TunerId::Com(0), 124_700));
    assert_eq!(offer(suite, "TEST", 124_700), Act::Send(tune));
    let asked = Act::Open(choose_radio("TEST", 113_400));
    assert_eq!(offer(suite, "TEST", 113_400), asked, "two receivers");
    crew.flier.suite.aircraft.com_radios = 2;
    let asked = Act::Open(choose_radio("TEST", 124_700));
    assert_eq!(offer(&crew.flier.suite, "TEST", 124_700), asked);
}

#[test]
fn what_is_safe_is_told_in_green_and_never_flashes() {
    let mut crew = gear_down();
    for _ in 0..8 {
        crew.pass(0.13);
        assert!(crew.reads("GEAR DOWN", Theme::GREEN));
    }
    crew.open(Popup::Tool(Tool::CrewAlerts));
    assert_eq!(crew.words("SAFE").len(), 1);
    assert_eq!(crew.words("GEAR DOWN").len(), 2);
}

#[test]
fn the_fields_of_a_detector_are_offered_only_where_there_is_one() {
    let offered = |aircraft: &Aircraft| {
        let [bar, page]: [Vec<DataField>; 2] = [
            DataField::of_the_bar(aircraft).collect(),
            DataField::of_the_page(aircraft).collect(),
        ];
        [CO, CABIN].map(|field| [bar.contains(&field), page.contains(&field)])
    };
    let mut aircraft = c172s("N642SP");
    assert_eq!(offered(&aircraft), [[false; 2]; 2]);
    aircraft.fitted.co_detector = Some(CoDetector::default());
    assert_eq!(offered(&aircraft), [[true, false], [true, true]]);
}
