//! The turn ahead: when it is told, and which turn is steep.

use alloc::boxed::Box;
use libm::tan;

use crate::command::{AlertCommand, Command, Setting};
use crate::demo::{FIELD, Flier, point};
use crate::navdata::{NavPoint, PointKind};
use crate::suite::fms::{PlanCommand, PlanEdit};
use crate::suite::settings::NextWaypointAlarm;

fn told(flier: &Flier, words: &str) -> bool {
    let mut messages = flier.suite.alerts.messages.iter();
    messages.any(|message| message.text.starts_with(words))
}

fn steep(flier: &Flier) -> bool {
    told(flier, "Steep Turn Ahead")
}

fn ete_s(flier: &Flier) -> f64 {
    flier.suite.fms.guidance.unwrap().ete_s.unwrap()
}

/// Eastbound to a waypoint four miles ahead, where the plan turns north for `nm` miles.
fn turning_north_for(nm: f64, alarm: NextWaypointAlarm) -> Flier {
    let mut flier = Flier::at(270.0, 24.0, 90.0);
    let bend = point("BEND", PointKind::Fix, 270.0, 20.0);
    let last = NavPoint {
        at: bend.at.moved(0.0, nm),
        ..point("LAST", PointKind::Fix, 0.0, 0.0)
    };
    assert!(bend.at.distance_nm(FIELD) > 19.0);
    for (index, point) in [bend, last].into_iter().enumerate() {
        let insert = PlanCommand::Edit(PlanEdit::Insert(index, Box::new(point)));
        flier.ask(Command::Plan(insert)).unwrap();
    }
    flier
        .ask(Command::Plan(PlanCommand::ActivateLeg(0)))
        .unwrap();
    let mut alarms = flier.suite.settings.alarms;
    alarms.next_waypoint = alarm;
    flier.send(Command::Set(Setting::Alarms(alarms)));
    flier.fly(1.0);
    flier
}

/// Miles a turn of 90 degrees with a bank of `bank_deg` takes from its beginning to the
/// waypoint: the radius of the turn, by the rule every handbook has, V² / 11.26 tan φ in feet.
fn room_nm(flier: &Flier, bank_deg: f64) -> f64 {
    let speed = flier.suite.sensed.gps.unwrap().ground_speed_kt;
    speed * speed / (11.26 * tan(bank_deg.to_radians())) / 6_076.12
}

#[test]
fn a_steep_turn_is_told_a_minute_ahead_whatever_the_alarm_is_set_to() {
    for alarm in [
        NextWaypointAlarm::Off,
        NextWaypointAlarm::Time(15),
        NextWaypointAlarm::Distance(3.0),
    ] {
        let mut flier = turning_north_for(0.1, alarm);
        assert!(!steep(&flier));
        assert!(flier.fly_until(300.0, steep), "{alarm:?}");
        let ahead = ete_s(&flier);
        assert!((59.0..=60.0).contains(&ahead), "{alarm:?}: {ahead}");
        let track = matches!(alarm, NextWaypointAlarm::Distance(_));
        assert_eq!(told(&flier, "Next DTK"), track, "{alarm:?}");
        // It holds until the turn, and goes with it.
        flier.send(Command::Alert(AlertCommand::SeeMessages));
        let turned = |f: &Flier| f.suite.fms.active_index() == Some(1);
        while !turned(&flier) {
            assert!(steep(&flier), "{alarm:?}");
            flier.fly(0.5);
        }
        flier.fly(0.2);
        assert!(!steep(&flier), "{alarm:?}");
    }
}

#[test]
fn a_turn_is_steep_that_needs_more_than_twenty_five_degrees_of_bank() {
    let off = NextWaypointAlarm::Off;
    let flier = turning_north_for(1.0, off);
    for (bank_deg, is_steep) in [(24.0, false), (26.0, true)] {
        let mut flier = turning_north_for(room_nm(&flier, bank_deg), off);
        let near = |f: &Flier| ete_s(f) < 40.0;
        assert!(flier.fly_until(300.0, near));
        assert_eq!(steep(&flier), is_steep, "{bank_deg}");
    }
}

#[test]
fn the_track_that_follows_is_told_only_with_its_alarm() {
    let mut flier = turning_north_for(5.0, NextWaypointAlarm::Time(30));
    assert!(flier.fly_until(300.0, |f| told(f, "Next DTK")));
    assert!((29.0..=30.0).contains(&ete_s(&flier)), "{}", ete_s(&flier));
    let mut alarms = flier.suite.settings.alarms;
    alarms.next_waypoint = NextWaypointAlarm::Off;
    flier.send(Command::Set(Setting::Alarms(alarms)));
    flier.send(Command::Alert(AlertCommand::SeeMessages));
    flier.fly(0.2);
    assert!(!told(&flier, "Next DTK"));
}
