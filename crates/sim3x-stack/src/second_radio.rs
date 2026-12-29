//! The second radio and the display.

use sim3x_avionics::command::TunerId;
use sim3x_avionics::sensed::failures::Failure;
use sim3x_avionics::sensed::units::{ComFault, NavFault};
use sim3x_avionics::sensed::{Broadcasts, Morse, RadioAudio, Sensed, Speech, Unit};
use sim3x_avionics::suite::radios::{RadioView, Radios};
use sim3x_lines::{ComChannel, NavChannel, Radio, RadioRequest, Refused, Volume};
use sim3x_second_radio::{Action, Heard, Inputs, Memory, Pair, SecondRadio};

use crate::Told;
use crate::broken::{Broken, SECOND, silence};
use crate::heard;
use crate::light::light;
use crate::stack::Fed;
use crate::stuck::stuck;

/// Its numbers for the display, which counts from zero.
const COM: TunerId = TunerId::Com(1);
const NAV: TunerId = TunerId::Nav(1);

/// What it is taken to have kept where the display last had it in `radios`.
pub(crate) fn as_heard(radios: &Radios) -> Result<Memory, Refused> {
    let ([_, com], [_, nav]) = (&radios.com, &radios.nav);
    Ok(Memory::new(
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
    ))
}

/// Gives it what reaches it, and tells the display's readings what it says.
pub(crate) fn step(
    own: &mut Fed<SecondRadio>,
    told: &Told,
    broken: Broken,
    sensed: &mut Sensed,
    dt_s: f64,
) {
    let has_power = own.follow(told.feeds.second_radio, dt_s) && !broken.second_radio_power;
    let channels = own.unit.memory().com.channels;
    let [_, is_heard] = sensed.com_receiving;
    let [_, words] = &sensed.broadcasts;
    let [_, signal] = &sensed.nav;
    let [_, talk] = told.talk;
    let inputs = Inputs {
        is_fed: has_power,
        has_card: false,
        com_heard: [
            is_heard.then_some(channels.active),
            (!words.standby.is_empty()).then_some(channels.standby),
        ],
        nav_active: signal.as_ref().and_then(heard::signal),
        nav_standby: told.nav_standby.as_ref().and_then(heard::signal),
        labels: told.second_radio.labels,
        known: told.second_radio.known,
        has_position: told.second_radio.has_position,
        lacks_database: told.second_radio.lacks_database,
        edition: told.second_radio.edition,
        cockpit_light: light(sensed),
        answer: told.second_radio.answer,
        // No indicator of this rack selects a course for it: that of the display is its own.
        course: None,
        // It does not find out by itself that nothing leaves its antenna.
        talk: talk.map(|held| held && !broken.transmitter),
        com_failed: false,
        nav_failed: broken.receiver,
    };
    own.unit.step(&inputs, dt_s);
    let [_, audio] = &mut sensed.audio;
    *audio = Some(RadioAudio {
        speech: speech(&own.unit),
        morse: morse(&own.unit),
    });
    let is_heard = own.unit.state().is_some() && is_whole(sensed);
    own.is_known = is_heard || (own.is_known && !sensed.display_unpowered);
    if own.is_known {
        say(&own.unit, sensed);
    } else {
        stay_unknown(sensed);
    }
}

/// What comes of its radio for speech.
fn speech(unit: &SecondRadio) -> Option<Speech> {
    let sound = unit.com_sound()?;
    Some(Speech {
        volume: sound.volume.get(),
        receives: sound.heard == Some(Heard::Active),
        monitors: unit.state().is_some_and(|state| state.com.monitoring),
        has_noise: sound.has_noise,
    })
}

fn morse(unit: &SecondRadio) -> Option<Morse> {
    let sound = unit.nav_sound()?;
    Some(Morse {
        volume: sound.volume.get(),
        ident: sound.ident.map(|ident| ident.as_str().into()),
    })
}

/// Whether the display hears on its line whatever is said there, by what is `sensed`.
fn is_whole(sensed: &Sensed) -> bool {
    !sensed.units.is_silent(COM) && !sensed.units.is_silent(NAV)
}

/// The display learns that there is such a radio when it speaks, and not from a setting: until
/// then it has nothing to cross out and nobody to tell of a fault.
fn stay_unknown(sensed: &mut Sensed) {
    let [_, com] = &mut sensed.units.com;
    *com = Some(ComFault::Unheard);
    let [_, nav] = &mut sensed.units.nav;
    *nav = Some(NavFault::Unheard);
    let unit = Unit::NavCom(SECOND);
    sensed.faults.retain(|fault| fault.unit != unit);
}

/// What it says of itself goes into the readings of the display.
fn say(unit: &SecondRadio, sensed: &mut Sensed) {
    let Some(state) = unit.state() else {
        let power = [
            Failure::Com(SECOND, ComFault::Silent),
            Failure::Nav(SECOND, NavFault::Silent),
        ];
        silence(sensed, power);
        return;
    };
    let [_, receiving] = &mut sensed.com_receiving;
    *receiving = state.com.receiving;
    let [_, sending] = &mut sensed.com_transmitting;
    *sending = state.com.sending;
    if state.com.sending {
        let [_, words] = &mut sensed.broadcasts;
        *words = Broadcasts::default();
    }
    let [_, fault] = &mut sensed.units.com;
    *fault = fault.or(stuck(&state.com));
}

/// Brings `heard` to what it says over its line, as long as `sensed` has that whole.
pub(crate) fn listen(own: &Fed<SecondRadio>, heard: &mut RadioView<'_>, sensed: &Sensed) {
    if is_whole(sensed) {
        tell(&own.unit, heard);
    }
}

fn tell(unit: &SecondRadio, heard: &mut RadioView<'_>) {
    if let Some(state) = unit.state() {
        heard.hear_radio(Radio::Second, &state);
    }
}

/// Has it do `request`, and brings `heard` to what it says of that.
pub(crate) fn tune(
    own: &mut Fed<SecondRadio>,
    heard: &mut RadioView<'_>,
    request: RadioRequest,
) -> Result<(), Refused> {
    own.unit.act(Action::Ask(request))?;
    tell(&own.unit, heard);
    Ok(())
}
