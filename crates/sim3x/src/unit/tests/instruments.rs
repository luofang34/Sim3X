//! The flight instruments as a crew reads and works them.

mod ahead;
mod attitude;
mod bank;
mod card;
mod climb;
mod compass;
mod crossed;
mod descent;
mod flashing;
mod gauges;
mod ground;
mod left_out;
mod limits;
mod loads;
mod lost;
mod measures;
mod narrow;
mod outside;
mod readouts;
mod rose;
mod scales;
mod source;
mod speeds;
mod status;
mod tapes;
mod trends;
mod warnings;
mod which_way;
mod wind;

use sim_glass::Rect;

use sim3x_avionics::Command;
use sim3x_avionics::command::{NavCommand, RadioCommand, Setting, TunerId};
use sim3x_avionics::demo::LOCALIZER_KHZ;
use sim3x_avionics::sensed::Sensed;
use sim3x_avionics::suite::nav::NavSource;
use sim3x_avionics::suite::settings::PfdSetup;

use super::crew::Crew;
use crate::unit::painter::SCREEN;
use crate::unit::pfd::Layout;
use crate::unit::screen::panes;
use crate::unit::{Key, data_bar};

/// A crew with the instruments over the whole screen.
pub(super) fn full() -> Crew {
    let mut crew = Crew::aboard();
    crew.hold(Key::Back);
    crew
}

/// The same with sensors that give what `fault` makes of their readings.
fn faulty(fault: fn(&mut Sensed)) -> Crew {
    let mut crew = full();
    crew.flier.fault = fault;
    crew.pass(1.0);
    crew
}

/// Width of the strip on which every value has a gauge of its own.
pub(super) const STRIP: f32 = 158.0;
/// Width of the one on which each tank has a scale.
pub(super) const WIDE_STRIP: f32 = 214.0;

/// Where the instruments stand on the whole screen.
pub(super) fn layout() -> Layout {
    let (_, rest) = SCREEN.split_top(data_bar::HEIGHT);
    let (middle, _) = rest.split_bottom(data_bar::STATUS_H);
    Layout::new(middle.split_left(STRIP).1)
}

/// Where they stand while a page has its half of the screen, or while none has.
fn layout_of(crew: &Crew, split: bool) -> Layout {
    Layout::new(panes(&crew.flier.suite, split).instruments)
}

/// The compass card and what is on it.
fn card() -> Rect {
    Rect::centred(layout().compass, 250.0, 250.0)
}

/// Follows the localizer of the first receiver.
fn follow_localizer(crew: &mut Crew) {
    let tune = RadioCommand::Active(TunerId::Nav(0), LOCALIZER_KHZ);
    crew.flier.send(Command::Radio(tune));
    let source = NavCommand::Source(NavSource::Vloc(0));
    crew.flier.send(Command::Nav(source));
    crew.pass(0.5);
}

fn set_up(crew: &mut Crew, change: impl FnOnce(&mut PfdSetup)) {
    let mut setup = crew.flier.suite.settings.pfd;
    change(&mut setup);
    crew.flier.send(Command::Set(Setting::Pfd(setup)));
    crew.pass(0.2);
}

/// The hands put the aircraft in an attitude and leave it there.
fn hold_attitude(crew: &mut Crew, roll_deg: f64, pitch_deg: f64) {
    crew.flier.hands = Some([roll_deg, pitch_deg]);
    (crew.flier.roll_deg, crew.flier.pitch_deg) = (roll_deg, pitch_deg);
    crew.pass(0.3);
}
