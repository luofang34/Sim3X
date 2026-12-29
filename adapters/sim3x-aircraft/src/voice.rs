//! The two communication radios: who is heard on them, and when they send.
//!
//! What controllers and other pilots say comes from the simulator. The automatic
//! broadcasts of airports are always on the air: a radio tuned to one receives it wherever
//! its antenna is in sight.

mod broadcast;

use sim_atmosphere::AtmosphereField;
use sim3x_avionics::Suite;
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::sensed::Broadcasts;
use sim3x_avionics::sensed::units::ComFault;
use sim3x_stack::Listening;

use broadcast::Receivers;

/// What the crew works in the cockpit beside the displays, and what reaches them from
/// outside the aircraft.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Cockpit {
    /// The push-to-talk keys of the pilot and the copilot are held.
    pub push_to_talk: [bool; 2],
    /// A controller or another pilot is sending on the active frequency of each radio.
    pub others_send: [bool; 2],
    /// The dimmer of the cockpit's lights, zero to one, where it is wired to the displays.
    pub light_bus: Option<f32>,
    /// The crew's own devices whose radio link can be heard, by name, such as a tablet.
    pub devices: Vec<String>,
    /// The key of a transponder in the panel that takes figures back is held.
    pub clear_is_held: bool,
    /// The key of a standby display in the panel is held.
    pub standby_power_is_held: bool,
    /// The knob of a standby display in the panel is held in.
    pub standby_knob_is_held: bool,
}

/// Seconds after which a key that is held has got stuck.
const STUCK_S: f64 = 35.0;

/// The world outside the aircraft.
#[derive(Clone, Copy)]
pub(crate) struct Outside<'a> {
    /// Where the antennas are, and how high above the sea, feet.
    pub(crate) place: (LatLon, f64),
    pub(crate) utc_s: f64,
    /// The weather that the airports observe.
    pub(crate) field: Option<&'a dyn AtmosphereField>,
    pub(crate) db: &'a dyn NavDb,
}

/// What a radio is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Tuned {
    pub(crate) listening: Listening,
    /// The radio is a unit of its own, which says itself when it sends.
    pub(crate) says_itself: bool,
}

/// The radios.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct VoiceRadios {
    /// How long each push-to-talk key has been held, seconds.
    held_s: [f64; 2],
    receivers: Receivers,
}

/// What the radios do.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Voices {
    pub(crate) broadcasts: [Broadcasts; 2],
    pub(crate) receiving: [bool; 2],
    pub(crate) transmitting: [bool; 2],
    pub(crate) faults: [Option<ComFault>; 2],
    /// The talk keys of the pilot and the copilot that are held and lead to each radio.
    pub(crate) talk: [[bool; 2]; 2],
}

impl VoiceRadios {
    /// What the radios of `suite`, which are `tuned` so, do with `cockpit` as it is and what
    /// comes from `outside`.
    pub(crate) fn step(
        &mut self,
        cockpit: &Cockpit,
        (suite, tuned): (&Suite, [Tuned; 2]),
        outside: &Outside<'_>,
        dt_s: f64,
    ) -> Voices {
        self.receivers.look(outside, suite.sensed.uptime_s);
        for (held_s, held) in self.held_s.iter_mut().zip(cockpit.push_to_talk) {
            *held_s = if held { *held_s + dt_s } else { 0.0 };
        }
        let mix = suite.audio_mix();
        let mut voices = Voices::default();
        let parts = voices.transmitting.iter_mut().zip(&mut voices.faults);
        let parts = parts.zip(voices.receiving.iter_mut().zip(&mut voices.broadcasts));
        let parts = parts.zip(&mut voices.talk);
        let fitted = tuned.iter().take(suite.aircraft.com_radios.into());
        let radios = fitted.zip(cockpit.others_send);
        for (n, ((((sends, fault), (receives, said)), talk), (tuned, others))) in
            (0_u8..).zip(parts.zip(radios))
        {
            let mut keys = self.held_s.iter().zip(&mix.headsets);
            let mut key = || {
                let (held_s, headset) = keys.next()?;
                (headset.talks_on == Some(n)).then_some(*held_s)
            };
            let keys = [key(), key()].map(Option::unwrap_or_default);
            *talk = keys.map(|held_s| held_s > 0.0);
            // A unit of its own hears its keys itself.
            let keys = if tuned.says_itself { [0.0; 2] } else { keys };
            let [pilot, copilot] = keys.map(|held_s| held_s >= STUCK_S);
            *fault = match (pilot, copilot) {
                (true, true) => Some(ComFault::BothKeysStuck),
                (true, false) => Some(ComFault::PilotKeyStuck),
                (false, true) => Some(ComFault::CopilotKeyStuck),
                (false, false) => None,
            };
            *sends = keys
                .iter()
                .any(|held_s| (f64::MIN_POSITIVE..STUCK_S).contains(held_s));
            // A radio hears nothing while it sends.
            if *sends {
                continue;
            }
            let active = self.receivers.receive(tuned.listening.com_khz, outside);
            *receives = others || active.is_some();
            // Somebody nearer than the airport is heard over it.
            said.active = active.filter(|_| !others).unwrap_or_default();
            let standby = self
                .receivers
                .receive(tuned.listening.com_standby_khz, outside);
            said.standby = standby.unwrap_or_default();
        }
        voices
    }
}
