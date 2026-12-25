use super::*;
use crate::command::Command;
use crate::demo::Flier;
use crate::suite::engine::{EngineCommand, EngineMonitor};

#[test]
fn a_row_holds_what_the_display_shows() {
    let mut flier = Flier::touring();
    flier.fly(30.0);
    let row = flier.suite.log_row();
    let value = |name: &str| {
        let cell = row.cells.iter().find(|cell| cell.name == name).unwrap();
        cell.value.clone()
    };
    let ias = flier.suite.sensed.air.unwrap().ias_kt;
    assert_eq!(value("Indicated airspeed"), format!("{ias:.1}"));
    assert_eq!(value("GPS state"), "3D Differential");
    assert!(value("RPM").parse::<f64>().unwrap() > 1_000.0);
    let (header, line) = (row.header(), row.line());
    assert_eq!(header.split(',').count(), row.cells.len(), "{header}");
    assert_eq!(line.split(',').count(), row.cells.len(), "{line}");
    assert!(header.contains("CHT4 (deg F)"), "{header}");
}

#[test]
fn what_is_not_measured_is_left_empty_in_its_own_column() {
    let mut flier = Flier::touring();
    flier.fly(2.0);
    let whole = flier.suite.log_row();
    flier.fault = |sensed| {
        sensed.air = None;
        sensed.gps = None;
    };
    flier.fly(1.0);
    let row = flier.suite.log_row();
    assert_eq!(row.header(), whole.header());
    let ias = row.cells.iter().find(|c| c.name == "Indicated airspeed");
    assert_eq!(ias.unwrap().value, "");
    // Nobody has told a new fuel computer what is in the tanks.
    let fuel = |suite: &Suite| {
        let cells = suite.log_row().cells.into_iter();
        let mut fuel = cells.filter(|cell| cell.name == "Fuel remaining");
        fuel.next().unwrap().value
    };
    flier.suite.engine = EngineMonitor::default();
    assert_eq!(fuel(&flier.suite), "");
    flier.send(Command::Engine(EngineCommand::FuelRemaining(31.0)));
    assert_eq!(fuel(&flier.suite), "31.0");
}

#[test]
fn a_text_with_commas_stays_one_value() {
    assert_eq!(quoted("OIL PRESS, \"LOW\""), "\"OIL PRESS, \"\"LOW\"\"\"");
    assert_eq!(quoted("KILG"), "KILG");
}
