//! A glide without the engine, in an aircraft whose external navigator can steer one.

use sim3x_avionics::Command;
use sim3x_avionics::aircraft::GlideControl;
use sim3x_avionics::command::Setting;
use sim3x_avionics::demo::FIELD;
use sim3x_avionics::suite::emergency_glide::GlideCommand;

use super::super::crew::Crew;
use super::super::emergency_glide::{gliding, nowhere, silent, with_its_field};
use super::Shot;
use crate::unit::Key;
use crate::unit::act::Popup;

fn begin(crew: &mut Crew) {
    crew.flier
        .send(Command::EmergencyGlide(GlideCommand::Activate));
    crew.pass(6.0);
}

fn with_ring(crew: &mut Crew) {
    let mut map = crew.flier.suite.settings.map;
    map.glide_ring = true;
    crew.flier.send(Command::Set(Setting::Map(map)));
    crew.flier.suite.alerts.see_messages();
    crew.key(Key::Back);
}

pub(super) const SHOTS: &[Shot] = &[
    ("53-glide-ready", |crew| {
        *crew = silent(GlideControl::Switch, 3.0);
        crew.open(Popup::Emergency);
    }),
    ("53-glide-ready-no-airport", nowhere),
    ("53-glide-active", |crew| *crew = gliding(3.0)),
    ("53-glide-active-no-airport", |crew| {
        nowhere(crew);
        begin(crew);
    }),
    ("53-glide-failed", |crew| {
        *crew = gliding(3.0);
        crew.flier.navigator = |sensed| sensed.navigator.fix = None;
        crew.pass(2.0);
    }),
    ("53-glide-on-the-map", |crew| {
        *crew = gliding(3.0);
        with_ring(crew);
        crew.pass(2.0);
    }),
    ("53-glide-instruments", |crew| {
        *crew = gliding(3.0);
        crew.key(Key::Back);
        crew.hold(Key::Back);
        crew.pass(2.0);
    }),
    ("53-glide-button-above", |crew| {
        *crew = gliding(3.0);
        crew.flier.suite.alerts.see_messages();
        with_its_field(crew);
    }),
    ("53-glide-offered", |crew| {
        nowhere(crew);
        begin(crew);
        crew.flier.at = FIELD.moved(270.0, 3.0);
        crew.pass(6.0);
        crew.at_navigator();
    }),
];
