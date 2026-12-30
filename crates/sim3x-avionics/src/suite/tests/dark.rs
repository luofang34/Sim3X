//! The display without power, and while it starts again.

use super::*;
use crate::command::Setting;
use crate::refusal::Refusal;
use crate::sensed::failures::Failure;
use crate::suite::afcs::{AfcsKey, Lateral, Vertical};
use crate::suite::settings::{EngineSetup, FuelUsedReset};
use crate::suite::timers::TimerCommand;

fn power(flier: &mut Flier, on: bool) {
    let supply = Failure::named("display-power").unwrap();
    if on {
        flier.failures.repair(supply);
    } else {
        flier.failures.fail(supply);
    }
    flier.fly(0.1);
}

fn is_on(flier: &Flier) -> bool {
    flier.suite.status.display.is_on()
}

/// Seconds until the display is on again.
fn start(flier: &mut Flier) -> f64 {
    let from_s = flier.uptime_s;
    assert!(flier.fly_until(60.0, is_on), "it never starts");
    flier.uptime_s - from_s
}

#[test]
fn a_display_starts_again_once_its_power_is_back() {
    let mut flier = Flier::touring();
    assert!(is_on(&flier));
    power(&mut flier, false);
    flier.fly(90.0);
    assert!(!is_on(&flier), "it has no power");
    power(&mut flier, true);
    let took = start(&mut flier);
    assert!((20.0..=30.0).contains(&took), "{took}");
    // The three keys do the same to one that has its power.
    flier.send(Command::RestartDisplay);
    assert!(!is_on(&flier));
    // It cannot be hurried.
    flier.fly(10.0);
    assert_eq!(flier.ask(Command::RestartDisplay), Err(Refusal::UnitSilent));
    let took = 10.0 + start(&mut flier);
    assert!((20.0..=30.0).contains(&took), "{took}");
}

/// What a unit keeps without power it still has; the rest begins anew.
#[test]
fn a_display_that_started_again_knows_what_it_keeps() {
    let mut flier = Flier::touring();
    let plan = flier.suite.fms.own.plan.clone();
    let com = TunerId::Com(0);
    flier.send(Command::Radio(RadioCommand::Active(com, 121_900)));
    flier.send(Command::Timer(TimerCommand::Start));
    let fuel_used_reset = FuelUsedReset::Auto;
    let setup = Setting::Engine(EngineSetup { fuel_used_reset });
    flier.send(Command::Set(setup));
    flier.fly(5.0);
    flier.suite.tanks.used_gal = 3.0;
    let used = flier.suite.engine.fuel_used().unwrap();
    assert!(used > 0.001, "{used}");
    let navigator = flier.suite.fms.navigator.flown.plan.clone();
    assert!(flier.suite.timers.user.elapsed_s > 4.0);
    flier.send(Command::RestartDisplay);
    start(&mut flier);
    flier.fly(1.0);
    let suite = &flier.suite;
    assert_eq!(suite.fms.own.plan, plan);
    assert_eq!(suite.timers.user.elapsed_s, 0.0);
    // The amount for the reminder to change tanks begins anew with every power cycle. The
    // fuel used does not: the flight goes on.
    assert!(suite.tanks.used_gal < 0.1);
    assert!(suite.engine.fuel_used().unwrap() > used);
    // Radios and the external navigator have a supply of their own.
    assert_eq!(suite.fms.navigator.flown.plan, navigator);
    assert_eq!(suite.radios.com[0].active_khz, 121_900);
    assert!(!told(suite, "stored data"), "nothing of the memory is lost");
}

/// The mode controller and the servos fly on without it, by the simplest modes.
#[test]
fn the_autopilot_lets_go_with_the_display_and_can_be_taken_back_without_a_director() {
    let mut flier = Flier::touring();
    for key in [AfcsKey::Autopilot, AfcsKey::Heading] {
        flier.send(Command::Afcs(key));
    }
    flier.fly(1.0);
    assert!(flier.suite.afcs.is_engaged());
    power(&mut flier, false);
    let afcs = &flier.suite.afcs;
    assert_eq!(
        (afcs.is_engaged(), afcs.director().is_some()),
        (false, false)
    );
    assert_eq!(afcs.disconnected().map(|how| how.by_itself), Some(true));
    for key in [
        AfcsKey::Heading,
        AfcsKey::Navigation,
        AfcsKey::Approach,
        AfcsKey::Director,
        AfcsKey::VerticalSpeed,
        AfcsKey::Airspeed,
    ] {
        let refused = flier.ask(Command::Afcs(key));
        assert_eq!(refused, Err(Refusal::UnitSilent), "{key:?}");
    }
    for command in [
        Command::Timer(TimerCommand::Start),
        Command::Select(Select::TurnHeading(1)),
    ] {
        assert_eq!(flier.ask(command), Err(Refusal::UnitSilent));
    }
    for key in [AfcsKey::Acknowledge, AfcsKey::Autopilot, AfcsKey::Altitude] {
        assert_eq!(flier.ask(Command::Afcs(key)), Ok(()), "{key:?}");
    }
    flier.fly(5.0);
    let afcs = &flier.suite.afcs;
    assert!(afcs.is_engaged() && afcs.director().and_then(|on| on.commands).is_some());
    assert_eq!(
        (afcs.lateral(), afcs.vertical()),
        (Some(Lateral::Roll), Some(Vertical::Altitude))
    );
    // It flies on when the display is back, and takes every key again.
    power(&mut flier, true);
    start(&mut flier);
    assert!(flier.suite.afcs.is_engaged());
    assert_eq!(flier.ask(Command::Afcs(AfcsKey::Heading)), Ok(()));
}

/// It is on whenever the system starts (190-02472-00, section 8.10), and in every display once its
/// power is back (190-02291-02, the note under "Disabling ESP").
#[test]
fn envelope_protection_is_on_again_once_the_display_has_started() {
    let mut flier = Flier::touring();
    let off = |flier: &Flier| {
        let mut crew = flier.suite.alerts.crew.iter();
        let told = crew.any(|alert| alert.text == "ESP OFF");
        assert_eq!(told, !flier.suite.afcs.shown().protection.is_on);
        told
    };
    for restart in [
        (|flier| flier.send(Command::RestartDisplay)) as fn(&mut Flier),
        |flier| {
            power(flier, false);
            power(flier, true);
        },
    ] {
        flier.send(Command::Afcs(AfcsKey::Protection(false)));
        flier.fly(1.0);
        assert!(off(&flier));
        restart(&mut flier);
        start(&mut flier);
        flier.fly(0.1);
        assert!(!off(&flier));
    }
}
