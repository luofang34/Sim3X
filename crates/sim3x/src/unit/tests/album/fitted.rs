//! Units that not every aircraft has.

use sim3x_avionics::Command;
use sim3x_avionics::aircraft::{ExhaustProbes, SpeedUnit, c172s};
use sim3x_avionics::command::Setting;
use sim3x_avionics::sensed::failures::{CabinFailure, Failure};
use sim3x_avionics::suite::afcs::AfcsKey;
use sim3x_avionics::suite::fms::PlanCommand;
use sim3x_avionics::suite::settings::Side;

use super::super::fitted::alone::{alone, approach, approaches, load};
use super::super::fitted::probes::{leaned, measured};
use super::super::fitted::speeds::{read_in, round_in};
use super::super::fitted::steering::{follow_receiver, gps_steering, other_autopilot};
use super::super::fitted::{
    aboard, failed, gear_down, high_up, in_thin_air, set_bar, single_com, with_detector,
};
use super::Shot;
use crate::unit::Key;
use crate::unit::act::{Page, Popup, RadioWindow, Setup, Tool};

pub(super) const SHOTS: &[Shot] = &[
    ("56-co-measured", |crew| *crew = with_detector()),
    ("56-co-level", |crew| {
        *crew = failed(with_detector(), Failure::Cabin(CabinFailure::Exhaust));
        // To where the plate shows that flashes.
        crew.pass(0.5);
    }),
    ("56-co-fail", |crew| {
        *crew = failed(with_detector(), Failure::Cabin(CabinFailure::Detector));
    }),
    ("56-lights-controller-fail", |crew| {
        let fitted = aboard(|aircraft| aircraft.fitted.lights_controller = true);
        *crew = failed(fitted, Failure::LightsController);
    }),
    ("56-gear-down", |crew| *crew = gear_down()),
    ("56-never-exceed-lowered", |crew| {
        *crew = in_thin_air(|sensed| high_up(sensed, 190.0));
    }),
    ("56-never-exceed-lowered-round", |crew| {
        *crew = in_thin_air(|sensed| high_up(sensed, 130.0));
        // A scale that ends at 180 knots needs speeds of a slower aircraft.
        let speeds = &mut crew.flier.suite.aircraft.speeds;
        *speeds = c172s("N642SP").speeds;
        speeds.never_exceed_tas_kt = Some(200.0);
        let mut setup = crew.flier.suite.settings.pfd;
        setup.round_gauges = true;
        crew.flier.send(Command::Set(Setting::Pfd(setup)));
        crew.pass(1.0);
    }),
    ("56-single-com", |crew| *crew = single_com()),
    ("56-single-com-right", |crew| {
        *crew = single_com();
        set_bar(crew, |bar| bar.com_side = Side::Right);
    }),
    ("56-single-com-setup", |crew| {
        *crew = single_com();
        crew.open(Popup::Setup(Setup::DataBar));
    }),
    ("56-single-com-main-menu", |crew| {
        *crew = single_com();
        crew.open(Popup::MainMenu);
    }),
    ("56-single-com-audio", |crew| {
        *crew = single_com();
        crew.open(Popup::Audio);
    }),
    ("56-single-com-audio-more", |crew| {
        *crew = single_com();
        crew.open(Popup::Audio);
        crew.open(Popup::Radio(RadioWindow::MoreRadios));
    }),
    ("56-navigator-set-up-wrongly", |crew| {
        crew.flier.navigator = |sensed| sensed.navigator.unreadable = true;
        crew.pass(0.5);
        crew.open(Popup::Messages);
    }),
    ("56-alone", |crew| {
        *crew = alone();
        crew.unit.state.page = Page::Plan;
        crew.look();
    }),
    ("56-alone-main-menu", |crew| {
        *crew = alone();
        crew.open(Popup::MainMenu);
    }),
    ("56-alone-select-approach", |crew| {
        *crew = alone();
        crew.open(approaches());
    }),
    ("56-alone-approach", |crew| {
        *crew = alone();
        crew.open(approach("I09"));
    }),
    ("56-alone-approach-loaded", |crew| {
        *crew = alone();
        load(crew, false);
        crew.unit.state.page = Page::Plan;
        crew.key(Key::Menu);
    }),
    ("56-alone-vectors-to-final", |crew| {
        *crew = alone();
        load(crew, true);
        crew.flier.send(Command::Plan(PlanCommand::VectorsToFinal));
        crew.unit.state.page = Page::Plan;
        crew.look();
    }),
    ("56-gps-steering-options", |crew| *crew = gps_steering()),
    ("56-gps-steering", |crew| {
        *crew = gps_steering();
        crew.key(Key::Back);
    }),
    ("56-gps-steering-invalid", |crew| {
        *crew = gps_steering();
        crew.key(Key::Back);
        follow_receiver(crew);
    }),
    ("56-other-autopilot-main-menu", |crew| {
        *crew = other_autopilot();
        crew.open(Popup::MainMenu);
    }),
    ("56-airspeed-mph", |crew| {
        *crew = read_in(SpeedUnit::MilesPerHour)
    }),
    ("56-airspeed-kph", |crew| {
        *crew = read_in(SpeedUnit::KilometresPerHour);
    }),
    ("56-airspeed-mph-round", |crew| {
        *crew = round_in(SpeedUnit::MilesPerHour);
    }),
    ("56-airspeed-kph-round", |crew| {
        *crew = round_in(SpeedUnit::KilometresPerHour);
    }),
    ("56-probes-unequal", |crew| {
        *crew = measured(4, ExhaustProbes::Cylinders(3));
    }),
    ("56-probes-of-two-cylinders", |crew| {
        *crew = measured(2, ExhaustProbes::Cylinders(2));
    }),
    ("56-lean-unequal", |crew| {
        *crew = leaned(4, ExhaustProbes::Cylinders(3));
    }),
    ("56-lean-four-heads-two-exhausts", |crew| {
        *crew = leaned(4, ExhaustProbes::Cylinders(2));
    }),
    ("56-lean-two-cylinders", |crew| {
        *crew = leaned(2, ExhaustProbes::Cylinders(2));
    }),
    ("56-lean-turbine-inlet", |crew| {
        *crew = leaned(4, ExhaustProbes::TurbineInlet);
    }),
    ("56-lean-turbine-inlet-window", |crew| {
        *crew = leaned(4, ExhaustProbes::TurbineInlet);
        crew.open(Popup::LeanAssist);
    }),
    ("56-every-kind-of-alert", |crew| {
        *crew = gear_down();
        crew.flier.fault = |sensed| {
            sensed.gear_down = true;
            sensed.engine.oil_psi = Some(12.0);
            sensed.engine.fuel_left_gal = Some(2.0);
        };
        crew.flier.send(Command::Afcs(AfcsKey::Protection(false)));
        crew.pass(1.0);
        crew.open(Popup::Tool(Tool::CrewAlerts));
    }),
];
