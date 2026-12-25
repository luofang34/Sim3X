//! Follows what the avionics give to hear.

use sim3x_avionics::Suite;
use sim3x_avionics::suite::afcs::Disconnect;
use sim3x_avionics::suite::alerts::Sound;
use sim3x_avionics::suite::flight::INCIDENCE;
use sim3x_avionics::suite::radios::{AudioSource, Headset};

use crate::held::{Held, LetGo, Marker, Stalling, Standing};
use crate::mixer::{Levels, Order};
use crate::radio::{Message, Radio};
use crate::station::Station;
use crate::urgency::Urgency;

/// Seconds of the avionics' time after which what was missed is no longer told: by then the
/// aircraft is elsewhere.
const STALE_S: f64 = 5.0;

/// Turns the state of the avionics into orders: each sound they queue once and in their
/// order, and the tones for as long as their causes hold.
#[derive(Debug, Clone, Default)]
pub struct Listener {
    /// Whose avionics it has followed, and how far.
    followed: Option<Followed>,
    levels: Option<Levels>,
}

#[derive(Debug, Clone, Copy)]
struct Followed {
    source: u32,
    /// Serial number of the last sound that was ordered.
    heard: u32,
    /// The avionics' time, seconds.
    uptime_s: f64,
    /// How often the crew has asked for the recording.
    played: u32,
    receiving: [Receiving; 2],
}

/// What a radio was last ordered to receive.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Receiving {
    /// Nothing is known of it.
    #[default]
    Unknown,
    Told(Option<Message>),
}

impl Listener {
    /// Forgets the avionics it followed. What it is shown next it follows from then on.
    pub fn forget(&mut self) {
        self.followed = None;
        self.levels = None;
    }

    /// Orders what `suite` gives to hear since the last time, at the loudness `volume` from
    /// zero to one. `source` tells one set of avionics from another. `give` passes an order
    /// on and answers whether it could; what it cannot take now is ordered the next time.
    pub fn hear(
        &mut self,
        source: u32,
        suite: &Suite,
        volume: f32,
        mut give: impl FnMut(Order) -> bool,
    ) {
        let levels = Levels {
            alerts: volume.clamp(0.0, 1.0),
            messages: suite.settings.sound.messages.clamp(0.0, 1.0),
        };
        if self.levels != Some(levels) && give(Order::Level(levels)) {
            self.levels = Some(levels);
        }
        let last = suite.alerts.last_serial();
        let known = self
            .followed
            .filter(|known| known.source == source && known.precedes(suite, last));
        // The past of avionics it has not followed, or that were taken back in time, has been
        // heard or never will be.
        let mut now = known.unwrap_or(Followed {
            source,
            heard: last,
            uptime_s: f64::NEG_INFINITY,
            played: suite.radios.audio.played,
            receiving: [Receiving::Unknown; 2],
        });
        for (serial, sound) in suite.alerts.sounds_after(now.heard) {
            // A warning of the ground and the tone of an autopilot that let go are held, not
            // played once: neither may wait until something else has been said.
            let is_held = Urgency::of(sound) == Urgency::Warning || sound == Sound::Disconnect;
            if suite.status.display.is_on() && !is_held && !give(Order::Play(sound)) {
                break;
            }
            now.heard = serial;
        }
        now.follow_radios(suite, &mut give);
        // Avionics that stand still, as in a paused flight, hold no tone.
        if suite.sensed.uptime_s > now.uptime_s {
            give(Order::Hold(held(suite)));
        }
        now.uptime_s = suite.sensed.uptime_s;
        self.followed = Some(now);
    }
}

impl Followed {
    /// Whether `suite` is what became of the avionics that were followed, not long after.
    fn precedes(&self, suite: &Suite, last: u32) -> bool {
        let later_s = suite.sensed.uptime_s - self.uptime_s;
        last.wrapping_sub(self.heard).cast_signed() >= 0 && (0.0..=STALE_S).contains(&later_s)
    }

    /// Orders what the communication radios receive, when that is something else, and the
    /// recording when the crew asks for it.
    fn follow_radios(&mut self, suite: &Suite, give: &mut impl FnMut(Order) -> bool) {
        let [headset, ..] = suite.audio_mix().headsets;
        for (radio, receiving) in (0_u8..).zip(&mut self.receiving) {
            let message = received(suite, &headset, radio);
            let order = Order::Receive {
                radio,
                message,
                // Every airport reads its broadcast out all the time: whoever tunes it hears
                // it from somewhere in the middle.
                from_s: suite.sensed.uptime_s,
            };
            let told = Receiving::Told(message);
            if *receiving != told && give(order) {
                *receiving = told;
            }
        }
        let played = suite.radios.audio.played;
        if self.played != played && give(Order::PlayBack) {
            self.played = played;
        }
    }
}

/// The broadcast that `radio` gives now: that on its active frequency, or else that on the
/// standby frequency while it is listened to.
fn received(suite: &Suite, headset: &Headset, radio: u8) -> Option<Message> {
    let broadcasts = suite.sensed.broadcasts.get(usize::from(radio))?;
    let active = Message::of(&broadcasts.active);
    let monitored = headset.level(AudioSource::Monitored(radio)) > 0.0;
    active.or_else(|| Message::of(&broadcasts.standby).filter(|_| monitored))
}

/// How loud `radio` is in `headset`, and from where.
fn radio(headset: &Headset, radio: u8) -> Radio {
    let com = AudioSource::Com(radio);
    let monitored = headset.level(AudioSource::Monitored(radio));
    let placed = headset.hears.iter().find(|heard| heard.source == com);
    Radio {
        voice: headset.level(com).max(monitored),
        noise: headset.level(AudioSource::Noise(radio)),
        from_deg: placed.and_then(|heard| heard.from_deg),
    }
}

/// The tone at `angle`, a part of the stall's: it begins at the lowest chevron of the gauge,
/// which is its caution, and no longer pauses at the highest, its warning of the stall.
fn stalling(angle: f64) -> Option<Stalling> {
    let [caution, warning] = [INCIDENCE.caution, INCIDENCE.stall];
    if angle >= warning {
        Some(Stalling::Now)
    } else if angle >= caution {
        Some(Stalling::Near((angle - caution) / (warning - caution)))
    } else {
        None
    }
}

/// The tones `suite` holds, as the pilot's headset has them.
fn held(suite: &Suite) -> Held {
    let [headset, ..] = suite.audio_mix().headsets;
    let marker = suite
        .sensed
        .marker
        .filter(|_| headset.level(AudioSource::Marker) > 0.0);
    let station = |receiver: u8| {
        let signal = suite.sensed.nav.get(usize::from(receiver))?.as_ref()?;
        let volume = headset.level(AudioSource::Nav(receiver));
        (volume > 0.0).then(|| Station::new(&signal.ident, volume))
    };
    // The radios have their own way to the headset; the other tones the display makes.
    let sounds = suite.status.display.is_on();
    let angle = suite.sensed.air.and_then(|air| air.aoa);
    let angle = angle.filter(|_| sounds);
    Held {
        pull_up: suite.hazards.pull_up().filter(|_| sounds),
        standing: Standing::of(suite.standing().filter(|_| sounds)),
        disconnect: suite
            .afcs
            .disconnect
            .filter(|_| sounds)
            .map(|how| match how {
                Disconnect::Automatic => LetGo::ByItself,
                Disconnect::Manual(_) => LetGo::ByHand,
            }),
        marker: marker.and_then(|marker| match marker {
            0 => Some(Marker::Outer),
            1 => Some(Marker::Middle),
            2 => Some(Marker::Inner),
            _ => None,
        }),
        stalling: angle.filter(|_| !suite.sensed.on_ground).and_then(stalling),
        stations: [station(0), station(1)],
        radios: [radio(&headset, 0), radio(&headset, 1)],
        talked_on: headset.talks_on,
    }
}
