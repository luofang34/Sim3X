//! The readouts round the instruments, the options of the flight display and the gauges that
//! lost their sensors.

use sim_glass::Knob;

use sim3x_avionics::Command;
use sim3x_avionics::command::{NavCommand, RadioCommand, Select, Setting, TunerId};
use sim3x_avionics::demo::{Flier, LOCALIZER_KHZ};
use sim3x_avionics::sensed::{EngineSensors, Standby};
use sim3x_avionics::suite::load::LoadCommand;
use sim3x_avionics::suite::nav::BearingSource;
use sim3x_avionics::suite::selections::Selections;
use sim3x_avionics::suite::settings::{DataField, Inset, KnobAction, WindView};

use super::super::crew::Crew;
use super::super::emergency::gliding;
use super::super::messages::alarmed;
use super::super::setup::drag_up;
use super::{Shot, set_pfd, show_page};
use crate::unit::Key;
use crate::unit::act::{
    Act, Entry, FieldPlace, Nearest, NumberFor, Page, Popup, Setup, Tabs, Tool,
};

/// The instruments alone, `seconds` after the crew did `act`.
fn alone(crew: &mut Crew, seconds: f64, act: impl FnOnce(&mut Crew)) {
    crew.hold(Key::Back);
    act(crew);
    crew.pass(seconds);
}

fn standby_set_to(crew: &mut Crew, fault: fn(&mut sim3x_avionics::sensed::Sensed)) {
    crew.flier.fault = fault;
}

fn standby(sensed: &mut sim3x_avionics::sensed::Sensed, inhg: f64) {
    sensed.standby = Some(Standby {
        air: sensed.air,
        attitude: sensed.attitude,
        baro_inhg: Some(inhg),
        bugs: None,
    });
}

pub(super) const SHOTS: &[Shot] = &[
    ("50-nothing-selected", |crew| {
        alone(crew, 0.5, |crew| {
            crew.flier.suite.selections = Selections::default();
            crew.flier.fault = |sensed| {
                if let Some(air) = &mut sensed.air {
                    air.ias_kt = 0.0;
                }
            };
        });
    }),
    ("50-wind-components", |crew| {
        alone(crew, 40.0, |crew| {
            set_pfd(crew, |pfd| pfd.wind = WindView::Components);
            crew.flier.wind = [-9.0, -14.0];
        });
    }),
    ("50-baro-synchronised", |crew| {
        standby_set_to(crew, |sensed| standby(sensed, 29.92));
        alone(crew, 5.0, |_| {});
        standby_set_to(crew, |sensed| standby(sensed, 30.05));
        crew.pass(0.2);
    }),
    ("50-warning-new", |crew| {
        alone(crew, 1.0, |crew| {
            crew.flier.fault = |sensed| sensed.engine.oil_f = Some(249.0);
        });
    }),
    ("50-alerts-more-than-seven", |crew| {
        alone(crew, 3.0, |crew| {
            crew.flier.fault = |sensed| {
                sensed.engine = EngineSensors {
                    oil_psi: Some(12.0),
                    oil_f: Some(249.0),
                    volts: Some(23.0),
                    fuel_left_gal: Some(3.0),
                    fuel_right_gal: Some(2.0),
                    ..sensed.engine
                };
                (sensed.attitude, sensed.air) = (None, None);
            };
        });
    }),
    ("50-timer-running", |crew| {
        crew.flier.send(Command::Timer(
            sim3x_avionics::suite::timers::TimerCommand::Start,
        ));
        alone(crew, 65.0, |_| {});
    }),
    ("50-knobs-swapped", |crew| {
        alone(crew, 0.2, |crew| {
            set_pfd(crew, |pfd| {
                pfd.press_toggles_knob = true;
                pfd.other_knob = KnobAction::CourseBaro;
            });
            crew.pass(0.1);
            crew.press(Knob::Left);
        });
    }),
    ("50-bearing-localizer", |crew| {
        alone(crew, 1.0, |crew| {
            for command in [
                Command::Radio(RadioCommand::Active(TunerId::Nav(0), LOCALIZER_KHZ)),
                Command::Nav(NavCommand::Bearing(0, BearingSource::Vloc(0))),
            ] {
                crew.flier.send(command);
            }
        });
    }),
    ("50-bearing-without-plan", |crew| {
        alone(crew, 1.0, |crew| {
            crew.flier = Flier::at(270.0, 20.0, 90.0);
            let gps = NavCommand::Bearing(0, BearingSource::Gps);
            crew.flier.send(Command::Nav(gps));
        });
    }),
    ("50-g-inset", |crew| {
        alone(crew, 1.0, |crew| {
            set_pfd(crew, |pfd| pfd.insets = [Inset::GMeter, Inset::Off]);
            crew.flier.hands = Some([50.0, 0.0]);
        });
    }),
    ("51-setup-pfd-lower", |crew| {
        crew.open(Popup::Setup(Setup::Pfd));
        drag_up(crew);
    }),
    ("51-minimums-button", |crew| {
        crew.flier
            .send(Command::Select(Select::Minimums(Some(2_990.0))));
        crew.flier.fault = |sensed| {
            if let Some(air) = &mut sensed.air {
                air.vs_fpm = -500.0;
            }
        };
        crew.flier.altitude_ft = 2_980.0;
        crew.pass(0.5);
        crew.open(Popup::PfdOptions);
    }),
    ("51-no-options", |crew| {
        show_page(crew, Page::Nearest(Nearest::Vor));
        crew.key(Key::Menu);
    }),
    ("52-engine-failed", |crew| {
        crew.flier.fault = |sensed| sensed.engine = EngineSensors::default();
        show_page(crew, Page::Engine);
    }),
    ("52-engine-failed-fuel", |crew| {
        crew.flier.fault = |sensed| {
            sensed.engine.fuel_right_gal = None;
            sensed.engine.fuel_psi = None;
        };
        crew.unit.state.tabs.insert(Tabs::Engine, 1);
        show_page(crew, Page::Engine);
    }),
    ("52-fuel-preset", |crew| {
        crew.unit.state.tabs.insert(Tabs::Engine, 1);
        show_page(crew, Page::Engine);
        let gal = crew.flier.suite.aircraft.fuel_tabs_gal;
        let preset = Act::Fill(format!("{gal:.1}"));
        crew.tap_on(|act| matches!(act, Act::All(acts) if acts.contains(&preset)));
        assert!(!crew.offers(|act| *act == Act::Enter(Entry::Number(NumberFor::FuelUsed))));
    }),
    ("53-emergency", |crew| *crew = gliding()),
    ("53-emergency-no-airport", |crew| {
        crew.flier.at = crew.flier.at.moved(270.0, 60.0);
        crew.pass(6.0);
        crew.hold(Key::Nearest);
    }),
    ("53-emergency-on-the-bar", |crew| {
        let mut bar = crew.flier.suite.settings.data_bar.clone();
        if let Some(first) = bar.fields.first_mut() {
            *first = DataField::Emergency;
        }
        crew.flier.send(Command::Set(Setting::DataBar(bar)));
    }),
    ("53-choose-a-page-field", |crew| {
        crew.open(Popup::Field(FieldPlace::Page(0)));
    }),
    ("53-choose-a-page-field-last", |crew| {
        crew.open(Popup::Field(FieldPlace::Page(0)));
        let aircraft = &crew.flier.suite.aircraft;
        let last = DataField::of_the_page(aircraft).last().map(Act::Field);
        crew.reach(|act| Some(act) == last.as_ref());
    }),
    ("54-message-over-the-page", |crew| *crew = alarmed()),
    ("54-message-full-screen", |crew| {
        *crew = alarmed();
        crew.hold(Key::Back);
    }),
    ("53-balance-utility", |crew| {
        crew.open(Popup::Tool(Tool::WeightBalance));
        crew.flier.send(Command::Load(LoadCommand::Fuel(10.0)));
    }),
];
