//! The display as it is set up in N642SP: the wide engine strip with what it does in yellow,
//! in red and at rest, and the start-up page in its half.

use sim3x_avionics::Command;
use sim3x_avionics::aircraft::n642sp;
use sim3x_avionics::command::Setting;
use sim3x_avionics::demo::{FIELD, FIELD_FT, Flier};
use sim3x_avionics::sensed::Sensed;
use sim3x_avionics::suite::settings::Side;
use sim3x_avionics::suite::updates::DatabaseCommand;

use super::super::crew::Crew;
use super::super::databases::{card, tell};
use super::Shot;
use crate::unit::Key;
use crate::unit::act::{Page, Popup};
use crate::unit::style::flash;

pub(super) const SHOTS: &[Shot] = &[
    ("57-n642sp-flight", |crew| *crew = with(|_| {})),
    ("57-n642sp-flight-whole", |crew| {
        *crew = with(|_| {});
        crew.hold(Key::Back);
        crew.pass(0.5);
    }),
    ("57-n642sp-strip-right", |crew| {
        *crew = with(yellow);
        let mut display = crew.flier.suite.settings.display;
        display.engine_side = Side::Right;
        crew.flier.send(Command::Set(Setting::Display(display)));
        crew.look();
    }),
    ("57-n642sp-yellow", |crew| *crew = with(yellow)),
    ("57-n642sp-red", |crew| *crew = lit(with(red))),
    ("57-n642sp-engine-page", |crew| {
        *crew = with(yellow);
        crew.unit.state.show(Page::Engine);
        crew.look();
    }),
    ("57-n642sp-engine-off", |crew| *crew = lit(with(parked))),
    ("57-n642sp-engine-off-whole", |crew| {
        *crew = with(parked);
        crew.hold(Key::Back);
        crew.pass(0.5);
    }),
    ("57-n642sp-start-up", |crew| *crew = lit(starting())),
    ("57-n642sp-start-up-window", |crew| {
        *crew = starting();
        crew.open(Popup::Timer);
    }),
    ("57-n642sp-start-up-card", |crew| {
        *crew = starting();
        tell(crew, DatabaseCommand::Slot(card()));
    }),
];

/// Under way with what `fault` does to the sensors.
fn with(fault: fn(&mut Sensed)) -> Crew {
    let mut crew = Crew::aboard();
    crew.flier = Flier::touring_in(n642sp());
    crew.flier.fault = fault;
    crew.look();
    let mut crew = crew.over_ground();
    crew.pass(6.0);
    crew
}

/// As power comes on with the engine off.
fn starting() -> Crew {
    let mut crew = Crew::at_startup_of(Flier::touring_in(n642sp()));
    crew.flier.fault = parked;
    crew.pass(6.0);
    crew
}

/// A little later, when the plates that flash show: they go away in the first half of every
/// half second.
fn lit(mut crew: Crew) -> Crew {
    while flash(2.0 * crew.now.as_secs_f64()) {
        crew.pass(0.05);
    }
    crew
}

fn yellow(sensed: &mut Sensed) {
    let engine = &mut sensed.engine;
    engine.oil_psi = Some(41.0);
    engine.fuel_left_gal = Some(4.0);
    engine.amps = Some(-12.0);
    engine.cht_f = [402.0, 441.0, 468.0, 433.0].map(Some);
}

fn red(sensed: &mut Sensed) {
    let engine = &mut sensed.engine;
    engine.rpm = Some(2_730.0);
    engine.oil_psi = Some(15.0);
    engine.oil_f = Some(248.0);
    engine.volts = Some(18.6);
    engine.fuel_right_gal = Some(0.8);
}

/// On the field with the engine off and the battery on.
fn parked(sensed: &mut Sensed) {
    sensed.on_ground = true;
    if let Some(air) = &mut sensed.air {
        (air.ias_kt, air.pressure_alt_ft, air.vs_fpm) = (0.0, FIELD_FT, 0.0);
    }
    if let Some(fix) = &mut sensed.gps {
        (fix.at, fix.altitude_ft) = (FIELD, Some(FIELD_FT));
        fix.ground_speed_kt = 0.0;
    }
    if let Some(attitude) = &mut sensed.attitude {
        (attitude.pitch_deg, attitude.roll_deg) = (0.0, 0.0);
    }
    let engine = &mut sensed.engine;
    engine.rpm = Some(0.0);
    engine.fuel_flow_gph = Some(0.0);
    engine.fuel_psi = Some(0.0);
    engine.oil_psi = Some(0.0);
    engine.oil_f = Some(70.0);
    engine.cht_f = [Some(70.0); 4];
    engine.egt_f = [Some(70.0); 4];
    engine.volts = Some(24.1);
    engine.amps = Some(-11.0);
}
