//! What the aircraft weighs empty, by the simulator and by the display.

use sim_pack::builtin_c172s_package;
use sim3x_avionics::aircraft::StationKind;
use sim3x_avionics::suite::DisplayPower;
use sim3x_avionics::suite::configuration::ConfigurationCommand;

use super::disk::in_folder;
use super::*;

/// The number that begins after `opening` in `text`.
fn number(text: &str, opening: &str) -> f64 {
    let (_, after) = text.split_once(opening).unwrap();
    let (number, _) = after.split_once('<').unwrap();
    number.trim().parse().unwrap()
}

/// The display takes the weight and the arm of the papers for the aircraft without fuel, which
/// it has with the fuel that cannot be used. The simulator's file weighs it drained, and has
/// that fuel in the tanks: its `emptywt` is not what stands in the papers. Its stations are
/// measured from another place, which the tanks tell.
#[test]
fn the_simulator_and_the_display_weigh_the_same_empty_aircraft() {
    let package = builtin_c172s_package().unwrap();
    let model = package.asset("fdm/c172s.xml").unwrap();
    let model = std::str::from_utf8(model).unwrap();
    let mass = {
        let (_, after) = model.split_once("<mass_balance>").unwrap();
        after.split_once("</mass_balance>").unwrap().0
    };
    let bench = n642sp(Options::default());
    let aircraft = &suite(&bench).aircraft;
    let mut stations = aircraft.mass.stations.iter();
    let fuel = stations.find(|station| station.kind == StationKind::Fuel);
    let fuel_in = fuel.unwrap().arm_in;
    let drained_lb = number(mass, "<emptywt unit=\"LBS\">");
    let (_, balance) = mass
        .split_once("<location name=\"CG\" unit=\"IN\">")
        .unwrap();
    let balance_x = number(balance, "<x>");

    let tanks = model.split("<tank type=\"FUEL\">").skip(1).map(|tank| {
        let unusable_gal = number(tank, "<unusable-volume unit=\"GAL\">");
        [number(tank, "<x>"), unusable_gal * aircraft.fuel_lb_per_gal]
    });
    let tanks: Vec<_> = tanks.collect();
    let [[left_x, left_lb], [right_x, right_lb]] = tanks[..] else {
        panic!("{tanks:?}");
    };
    assert_eq!(left_x, right_x);
    let zero_x = left_x - fuel_in;
    let unusable_lb = left_lb + right_lb;
    let empty_lb = drained_lb + unusable_lb;
    let moment = drained_lb * (balance_x - zero_x) + unusable_lb * fuel_in;
    let arm_in = moment / empty_lb;

    let papers = aircraft.mass.empty_aircraft();
    let near = |simulated: f64, shown: f64| (simulated - shown).abs() < 0.005;
    assert!(
        near(empty_lb, papers.weight_lb),
        "{empty_lb} lb, {papers:?}"
    );
    assert!(near(arm_in, papers.arm_in), "{arm_in} in, {papers:?}");
}

#[test]
fn a_weight_that_is_saved_is_there_in_the_next_flight() {
    let folder = tempfile::tempdir().unwrap();
    let mut bench = n642sp(in_folder(folder.path()));
    fly(&mut bench, 0.2);
    for command in [
        ConfigurationCommand::Enter,
        ConfigurationCommand::EmptyWeight(1_712.5),
        ConfigurationCommand::SaveAndReboot,
    ] {
        let command = Command::Configure(command);
        deck_mut(&mut bench).command(command).unwrap();
    }
    fly(&mut bench, 30.0);
    let weighs = |bench: &Bench| {
        let suite = suite(bench);
        suite.load.empty_aircraft(&suite.aircraft.mass).weight_lb
    };
    assert_eq!(suite(&bench).status.display, DisplayPower::On);
    assert_eq!(weighs(&bench), 1_712.5);
    bench.close();
    let again = n642sp(in_folder(folder.path()));
    assert_eq!(weighs(&again), 1_712.5);
}
