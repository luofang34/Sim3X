//! The flight deck in flights of the simulator, as its window flies them.

mod audio;
mod by_hand;
mod charts;
mod cockpit;
mod dated;
mod disk;
mod elsewhere;
mod faults;
mod flight;
mod lamps;
mod lights;
mod on_screen;
mod pictures;
mod route;
mod units;
mod updated;
mod weighing;

use std::any::Any;

use sim_core::ControlInputs;
use sim3x_avionics::command::{Command, Select};
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::suite::afcs::AfcsKey;
use sim3x_avionics::suite::fms::{Answer, FlightPlan, PlanCommand};
use sim3x_avionics::{Suite, sensed::Sensed};
use simulate_app::Equipment;
use simulate_app::bench::Bench;

use crate::panel::DeckPanel;
use crate::{FlightDeck, Options, install};

/// The pilot sets the power and leaves the rest to the autopilot.
const CRUISE: ControlInputs = ControlInputs {
    pitch: 0.0,
    roll: 0.0,
    yaw: 0.0,
    throttle: 0.72,
};
const FRAME_S: f64 = 0.05;

/// N642SP in the air with `options`.
fn n642sp(options: Options) -> Bench {
    Bench::new(install(Equipment::default(), options)).unwrap()
}

fn fly(bench: &mut Bench, seconds: f64) {
    bench.fly(seconds, FRAME_S, CRUISE).unwrap();
}

fn deck(bench: &Bench) -> Option<&FlightDeck> {
    let avionics: &dyn Any = bench.avionics()?;
    avionics.downcast_ref()
}

fn deck_mut(bench: &mut Bench) -> &mut FlightDeck {
    let avionics: &mut dyn Any = bench.avionics_mut().unwrap();
    avionics.downcast_mut().unwrap()
}

fn suite(bench: &Bench) -> &Suite {
    deck(bench).unwrap().suite()
}

fn sensed(bench: &Bench) -> &Sensed {
    &suite(bench).sensed
}

fn panel(bench: &mut Bench) -> &mut DeckPanel {
    let panel: &mut dyn Any = bench.panel().unwrap();
    panel.downcast_mut().unwrap()
}

fn on_panel(bench: &Bench) -> Vec<String> {
    let points = suite(bench).fms.plan.points();
    points.map(|point| point.ident.to_string()).collect()
}

/// The crew flies the route the panel says has come in.
fn accept(bench: &mut Bench) {
    let activate = Command::Plan(PlanCommand::Answer(Answer::Activate));
    deck_mut(bench).command(activate).unwrap();
}

/// A route up the bay, flown by the autopilot.
fn fly_up_the_bay(deck: &mut FlightDeck) {
    let here = deck.suite().sensed.gps.unwrap().at;
    let points = ["KDOV", "ENO", "KILG", "KPHL"].iter().filter_map(|ident| {
        let known = deck.database().named(ident, here);
        known.into_iter().next()
    });
    let plan = FlightPlan::through(points);
    for command in [
        Command::Plan(PlanCommand::Replace(Box::new(plan))),
        Command::Select(Select::Altitude(4_500.0)),
        Command::Afcs(AfcsKey::Autopilot),
        Command::Afcs(AfcsKey::Navigation),
    ] {
        deck.command(command).unwrap();
    }
}
