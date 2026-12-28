//! What is annunciated on the whole screen is annunciated in the split view too, or a sign
//! tells that something is left out.

use std::collections::BTreeSet;
use std::time::Duration;

use sim_glass::{Rect, Rgba8, Theme};

use sim3x_avionics::Command;
use sim3x_avionics::command::{AlertCommand, Setting};
use sim3x_avionics::sensed::{EngineSensors, Sensed};
use sim3x_avionics::suite::alerts::AlertLevel;
use sim3x_avionics::suite::settings::{GMeterView, Side};

use super::super::album::SHOTS;
use super::super::album::instruments::{cautions, much_fails, silent, warnings};
use super::super::crew::Crew;
use super::super::painted::{Mark, Shape};
use super::STRIP;
use crate::unit::painter::SCREEN;
use crate::unit::pfd::Layout;
use crate::unit::{Key, data_bar};

/// The flight instruments on the whole screen, or on their half of it, with the engine strip
/// on `side`.
fn pane(whole: bool, side: Side) -> Layout {
    let (_, rest) = SCREEN.split_top(data_bar::HEIGHT);
    let (middle, _) = rest.split_bottom(data_bar::STATUS_H);
    let pane = match side {
        Side::Left => middle.split_left(STRIP).1,
        Side::Right => middle.split_left(middle.w - STRIP).0,
    };
    let half = pane.split_left(pane.w / 2.0).0;
    Layout::new(if whole { pane } else { half })
}

/// The colour of the sign, if there is one: the triangle above the selected heading.
fn sign(crew: &Crew, at: &Layout) -> Option<Rgba8> {
    let place = Rect::new(at.compass.x - 145.0, at.compass.y - 205.0, 44.0, 44.0);
    let mut marks = crew.painted();
    marks.retain(|mark| {
        let within = mark.at.iter().all(|corner| place.contains(*corner));
        mark.shape == Shape::Filled && mark.at.len() == 3 && within
    });
    marks.first().map(|mark| mark.colour)
}

/// A crew whose sensors give what `fault` makes of them, and who has seen the alerts: they
/// no longer flash.
fn aware(whole: bool, side: Side, fault: fn(&mut Sensed)) -> Crew {
    let mut crew = Crew::aboard();
    if whole {
        crew.hold(Key::Back);
    }
    let mut display = crew.flier.suite.settings.display;
    display.engine_side = side;
    crew.flier.send(Command::Set(Setting::Display(display)));
    crew.flier.fault = fault;
    crew.pass(1.0);
    crew.flier.send(Command::Alert(AlertCommand::Acknowledge));
    crew.pass(0.2);
    crew
}

const SIDES: [Side; 2] = [Side::Left, Side::Right];

#[test]
fn a_caution_without_room_in_the_split_view_is_told_by_a_yellow_sign() {
    for side in SIDES {
        let mut crew = aware(false, side, cautions);
        assert_eq!(sign(&crew, &pane(false, side)), Some(Theme::YELLOW));
        // The whole screen has room for all of them, and the sign goes.
        crew.hold(Key::Back);
        assert_eq!(sign(&crew, &pane(true, side)), None);
        let alerts = crew.flier.suite.alerts.crew.iter();
        assert!(alerts.clone().count() > 4);
        assert!(
            alerts
                .into_iter()
                .all(|alert| !crew.words(&alert.text).is_empty())
        );
        // It is back with the split view, and goes with its cause.
        crew.hold(Key::Back);
        assert_eq!(sign(&crew, &pane(false, side)), Some(Theme::YELLOW));
        crew.flier.fault = silent;
        crew.pass(1.0);
        assert_eq!(sign(&crew, &pane(false, side)), None);
    }
}

#[test]
fn a_warning_without_room_in_the_split_view_is_told_by_a_red_sign() {
    for side in SIDES {
        let mut crew = aware(false, side, warnings);
        assert_eq!(sign(&crew, &pane(false, side)), Some(Theme::RED));
        crew.hold(Key::Back);
        assert_eq!(sign(&crew, &pane(true, side)), None);
    }
}

/// Faults that between them raise every alert this aircraft can have.
const FAULTS: &[fn(&mut Sensed)] = &[
    |_| {},
    silent,
    cautions,
    warnings,
    much_fails,
    |sensed| sensed.attitude = None,
    |sensed| sensed.air = None,
    |sensed| {
        (sensed.attitude, sensed.air) = (None, None);
        sensed.engine = EngineSensors::default();
        silent(sensed);
    },
    |sensed| sensed.engine.volts = Some(33.0),
];

/// The warnings and cautions this aircraft can have.
const ALERTS: [&str; 18] = [
    "ADC FAIL",
    "ADC REVERT",
    "AHRS FAIL",
    "AHRS REVERT",
    "AMPS",
    "AOA FAIL",
    "EIS FAIL",
    "FUEL PRESS",
    "FUEL QTY L",
    "FUEL QTY R",
    "HIGH CHT",
    "HIGH RPM",
    "HIGH VOLTS",
    "L FUEL LOW",
    "LOW VOLTS",
    "OIL PRESS",
    "OIL TEMP",
    "R FUEL LOW",
];

/// Every warning and caution is lettered, or the sign has its colour or a graver one.
#[test]
fn no_crew_alert_is_hidden_in_silence_in_either_view() {
    let mut told = BTreeSet::new();
    let views = [
        (false, Side::Left),
        (false, Side::Right),
        (true, Side::Left),
    ];
    for (whole, side) in views {
        for (index, fault) in FAULTS.iter().enumerate() {
            let crew = aware(whole, side, *fault);
            let at = pane(whole, side);
            let alerts = &crew.flier.suite.alerts.crew;
            let hidden = alerts
                .iter()
                .filter(|alert| crew.words(&alert.text).is_empty());
            let gravest = hidden.map(|alert| alert.level).max();
            let expected = match gravest {
                Some(AlertLevel::Warning) => Some(Theme::RED),
                Some(AlertLevel::Caution) => Some(Theme::YELLOW),
                _ => None,
            };
            let shown = sign(&crew, &at);
            if whole {
                // Beyond its lines there is the arrow at their foot.
                assert_eq!(shown, None);
                assert!(gravest.is_none() || alerts.len() > 7, "{index}: {alerts:?}");
            } else {
                assert_eq!(shown, expected, "{side:?} {index}: {alerts:?}");
            }
            let serious = alerts
                .iter()
                .filter(|alert| alert.level > AlertLevel::Advisory);
            told.extend(serious.map(|alert| alert.text.clone()));
        }
    }
    let told: Vec<&str> = told.iter().map(String::as_str).collect();
    assert_eq!(told, ALERTS);
}

/// The words of `area` that stand in red or yellow, or on a plate of that colour. What
/// flashes is looked for until it has been on.
fn annunciated(crew: &mut Crew, area: Rect) -> BTreeSet<String> {
    let alarming = |colour: Rgba8| colour == Theme::RED || colour == Theme::YELLOW;
    let mut found = BTreeSet::new();
    for _ in 0..8 {
        crew.now += Duration::from_millis(130);
        crew.look();
        let marks = crew.painted();
        let words = marks.iter().enumerate().filter_map(|(index, mark)| {
            let Shape::Word(text) = &mark.shape else {
                return None;
            };
            let at = mark.at[0];
            let beneath = marks[..index].iter().rev();
            let plate = beneath
                .into_iter()
                .find(|mark: &&Mark| mark.shape == Shape::Filled && mark.covers(at));
            let told = alarming(mark.colour) || plate.is_some_and(|plate| alarming(plate.colour));
            // The tag of an aircraft outside stands where it is seen, in a view that may be
            // narrower than the other.
            let tag = text.starts_with(['+', '-']);
            (area.contains(at) && told && !tag).then(|| text.clone())
        });
        found.extend(words);
    }
    found
}

/// Whatever the album shows in one view it shows in the other: each state of the autopilot,
/// of the ground, of the traffic and of the sensors.
#[test]
fn the_split_view_annunciates_what_the_whole_screen_does() {
    let shots = SHOTS.iter().flat_map(|shots| shots.iter());
    let states = shots.filter(|(name, _)| {
        let group = name.split('-').next().unwrap();
        ["06", "07", "12", "13", "25", "26"].contains(&group)
    });
    let mut seen = 0;
    for (name, act) in states {
        let mut crew = Crew::aboard();
        act(&mut crew);
        crew.unit.state.popups.clear();
        crew.look();
        let mut words = [false, true].map(|_| {
            let whole = !crew.unit.state.split;
            let at = pane(whole, Side::Left);
            let words = annunciated(&mut crew, at.area);
            let told = sign(&crew, &at).is_some();
            crew.hold(Key::Back);
            (whole, words, told)
        });
        words.sort_by_key(|(whole, ..)| *whole);
        let [(_, split, told), (_, whole, _)] = &words;
        let missing: Vec<_> = whole.difference(split).collect();
        assert!(
            missing.is_empty() || *told,
            "{name}: {missing:?} not in the split view"
        );
        seen += whole.len();
    }
    assert!(seen > 40, "{seen}");
}

#[test]
fn an_unusual_attitude_or_the_accelerometer_hides_no_alert() {
    for whole in [false, true] {
        let mut crew = aware(whole, Side::Left, |sensed| {
            sensed.engine.oil_psi = Some(12.0)
        });
        let mut pfd = crew.flier.suite.settings.pfd;
        pfd.g_meter = GMeterView::On;
        crew.flier.send(Command::Set(Setting::Pfd(pfd)));
        super::hold_attitude(&mut crew, 75.0, 0.0);
        assert!(crew.reads("OIL PRESS", Theme::RED), "{whole}");
    }
}
