//! Weight and balance.

use super::*;
use crate::refusal::Refusal;
use crate::suite::load::LoadCommand;

fn loaded(commands: &[LoadCommand]) -> Suite {
    let mut suite = Suite::new(c172s("N12345"));
    for command in commands {
        suite.command(Command::Load(*command), &EmptyNavDb).unwrap();
    }
    suite
}

#[test]
fn the_moment_and_the_arm_follow_the_stations() {
    let suite = loaded(&[
        LoadCommand::Station(0, 340.0),
        LoadCommand::Station(2, 50.0),
        LoadCommand::Fuel(40.0),
    ]);
    let balance = suite.load.balance(&suite.aircraft, Some(10.0)).unwrap();
    let weight = 1_691.0 + 340.0 + 50.0 + 240.0;
    let moment = 1_691.0 * 39.9 + 340.0 * 37.0 + 50.0 * 95.0 + 240.0 * 48.0;
    assert!((balance.weight_lb - weight).abs() < 0.01);
    assert!((balance.moment() - moment).abs() < 1.0);
    assert!((balance.arm_in - moment / weight).abs() < 0.001);
}

#[test]
fn the_fuel_computer_gives_the_fuel_until_the_pilot_plans_with_another() {
    let mut suite = loaded(&[]);
    let fuel = suite.aircraft.mass.stations.len() - 1;
    let weight = |suite: &Suite, gal| suite.load.weight_at(fuel, &suite.aircraft, gal);
    let pounds = |suite: &Suite| weight(suite, Some(20.0)).unwrap();
    assert!((pounds(&suite) - 120.0).abs() < 0.01);
    // Without either of them the weight of the aircraft is not known.
    assert_eq!(weight(&suite, None), None);
    assert_eq!(suite.load.balance(&suite.aircraft, None), None);
    let plan = Command::Load(LoadCommand::Fuel(53.0));
    suite.command(plan, &EmptyNavDb).unwrap();
    assert!((pounds(&suite) - 318.0).abs() < 0.01);
    assert!(suite.load.balance(&suite.aircraft, None).is_some());
}

#[test]
fn an_overloaded_station_is_kept_and_known() {
    let suite = loaded(&[LoadCommand::Station(3, 80.0)]);
    let baggage = &suite.aircraft.mass.stations[3];
    assert!(baggage.holds(50.0));
    let carried = suite.load.weight_at(3, &suite.aircraft, None);
    assert!(!baggage.holds(carried.unwrap()));
}

#[test]
fn an_emptied_aircraft_weighs_what_it_weighs_empty() {
    let suite = loaded(&[LoadCommand::Station(1, 300.0), LoadCommand::Empty]);
    let balance = suite.load.balance(&suite.aircraft, Some(30.0)).unwrap();
    assert!((balance.weight_lb - 1_691.0).abs() < 0.01);
}

#[test]
fn no_weight_is_negative_or_endless() {
    let mut suite = loaded(&[]);
    let before = suite.load.clone();
    for command in [
        LoadCommand::Station(0, -1.0),
        LoadCommand::Station(0, f64::NAN),
        LoadCommand::Station(0, 10_000.0),
        LoadCommand::Fuel(f64::INFINITY),
    ] {
        let refused = suite.command(Command::Load(command), &EmptyNavDb);
        assert_eq!(refused, Err(Refusal::ValueOutOfRange));
    }
    let nowhere = Command::Load(LoadCommand::Station(9, 1.0));
    assert_eq!(
        suite.command(nowhere, &EmptyNavDb),
        Err(Refusal::NoSuchItem)
    );
    assert_eq!(suite.load, before);
}
