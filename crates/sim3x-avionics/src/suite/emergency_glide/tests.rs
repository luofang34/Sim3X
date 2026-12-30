//! A glide without the engine, flown.

mod course;
mod endings;
mod voices;
mod ways;

use alloc::vec::Vec;

use super::GlideCommand::{self, Activate, Cancel, NavigatorKey, Switch};
use crate::aircraft::GlideControl;
use crate::command::{Command, NavCommand, Select};
use crate::demo::{FIELD, FIELD_FT, Flier};
use crate::navdata::NavDb;
use crate::refusal::Refusal;
use crate::suite::afcs::{AfcsKey, Lateral, Vertical};
use crate::suite::alerts::{AlertLevel, Away, Sound, WhereTo};
use crate::suite::fms::PlanSource;
use crate::suite::nav::NavSource;
use crate::suite::radios::GUARD_KHZ;

/// Long enough for the avionics to look around once more, seconds.
const LOOKS_S: f64 = 6.0;

/// An aircraft fitted with everything, `nm` west of the airport and `above_ft` over it, that
/// flies toward `heading` without its engine.
fn silent(nm: f64, above_ft: f64, heading: f64) -> Flier {
    let mut flier = Flier::at(270.0, nm, heading);
    flier.suite.aircraft.navigators.emergency_glide = GlideControl::Switch;
    flier.altitude_ft = FIELD_FT + above_ft;
    flier.fly(LOOKS_S);
    flier.thrust = 0.0;
    flier
}

/// Where an airport is said to be, at so many half miles.
const fn at(hour: u8, half_miles: u8) -> WhereTo {
    WhereTo {
        hour,
        away: Away::HalfMiles(half_miles),
    }
}

fn ask(flier: &mut Flier, glide: GlideCommand) -> Result<(), Refusal> {
    flier.ask(Command::EmergencyGlide(glide))
}

/// Where the glide goes.
fn destination(flier: &Flier) -> Option<&str> {
    let active = flier.suite.emergency_glide.active.as_ref()?;
    Some(active.to.as_ref()?.airport.ident.as_str())
}

fn miles(flier: &Flier) -> f64 {
    flier.at.distance_nm(FIELD)
}

/// What is said of the glide in the next `seconds`, and how far the airport is and how high
/// the aircraft over it each time.
fn hear(flier: &mut Flier, seconds: f64) -> Vec<(Sound, f64, f64)> {
    let mut heard = Vec::new();
    let mut last = flier.suite.alerts.last_serial();
    for _ in 0..(seconds / 0.1) as u32 {
        flier.fly(0.1);
        let sounds = flier.suite.alerts.sounds_after(last);
        let place = (miles(flier), flier.altitude_ft - FIELD_FT);
        heard.extend(sounds.map(|(_, sound)| (sound, place.0, place.1)));
        last = flier.suite.alerts.last_serial();
    }
    heard.retain(|(sound, ..)| is_of_the_glide(*sound));
    heard
}

const fn is_of_the_glide(sound: Sound) -> bool {
    matches!(
        sound,
        Sound::AirportAt(_)
            | Sound::Land(_)
            | Sound::ApproachingAirport
            | Sound::DisconnectAutopilot
            | Sound::AirportOutOfRange
            | Sound::NoAirports
            | Sound::GlideActive
            | Sound::GlideCancelled
            | Sound::GlideFailed
            | Sound::TwoThousand
            | Sound::OneThousand
            | Sound::FiveHundred
            | Sound::EngagingAutopilot
    )
}

fn said(heard: &[(Sound, f64, f64)]) -> Vec<Sound> {
    heard.iter().map(|(sound, ..)| *sound).collect()
}

/// The last sound there was.
fn last_sound(flier: &Flier) -> Sound {
    flier.suite.alerts.sounds.back().unwrap().1
}

#[test]
fn an_aircraft_without_such_a_navigator_knows_nothing_of_it() {
    let mut flier = silent(5.0, 5_000.0, 90.0);
    flier.suite.aircraft.navigators.emergency_glide = GlideControl::None;
    flier.fly(LOOKS_S);
    let before = flier.suite.clone();
    for glide in [Activate, Switch, NavigatorKey, Cancel] {
        assert_eq!(ask(&mut flier, glide), Err(Refusal::NotInstalled));
    }
    assert!(!flier.suite.can_begin_glide());
    assert_eq!(flier.suite.afcs, before.afcs);
    assert_eq!(flier.suite.fms, before.fms);
}

#[test]
fn it_arms_a_thousand_feet_up_and_disarms_near_the_ground() {
    let mut flier = silent(5.0, 900.0, 90.0);
    let mut armed_at = |above_ft: f64| {
        (flier.altitude_ft, flier.vs_fpm) = (FIELD_FT + above_ft, 0.0);
        flier.fly(0.1);
        flier.suite.can_begin_glide()
    };
    // It was never high enough yet.
    for (above_ft, armed) in [
        (900.0, false),
        (1_010.0, true),
        (900.0, true),
        (210.0, true),
        (190.0, false),
        (900.0, false),
        (1_010.0, true),
    ] {
        assert_eq!(armed_at(above_ft), armed, "{above_ft}");
    }
    // Over ground nobody knows it stays as it was.
    flier.world.uncharted = [(flier.at, 5.0)].into();
    flier.fly(0.1);
    assert_eq!(flier.suite.flight.above_ground_ft, None);
    assert!(flier.suite.can_begin_glide());
    flier.fault = |sensed| sensed.on_ground = true;
    flier.fly(0.1);
    assert!(!flier.suite.can_begin_glide());
    assert_eq!(ask(&mut flier, Activate), Err(Refusal::NotArmed));
}

#[test]
fn it_flies_straight_to_the_airport_at_the_best_speed() {
    let mut flier = silent(7.0, 6_000.0, 20.0);
    // Another plan is flown with the display's own receiver, and the needle is a station's.
    flier.send(Command::Plan(crate::suite::fms::PlanCommand::Source(
        PlanSource::Internal,
    )));
    let source = NavSource::Vloc(0);
    flier.send(Command::Nav(NavCommand::Source(source)));
    flier.send(Command::Afcs(AfcsKey::Heading));
    flier.send(Command::Select(Select::Altitude(4_000.0)));
    flier.fly(1.0);
    assert!(!flier.suite.afcs.is_engaged());
    ask(&mut flier, Activate).unwrap();

    let suite = &flier.suite;
    assert_eq!(destination(&flier), Some("KTST"));
    assert_eq!(suite.fms.source, PlanSource::Navigator);
    assert_eq!(suite.nav.source, NavSource::Gps);
    assert_eq!(suite.fms.leg.as_ref().unwrap().to.ident(), "KTST");
    assert!(suite.fms.plan.legs.is_empty());
    let afcs = &suite.afcs;
    assert!(afcs.is_engaged() && afcs.director().is_some());
    assert_eq!(
        (afcs.lateral(), afcs.vertical()),
        (Some(Lateral::Gps), Some(Vertical::Glide))
    );
    assert_eq!(afcs.vertical_armed().modes().count(), 0);
    assert_eq!(afcs.lateral_armed(), None);
    let slowest = suite.aircraft.autopilot.ranges.airspeed_kt.least;
    let wanted = suite.aircraft.glide_kt.max(slowest);
    assert!((afcs.reference().unwrap().number() - wanted).abs() < 1e-9);
    let tower = flier.world.airport("KTST").unwrap().called().unwrap().khz;
    assert_eq!(suite.radios.com[0].standby_khz, tower);
    // The airport is east, and the nose points north by east.
    assert_eq!(last_sound(&flier), Sound::AirportAt(at(2, 14)));

    // The selected altitude is passed.
    flier.fly(240.0);
    assert!(flier.altitude_ft < 3_800.0, "{}", flier.altitude_ft);
    let suite = &flier.suite;
    assert_eq!(suite.afcs.vertical(), Some(Vertical::Glide));
    assert_eq!(suite.afcs.shown().speed.beyond, None);
    let ias = suite.sensed.air.unwrap().ias_kt;
    assert!((ias - wanted).abs() < 2.0, "{ias}");
    let across_nm = suite.fms.guidance.unwrap().across_nm.unwrap();
    assert!(across_nm.abs() < 0.1, "{across_nm}");
    let glide = suite.alerts.crew.iter().find(|alert| alert.text == "GLIDE");
    assert_eq!(glide.unwrap().level, AlertLevel::Caution);
}

#[test]
fn the_crew_is_told_where_to_look_and_when_to_land() {
    let mut flier = silent(9.0, 7_500.0, 90.0);
    ask(&mut flier, Activate).unwrap();
    assert_eq!(last_sound(&flier), Sound::AirportAt(at(12, 18)));
    let heard = hear(&mut flier, 700.0);
    let ahead = at(12, 4);
    let mut calls = said(&heard);
    calls.dedup();
    assert_eq!(
        calls,
        [
            Sound::ApproachingAirport,
            Sound::Land(ahead),
            Sound::DisconnectAutopilot,
            // The terrain alerts call it near any destination.
            Sound::FiveHundred,
            Sound::DisconnectAutopilot
        ],
        "{heard:?}"
    );
    let [near, land, disconnect, ..] = heard[..] else {
        panic!("{heard:?}");
    };
    assert!((3.9..=4.0).contains(&near.1), "{near:?}");
    assert!((1.9..=2.0).contains(&land.1), "{land:?}");
    // Only where a turn back to the airport leaves no more than 2,000 ft over it. The turn
    // costs some 800.
    assert!((2_500.0..3_000.0).contains(&disconnect.2), "{disconnect:?}");
}

#[test]
fn every_ten_seconds_after_it_the_pilot_is_told_to_disconnect() {
    let mut flier = silent(3.0, 2_300.0, 90.0);
    ask(&mut flier, Activate).unwrap();
    assert!(flier.fly_until(200.0, |flier| matches!(last_sound(flier), Sound::Land(_))));
    assert!(said(&hear(&mut flier, 0.5)).is_empty());
    for _ in 0..3 {
        assert!(said(&hear(&mut flier, 9.0)).is_empty());
        assert_eq!(said(&hear(&mut flier, 1.0)), [Sound::DisconnectAutopilot]);
    }
    flier.send(Command::Afcs(AfcsKey::Autopilot));
    assert!(said(&hear(&mut flier, 20.0)).is_empty());
    // Whoever has the controls already is not told.
    let mut flier = silent(3.0, 2_300.0, 90.0);
    ask(&mut flier, Activate).unwrap();
    assert!(flier.fly_until(200.0, |flier| matches!(last_sound(flier), Sound::Land(_))));
    flier.send(Command::Afcs(AfcsKey::Autopilot));
    assert!(said(&hear(&mut flier, 20.0)).is_empty());
}

#[test]
fn near_the_airport_the_servos_are_left_alone() {
    for (coupled, nm) in [(false, 1.5), (true, 1.5), (false, 2.5)] {
        let mut flier = silent(nm, 2_800.0, 180.0);
        if coupled {
            flier.send(Command::Afcs(AfcsKey::Autopilot));
        }
        ask(&mut flier, Activate).unwrap();
        assert_eq!(flier.suite.afcs.is_engaged(), coupled || nm > 2.0, "{nm}");
        assert_eq!(flier.suite.afcs.vertical(), Some(Vertical::Glide));
        let away = Away::of(miles(&flier));
        let heard = WhereTo { hour: 9, away };
        let first = match nm > 2.0 {
            true => Sound::AirportAt(heard),
            false => Sound::Land(heard),
        };
        assert_eq!(last_sound(&flier), first);
        assert!(!said(&hear(&mut flier, 8.0)).contains(&Sound::AirportOutOfRange));
    }
}

#[test]
fn without_an_airport_it_glides_straight_on() {
    let mut flier = silent(30.0, 3_300.0, 360.0);
    flier.hands = Some([15.0, 2.0]);
    flier.fly(3.0);
    let plan = flier.suite.fms.clone();
    ask(&mut flier, Activate).unwrap();
    assert_eq!(destination(&flier), None);
    assert_eq!(last_sound(&flier), Sound::NoAirports);
    let suite = &flier.suite;
    assert!(suite.afcs.is_engaged());
    assert_eq!(
        (suite.afcs.lateral(), suite.afcs.vertical()),
        (Some(Lateral::Roll), Some(Vertical::Glide))
    );
    assert!(suite.afcs.director().unwrap().kept_bank_deg.unwrap().abs() < 1e-9);
    assert_eq!(suite.radios.com[0].standby_khz, GUARD_KHZ);
    assert_eq!(suite.fms.plan, plan.plan);
    assert_eq!(suite.fms.leg, plan.leg);
    let heard = hear(&mut flier, 330.0);
    let heights = [Sound::TwoThousand, Sound::OneThousand, Sound::FiveHundred];
    assert_eq!(said(&heard), heights);
    for ((_, _, above_ft), passed) in heard.iter().zip([2_000.0, 1_000.0, 500.0]) {
        assert!((above_ft - passed).abs() < 20.0, "{above_ft}");
    }
    assert!(flier.roll_deg.abs() < 1.0);
}

/// The director asks for no more than 30 degrees of bank in any mode (p. 301), and a glide
/// turns with as much, for height is lost all the way round.
#[test]
fn a_glide_turns_to_the_airport_with_the_steepest_bank_of_the_director() {
    let mut flier = silent(6.0, 6_000.0, 270.0);
    ask(&mut flier, Activate).unwrap();
    let mut steepest = 0.0_f64;
    for _ in 0..200 {
        flier.fly(0.1);
        steepest = steepest.max(
            flier
                .suite
                .afcs
                .director()
                .and_then(|on| on.commands)
                .unwrap()
                .roll_deg
                .abs(),
        );
    }
    assert!((steepest - 30.0).abs() < 1e-6, "{steepest}");
}
