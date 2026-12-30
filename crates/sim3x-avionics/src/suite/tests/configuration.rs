//! The configuration mode of the display, and the weight of the empty aircraft set up in it.

use super::*;
use crate::refusal::Refusal;
use crate::sensed::failures::Failure;
use crate::suite::DisplayPower;
use crate::suite::configuration::ConfigurationCommand::{
    self, EmptyArm, EmptyWeight, Enter, RestoreEmpty, SaveAndReboot,
};
use crate::suite::load::{Balance, LoadCommand};

/// What N642SP weighs by its papers.
const PAPERS: Balance = Balance {
    weight_lb: 1_697.42,
    arm_in: 40.26,
};

fn aboard() -> Flier {
    let mut flier = Flier::touring();
    flier.suite.aircraft = c172s("N642SP");
    flier
}

fn configure(flier: &mut Flier, command: ConfigurationCommand) -> Result<(), Refusal> {
    flier.ask(Command::Configure(command))
}

/// What is shown to be changed, while it can be.
fn set_up(flier: &Flier) -> Option<Balance> {
    match flier.suite.status.display {
        DisplayPower::Configuring(set_up) => Some(set_up.empty),
        _ => None,
    }
}

fn in_force(suite: &Suite) -> Balance {
    let mut suite = suite.clone();
    let mass = &suite.aircraft.mass;
    let empty = suite.load.empty_aircraft(mass);
    suite.load.command(LoadCommand::Empty).unwrap();
    // It is what the page of the pilot counts from.
    let counted = suite.load.balance(&suite.aircraft, None).unwrap();
    assert!((counted.weight_lb - empty.weight_lb).abs() < 1e-9);
    assert!((counted.arm_in - empty.arm_in).abs() < 1e-9);
    empty
}

fn entered(weight_lb: f64, arm_in: f64) -> Flier {
    let mut flier = aboard();
    for command in [Enter, EmptyWeight(weight_lb), EmptyArm(arm_in)] {
        assert_eq!(configure(&mut flier, command), Ok(()));
    }
    flier
}

fn start(flier: &mut Flier) {
    let is_on = |flier: &Flier| flier.suite.status.display.is_on();
    assert!(flier.fly_until(60.0, is_on), "it never starts");
}

#[test]
fn an_empty_weight_is_in_force_once_it_is_saved_and_outlasts_the_power() {
    let mut flier = entered(1_712.5, 40.6);
    let other = Balance {
        weight_lb: 1_712.5,
        arm_in: 40.6,
    };
    assert_eq!(set_up(&flier), Some(other));
    assert_eq!(in_force(&flier.suite), PAPERS, "nothing is saved yet");
    let before = flier.suite.memory();
    let mut by_its_keys = entered(1_712.5, 40.6);
    assert_eq!(configure(&mut flier, SaveAndReboot), Ok(()));
    assert!(flier.suite.status.display.is_dark(), "it starts again");
    start(&mut flier);
    assert_eq!(in_force(&flier.suite), other);
    assert_eq!(in_force(&flier.suite.restarted()), other);
    // Nothing else of the crew's is lost by it: what goes on meanwhile is as after a start by
    // the three keys, and the rest as it was.
    by_its_keys.send(Command::RestartDisplay);
    start(&mut by_its_keys);
    let mut after = flier.suite.memory();
    assert_eq!(after.settings, before.settings);
    assert_eq!(after.plans, before.plans);
    assert_eq!(after.load.as_mut().unwrap().empty.take(), Some(other));
    assert_eq!(after, by_its_keys.suite.memory());
}

#[test]
fn what_is_not_saved_goes_with_the_power() {
    let mut flier = entered(1_712.5, 40.6);
    let restart = Command::RestartDisplay;
    assert_eq!(flier.ask(restart), Ok(()), "its three keys still do that");
    start(&mut flier);
    assert_eq!(in_force(&flier.suite), PAPERS);
    let supply = Failure::named("display-power").unwrap();
    let mut flier = entered(1_712.5, 40.6);
    flier.failures.fail(supply);
    flier.fly(1.0);
    assert_eq!(flier.suite.status.display, DisplayPower::Off);
    assert_eq!(configure(&mut flier, Enter), Err(Refusal::UnitSilent));
    flier.failures.repair(supply);
    start(&mut flier);
    assert_eq!(in_force(&flier.suite), PAPERS);
}

/// The manual has no way back: this one is Sim3X's.
#[test]
fn the_way_back_leads_to_the_papers_of_the_aircraft_and_follows_them() {
    let mut flier = entered(1_712.5, 40.6);
    assert_eq!(configure(&mut flier, SaveAndReboot), Ok(()));
    start(&mut flier);
    for command in [Enter, RestoreEmpty] {
        assert_eq!(configure(&mut flier, command), Ok(()));
    }
    assert_eq!(set_up(&flier), Some(PAPERS));
    assert_eq!(configure(&mut flier, SaveAndReboot), Ok(()));
    start(&mut flier);
    assert_eq!(in_force(&flier.suite), PAPERS);
    assert_eq!(flier.suite.load.empty, None);
}

/// The manual has no limits: these are Sim3X's.
#[test]
fn an_aircraft_that_cannot_be_is_refused() {
    let mut flier = entered(1_712.5, 40.6);
    let before = set_up(&flier);
    for command in [
        EmptyWeight(1_499.9),
        EmptyWeight(2_550.1),
        EmptyWeight(-1_700.0),
        EmptyWeight(f64::NAN),
        EmptyWeight(f64::INFINITY),
        EmptyArm(34.99),
        EmptyArm(47.31),
        EmptyArm(f64::NAN),
    ] {
        let refused = configure(&mut flier, command);
        assert_eq!(refused, Err(Refusal::ValueOutOfRange), "{command:?}");
    }
    assert_eq!(set_up(&flier), before);
    for command in [
        EmptyWeight(1_500.0),
        EmptyWeight(2_550.0),
        EmptyArm(35.0),
        EmptyArm(47.3),
    ] {
        assert_eq!(configure(&mut flier, command), Ok(()), "{command:?}");
    }
}

/// Nor does one get into force that the memory holds and nobody can have entered.
#[test]
fn a_memory_with_an_aircraft_that_cannot_be_is_not_believed() {
    let weighing = |weight_lb: f64| {
        let mut memory = aboard().suite.memory();
        let load = memory.load.as_mut().unwrap();
        load.stations_lb[1] = 150.0;
        load.empty = Some(Balance {
            weight_lb,
            ..PAPERS
        });
        Suite::remembering(c172s("N642SP"), memory)
    };
    for (weight_lb, believed) in [(1_712.5, 1_712.5), (17.0, PAPERS.weight_lb)] {
        let suite = weighing(weight_lb);
        assert_eq!(in_force(&suite).weight_lb, believed);
        assert_eq!(suite.load.stations_lb[1], 150.0, "the load is as it was");
    }
}

#[test]
fn the_empty_weight_stays_when_the_aircraft_is_emptied() {
    let mut flier = entered(1_712.5, 40.6);
    assert_eq!(configure(&mut flier, SaveAndReboot), Ok(()));
    start(&mut flier);
    flier.send(Command::Load(LoadCommand::Empty));
    assert_eq!(in_force(&flier.suite).weight_lb, 1_712.5);
}

#[test]
fn nothing_is_set_up_outside_the_mode() {
    let mut flier = aboard();
    for command in [EmptyWeight(1_712.5), RestoreEmpty, SaveAndReboot] {
        assert_eq!(configure(&mut flier, command), Err(Refusal::NotArmed));
    }
    assert!(flier.suite.status.display.is_on());
}

/// The key may be held at any moment while it is dark, and hurries nothing.
#[test]
fn a_display_asked_while_it_starts_begins_with_the_mode_when_it_has_started() {
    let mut flier = aboard();
    flier.send(Command::RestartDisplay);
    let began_s = flier.uptime_s;
    flier.fly(3.0);
    assert_eq!(configure(&mut flier, Enter), Ok(()));
    let weigh = configure(&mut flier, EmptyWeight(1_712.5));
    assert_eq!(weigh, Err(Refusal::NotArmed), "it is still dark");
    let shown = |flier: &Flier| set_up(flier).is_some();
    assert!(flier.fly_until(60.0, shown));
    let took_s = flier.uptime_s - began_s;
    assert!((20.0..=30.0).contains(&took_s), "{took_s}");
    // It stays there until it is told to start again.
    flier.fly(90.0);
    assert_eq!(set_up(&flier), Some(PAPERS));
}

/// It is as beside a dark display: the units go on, and what the display does itself waits.
#[test]
fn the_units_go_on_beside_the_mode() {
    let mut flier = aboard();
    assert_eq!(configure(&mut flier, Enter), Ok(()));
    let tuned = RadioCommand::Active(TunerId::Com(0), 121_900);
    assert_eq!(flier.ask(Command::Radio(tuned)), Ok(()));
    let load = Command::Load(LoadCommand::Station(0, 340.0));
    assert_eq!(flier.ask(load), Err(Refusal::UnitSilent));
    assert_eq!(configure(&mut flier, SaveAndReboot), Ok(()));
    start(&mut flier);
    assert_eq!(flier.suite.radios.com[0].active_khz, 121_900);
}

#[test]
fn data_logging_setting_persists_across_reboot_and_power_cycle() {
    let mut flier = aboard();
    assert!(flier.suite.logs.data_logging);
    assert_eq!(configure(&mut flier, Enter), Ok(()));
    assert_eq!(
        configure(&mut flier, ConfigurationCommand::DataLogging(false)),
        Ok(())
    );
    assert!(flier.suite.logs.data_logging, "not saved yet");
    assert_eq!(configure(&mut flier, SaveAndReboot), Ok(()));
    start(&mut flier);
    assert!(!flier.suite.logs.data_logging);
    assert!(!flier.suite.restarted().logs.data_logging);
    assert_eq!(configure(&mut flier, Enter), Ok(()));
    assert_eq!(
        configure(&mut flier, ConfigurationCommand::DataLogging(true)),
        Ok(())
    );
    assert_eq!(configure(&mut flier, SaveAndReboot), Ok(()));
    start(&mut flier);
    assert!(flier.suite.logs.data_logging);
}
