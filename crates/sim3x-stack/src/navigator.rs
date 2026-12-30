//! The navigator and the display. Its receivers are the first of both kinds.
//!
//! Its plan, and the guidance along it, stay with the display: the unit is told what it shows of
//! them.

pub(crate) mod checklists;
mod failed;
mod hazards;
mod sensors;
mod sky;
mod stored;

use alloc::boxed::Box;

use sim3x_avionics::command::TunerId;
use sim3x_avionics::earth::wrap_360;
use sim3x_avionics::sensed::failures::{Failure, Failures, NavigatorFailure};
use sim3x_avionics::sensed::units::{ComFault, NavFault};
use sim3x_avionics::sensed::{Broadcasts, Morse, NavigatorLink, RadioAudio, Sensed, Speech};
use sim3x_avionics::suite::radios::{RadioView, Radios};
use sim3x_lines::{
    ComChannel, Direction, NavChannel, PressureAltitude, Radio, RadioRequest, Refused, Volume,
};
use sim3x_navigator::{
    Action, Heard, Inputs, Light, Memory, Navigator, Pair, Reception, Setup, Variation,
};

use crate::Told;
use crate::broken::silence;
use crate::heard;
use crate::light::light;
use crate::plan::PlanOnMap;
use crate::stack::Fed;
use crate::stuck::stuck;

use checklists::ChecklistState;
use failed::Failed;
pub(crate) use stored::Stored;

/// The number of its radios in the names of the failures.
const FIRST: u8 = 1;
/// Their numbers for the display, which counts from zero.
const COM: TunerId = TunerId::Com(0);
const NAV: TunerId = TunerId::Nav(0);

/// The navigator with its two supplies.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Own {
    pub(crate) main: Fed<Navigator>,
    /// The plans in its memory.
    pub(crate) stored: Stored,
    /// The one that is flown, while the crew changes it on the map.
    pub(crate) on_map: Option<Box<PlanOnMap>>,
    /// Per-unit completion state for electronic checklists (cleared on power cycle).
    pub(crate) checklists: ChecklistState,
    /// The supply of its radio for speech.
    com: Fed<()>,
}

impl Own {
    /// The unit with its `memory` before anybody has told of its supplies. It is taken to work
    /// until then, as the display is, so that it does what it is asked before the first step.
    pub(crate) fn new(memory: Memory, setup: Setup) -> Self {
        let mut unit = Navigator::remembered(memory, setup);
        unit.step(&Inputs::only(true), 0.0);
        Self {
            main: Fed::new(unit),
            stored: Stored::default(),
            on_map: None,
            checklists: ChecklistState::default(),
            com: Fed::new(()),
        }
    }
}

/// What it is taken to have kept where the display last had it in `radios`.
pub(crate) fn as_heard(radios: &Radios) -> Result<Memory, Refused> {
    let ([com, _], [nav, _]) = (&radios.com, &radios.nav);
    Ok(Memory::new(sim3x_navigator::Radios::new(
        Pair {
            active: ComChannel::new(com.active_khz)?,
            standby: ComChannel::new(com.standby_khz)?,
        },
        Pair {
            active: NavChannel::new(nav.active_khz)?,
            standby: NavChannel::new(nav.standby_khz)?,
        },
        Volume::new(com.volume)?,
        Volume::new(nav.volume)?,
    )))
}

/// Gives it what reaches it, and tells the display's readings what it says.
pub(crate) fn step(
    own: &mut Own,
    told: &Told,
    failures: &Failures,
    sensed: &mut Sensed,
    dt_s: f64,
) {
    let failed = Failed::of(failures, sensed.uptime_s);
    let feeds = &told.feeds;
    let is_fed = own.main.follow(feeds.navigator, dt_s) && !failed.power;
    if !is_fed {
        own.checklists.clear();
    }
    let is_com_fed = own.com.follow(feeds.navigator_com, dt_s) && !failed.com_power;
    let unit = &mut own.main.unit;
    let [is_heard, _] = sensed.com_receiving;
    let [words, _] = &sensed.broadcasts;
    let [signal, _] = &sensed.nav;
    let [talk, _] = told.talk;
    let heading = sensed.attitude.and_then(|attitude| attitude.heading_deg);
    let given = &told.navigator;
    let inputs = Inputs {
        is_com_fed,
        satellites: sky::received(sensed, given, failures),
        heading: heading.and_then(direction),
        pressure_altitude: sensed
            .air
            .and_then(|air| PressureAltitude::new(air.pressure_alt_ft).ok()),
        selected_course: given.selected_course_deg.and_then(direction),
        // It does not find out by itself that nothing leaves its antenna.
        talks: talk.contains(&true) && !failed.transmitter,
        received: Reception {
            com: [
                unit.com_tuned().filter(|_| is_heard),
                unit.com_monitored().filter(|_| !words.standby.is_empty()),
            ],
            nav: signal.as_ref().and_then(heard::signal),
        },
        page: given.page,
        found: given.found,
        plan: given.plan,
        catalog: given.catalog,
        leg: given.leg,
        shared_plans: given.shared_plans,
        course_source: given.course_source,
        airspaces: given.airspaces,
        variation: Variation {
            deg: given.variation_deg,
            ..Variation::NONE
        },
        sensors: given.sensors,
        safe: given.safe,
        legs: given.legs,
        user_store: given.user_store,
        hazards: given.hazards,
        light: Light {
            sensor: light(sensed),
            dimmer: given.dimmer,
        },
        faults: failed.faults,
        ..Inputs::only(is_fed)
    };
    unit.step(&inputs, dt_s);
    say(unit, sensed);
    let [audio, _] = &mut sensed.audio;
    *audio = Some(RadioAudio {
        speech: speech(unit),
        morse: morse(unit),
    });
}

/// What comes of its radio for speech, which may work without the rest of the unit.
fn speech(unit: &Navigator) -> Option<Speech> {
    let sound = unit.com_sound()?;
    Some(Speech {
        volume: sound.volume.get(),
        receives: sound.heard == Some(Heard::Active),
        monitors: unit.com_monitored().is_some(),
        has_noise: sound.has_noise,
    })
}

fn morse(unit: &Navigator) -> Option<Morse> {
    let sound = unit.nav_sound()?;
    Some(Morse {
        volume: sound.volume.get(),
        ident: sound.ident.map(|ident| ident.as_str().into()),
    })
}

fn direction(deg: f64) -> Option<Direction> {
    Direction::new(wrap_360(deg)).ok()
}

/// What it says of itself goes into the readings of the display.
fn say(unit: &Navigator, sensed: &mut Sensed) {
    sensed.navigator.dead_reckoning = unit.is_dead_reckoning();
    let Some(state) = unit.state() else {
        let power = [
            Failure::Navigator(NavigatorFailure::Lost),
            Failure::Com(FIRST, ComFault::Silent),
            Failure::Nav(FIRST, NavFault::Silent),
        ];
        silence(sensed, power);
        return;
    };
    if state.com.fault == Some(sim3x_lines::ComFault::Failed) {
        silence(sensed, [Failure::Com(FIRST, ComFault::Silent)]);
    }
    let [receiving, _] = &mut sensed.com_receiving;
    *receiving = state.com.receiving;
    let [sending, _] = &mut sensed.com_transmitting;
    *sending = state.com.sending;
    if state.com.sending {
        let [words, _] = &mut sensed.broadcasts;
        *words = Broadcasts::default();
    }
    let [fault, _] = &mut sensed.units.com;
    *fault = fault.or(stuck(&state.com));
    if unit.position().is_none() {
        silence(sensed, [Failure::Navigator(NavigatorFailure::Position)]);
    }
    if unit.is_started() {
        let has_line = sensed.navigator.link != NavigatorLink::Silent;
        sensed.navigator.message |= has_line && unit.has_unread_message();
    } else {
        // On its start pages the course indicator gets the values of a test and nothing to fly
        // by. That the plan is missing for as long is assumed.
        sensed.navigator.link = NavigatorLink::Silent;
    }
}

/// Brings `heard` to what it says of each radio, as long as `sensed` has that one's line whole.
pub(crate) fn listen(own: &Own, heard: &mut RadioView<'_>, sensed: &Sensed) {
    let Some(state) = own.main.unit.state() else {
        return;
    };
    if !sensed.units.is_silent(COM) {
        heard.hear_com(Radio::First, &state.com);
    }
    if !sensed.units.is_silent(NAV) {
        heard.hear_nav(Radio::First, &state.nav);
    }
}

/// Has it do `request`, and brings `heard` to what it says of that.
pub(crate) fn tune(
    own: &mut Own,
    heard: &mut RadioView<'_>,
    request: RadioRequest,
) -> Result<(), Refused> {
    let unit = &mut own.main.unit;
    unit.act(Action::Ask(request))?;
    if let Some(state) = unit.state() {
        heard.hear_radio(Radio::First, &state);
    }
    Ok(())
}
