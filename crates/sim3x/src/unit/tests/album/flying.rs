//! The flight instruments, the annunciations and the flags.

use sim_glass::Knob;
use sim3x_avionics::Command;
use sim3x_avionics::command::TunerId;
use sim3x_avionics::command::{NavCommand, RadioCommand, Select, Setting, VnavCommand};
use sim3x_avionics::demo::{FIELD, Flier, LOCALIZER_KHZ, VOR_KHZ};
use sim3x_avionics::suite::afcs::AfcsKey;
use sim3x_avionics::suite::fms::PlanCommand;
use sim3x_avionics::suite::nav::{BearingSource, NavSource};
use sim3x_avionics::suite::settings::{GMeterView, Inset, PressureUnit, Units, WindView};
use sim3x_avionics::suite::vnav::VnavProfile;

use super::super::crew::Crew;
use super::{Shot, set_pfd};
use crate::unit::{HostTerrain, Key};

pub(super) fn full(crew: &mut Crew) {
    crew.hold(Key::Back);
}

pub(super) fn fly(crew: &mut Crew, keys: &[AfcsKey], seconds: f64) {
    for key in keys {
        crew.flier.send(Command::Afcs(*key));
    }
    crew.pass(seconds);
}

/// On the way to the runway with the localizer tuned and shown.
pub(super) fn inbound(crew: &mut Crew, nm: f64, altitude_ft: f64) {
    let mut flier = Flier::touring();
    flier.at = FIELD.moved(270.0, nm);
    flier.heading_true = 90.0;
    flier.altitude_ft = altitude_ft;
    flier.wind = [0.0; 2];
    let nav = TunerId::Nav(0);
    flier.send(Command::Radio(RadioCommand::Active(nav, LOCALIZER_KHZ)));
    flier.send(Command::Nav(NavCommand::Source(NavSource::Vloc(0))));
    flier.send(Command::Select(Select::Course(101.0)));
    flier.send(Command::Select(Select::Heading(101.0)));
    crew.flier = flier;
    crew.pass(1.0);
}

pub(super) fn vor(crew: &mut Crew) {
    let nav = TunerId::Nav(0);
    crew.flier
        .send(Command::Radio(RadioCommand::Active(nav, VOR_KHZ)));
    crew.flier
        .send(Command::Nav(NavCommand::Source(NavSource::Vloc(0))));
    crew.pass(1.0);
}

fn wind(crew: &mut Crew, view: WindView) {
    set_pfd(crew, |pfd| pfd.wind = view);
    crew.pass(1.0);
}

/// The hands put the aircraft in an attitude over the ground its host draws, and leave it
/// there.
fn attitude(crew: &mut Crew, roll_deg: f64, pitch_deg: f64) {
    crew.unit.set_terrain(HostTerrain::Whole);
    full(crew);
    crew.flier.hands = Some([roll_deg, pitch_deg]);
    crew.flier.roll_deg = roll_deg;
    crew.flier.pitch_deg = pitch_deg;
    crew.pass(0.3);
}

/// An attitude over the plain blue and brown.
fn plain_attitude(crew: &mut Crew, roll_deg: f64, pitch_deg: f64) {
    set_pfd(crew, |pfd| pfd.synthetic_vision = false);
    attitude(crew, roll_deg, pitch_deg);
}

pub(super) const SHOTS: &[Shot] = &[
    ("01-pfd-split", |crew| {
        *crew = Crew::aboard().over_ground();
        crew.pass(1.0);
    }),
    ("01-pfd-full", |crew| {
        *crew = Crew::aboard().over_ground();
        full(crew);
    }),
    ("01-pfd-full-without-ground", full),
    ("01-pfd-turn-right-20", |crew| attitude(crew, 20.0, 2.0)),
    ("01-pfd-turn-left-45", |crew| attitude(crew, -45.0, 0.0)),
    ("01-pfd-bank-70", |crew| attitude(crew, 70.0, 0.0)),
    ("01-pfd-pitch-up-7", |crew| attitude(crew, 0.0, 7.5)),
    ("01-pfd-pitch-down-7", |crew| attitude(crew, 5.0, -7.5)),
    ("01-pfd-plain-pitch-up-7", |crew| {
        plain_attitude(crew, 0.0, 7.5)
    }),
    ("01-pfd-plain-pitch-down-7", |crew| {
        plain_attitude(crew, 5.0, -7.5);
    }),
    ("01-pfd-plain-level", |crew| plain_attitude(crew, 0.0, 0.0)),
    ("01-pfd-pitch-up-35", |crew| attitude(crew, 0.0, 35.0)),
    ("01-pfd-pitch-up-55", |crew| attitude(crew, 5.0, 55.0)),
    ("01-pfd-pitch-down-25", |crew| attitude(crew, 0.0, -25.0)),
    ("02-speed-never-exceed", |crew| {
        full(crew);
        crew.flier.tas_kt = 176.0;
        crew.flier.trim_for(176.0);
        crew.pass(0.5);
    }),
    ("02-altitude-of-five-figures", |crew| {
        full(crew);
        crew.flier.send(Command::Select(Select::Altitude(12_500.0)));
        crew.flier.altitude_ft = 12_800.0;
        crew.pass(0.5);
    }),
    ("02-speed-low", |crew| {
        full(crew);
        crew.flier.tas_kt = 46.0;
        crew.flier.trim_for(46.0);
        crew.flier.hands = Some([0.0, 12.0]);
        crew.pass(0.5);
    }),
    ("02-baro-standard", |crew| {
        full(crew);
        crew.flier.send(Command::Select(Select::Baro(29.92)));
        crew.pass(1.0);
    }),
    ("02-baro-30.42-hectopascals", |crew| {
        full(crew);
        crew.flier.send(Command::Select(Select::Baro(30.42)));
        let units = Units {
            pressure: PressureUnit::Hectopascals,
            ..Units::default()
        };
        crew.flier.send(Command::Set(Setting::Units(units)));
        crew.pass(1.0);
    }),
    ("03-hsi-gps", |crew| {
        full(crew);
        crew.pass(2.0);
    }),
    ("03-hsi-vor", |crew| {
        full(crew);
        vor(crew);
    }),
    ("03-hsi-localizer-glideslope", |crew| {
        inbound(crew, 6.0, 1_900.0);
        full(crew);
    }),
    ("03-hsi-no-signal", |crew| {
        full(crew);
        crew.flier
            .send(Command::Nav(NavCommand::Source(NavSource::Vloc(1))));
        crew.pass(1.0);
    }),
    ("03-hsi-second-receiver", |crew| {
        full(crew);
        let tune = RadioCommand::Active(TunerId::Nav(1), VOR_KHZ);
        crew.flier.send(Command::Radio(tune));
        crew.flier
            .send(Command::Nav(NavCommand::Source(NavSource::Vloc(1))));
        crew.pass(1.0);
    }),
    ("03-hsi-bearing-pointers", |crew| {
        full(crew);
        for (pointer, source) in [(0, BearingSource::Gps), (1, BearingSource::NearestAirport)] {
            let bearing = NavCommand::Bearing(pointer, source);
            crew.flier.send(Command::Nav(bearing));
        }
        crew.pass(1.0);
    }),
    ("03-hsi-bearing-to-a-station", |crew| {
        full(crew);
        let tune = RadioCommand::Active(TunerId::Nav(1), VOR_KHZ);
        crew.flier.send(Command::Radio(tune));
        for (pointer, source) in [(0, BearingSource::Gps), (1, BearingSource::Vloc(1))] {
            let bearing = NavCommand::Bearing(pointer, source);
            crew.flier.send(Command::Nav(bearing));
        }
        crew.pass(1.0);
    }),
    ("03-hsi-obs", |crew| {
        full(crew);
        crew.flier.send(Command::Plan(PlanCommand::Obs(Some(75.0))));
        crew.pass(1.0);
    }),
    ("03-hsi-turning", |crew| {
        full(crew);
        crew.flier.hands = Some([15.0, 3.0]);
        crew.pass(6.0);
    }),
    ("03-hsi-knob-on-course-and-baro", |crew| {
        full(crew);
        crew.press(Knob::Left);
    }),
    ("04-wind-off", |crew| wind(crew, WindView::Off)),
    ("04-wind-components", |crew| {
        wind(crew, WindView::Components)
    }),
    ("04-g-meter", |crew| {
        full(crew);
        set_pfd(crew, |pfd| pfd.g_meter = GMeterView::On);
        crew.pass(1.0);
    }),
    ("04-g-meter-by-itself", |crew| {
        full(crew);
        crew.flier.fault = |sensed| {
            if let Some(attitude) = &mut sensed.attitude {
                attitude.normal_g = 2.8;
            }
        };
        crew.pass(1.0);
    }),
    ("04-insets-map-and-traffic", |crew| {
        full(crew);
        set_pfd(crew, |pfd| pfd.insets = [Inset::Map, Inset::Traffic]);
        crew.pass(1.0);
    }),
    ("04-insets-plan-and-nearest", |crew| {
        full(crew);
        let load = PlanCommand::Load {
            airport: "KTST".to_owned(),
            key: "R09".to_owned(),
            transition: Some("ALPHA".to_owned()),
            activate: false,
        };
        crew.flier.send(Command::Plan(load));
        crew.flier.send(Command::Plan(PlanCommand::ActivateLeg(2)));
        set_pfd(crew, |pfd| {
            pfd.insets = [Inset::FlightPlan, Inset::NearestAirports];
        });
        crew.pass(1.0);
    }),
    ("04-round-gauges", |crew| {
        full(crew);
        set_pfd(crew, |pfd| {
            pfd.round_gauges = true;
            pfd.round_attitude = true;
        });
        crew.pass(1.0);
    }),
    ("04-sky-pointer-dual-cue-no-terrain", |crew| {
        full(crew);
        set_pfd(crew, |pfd| {
            pfd.sky_pointer = true;
            pfd.dual_cue = true;
            pfd.synthetic_vision = false;
        });
        fly(crew, &[AfcsKey::Director], 1.0);
    }),
    ("05-vnav-before-descent", |crew| {
        full(crew);
        descend(crew, 6.5);
    }),
    ("05-vnav-on-path", |crew| {
        full(crew);
        descend(crew, 6.5);
        fly(
            crew,
            &[AfcsKey::Autopilot, AfcsKey::Navigation, AfcsKey::Descent],
            1.0,
        );
        crew.flier.send(Command::Select(Select::Altitude(1_200.0)));
        crew.flier
            .fly_until(900.0, |flier| flier.altitude_ft < 2_700.0);
        crew.pass(1.0);
    }),
    ("07-failed-attitude", |crew| {
        full(crew);
        crew.flier.fault = |sensed| sensed.attitude = None;
        crew.pass(2.0);
    }),
    ("07-failed-heading", |crew| {
        full(crew);
        crew.flier.fault = |sensed| {
            if let Some(attitude) = &mut sensed.attitude {
                attitude.heading_deg = None;
            }
        };
        crew.pass(2.0);
    }),
    ("07-doubtful-heading", |crew| {
        full(crew);
        crew.flier.failures.switch("magnetometer-disturbed", true);
        crew.pass(2.0);
    }),
    ("07-dark-display", |crew| {
        crew.flier.failures.switch("display-power", true);
        crew.pass(2.0);
    }),
    ("07-started-again", |crew| {
        crew.flier.send(Command::RestartDisplay);
        // The display is drawn once while it is dark, as a host draws it all the time.
        crew.pass(1.0);
        crew.pass(29.0);
    }),
    ("07-failed-air-data", |crew| {
        full(crew);
        crew.flier.fault = |sensed| sensed.air = None;
        crew.pass(2.0);
    }),
    ("07-failed-satellites", |crew| {
        full(crew);
        crew.flier.gps = false;
        crew.pass(8.0);
    }),
    ("07-failed-satellites-split", |crew| {
        crew.flier.gps = false;
        crew.pass(8.0);
    }),
    ("07-failed-everything", |crew| {
        crew.flier.gps = false;
        crew.flier.fault = |sensed| {
            sensed.air = None;
            sensed.attitude = None;
            sensed.engine = Default::default();
            sensed.nav = [None, None];
            sensed.traffic = None;
            sensed.weather = None;
        };
        crew.pass(8.0);
    }),
    ("07-standby-instrument-in-use", |crew| {
        full(crew);
        crew.flier.fault = |sensed| {
            sensed.standby = Some(sim3x_avionics::sensed::Standby {
                air: sensed.air.take(),
                attitude: sensed.attitude.take(),
                baro_inhg: None,
                bugs: None,
            });
        };
        crew.pass(2.0);
    }),
    ("08-marker-outer", |crew| marker(crew, 0)),
    ("08-marker-middle", |crew| marker(crew, 1)),
    ("08-marker-inner", |crew| marker(crew, 2)),
    ("08-descent-rate", |crew| {
        full(crew);
        crew.flier.altitude_ft = 1_500.0;
        crew.flier.hands = Some([0.0, -16.0]);
        crew.pass(6.0);
    }),
];

fn marker(crew: &mut Crew, which: u8) {
    full(crew);
    crew.flier.fault = match which {
        0 => |sensed| sensed.marker = Some(0),
        1 => |sensed| sensed.marker = Some(1),
        _ => |sensed| sensed.marker = Some(2),
    };
    crew.pass(0.5);
}

pub(in crate::unit::tests) fn descend(crew: &mut Crew, before_nm: f64) {
    let points = &crew.flier.suite.fms.plan.legs;
    let last = points.last().map(|planned| planned.ident().to_owned());
    let profile = VnavProfile {
        waypoint: last.unwrap(),
        rate_fpm: 500.0,
        altitude_ft: 1_200.0,
        above_waypoint: false,
        before_nm,
    };
    crew.flier
        .send(Command::Vnav(VnavCommand::Set(Some(profile))));
    crew.pass(2.0);
}
