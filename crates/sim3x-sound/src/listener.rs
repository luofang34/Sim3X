//! Follows what the avionics give to hear.

use sim3x_avionics::Suite;
use sim3x_avionics::command::TunerId;
use sim3x_avionics::suite::afcs::Disconnect;
use sim3x_avionics::suite::alerts::Sound;
use sim3x_avionics::suite::flight::INCIDENCE;
use sim3x_avionics::suite::radios::{AudioSource, Headset, Heard};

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
    /// How often the recorder has beeped.
    beeps: u32,
    receiving: [Receiving; 2],
}

/// What a radio was last ordered to receive.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Receiving {
    /// Nothing is known of it.
    #[default]
    Unknown,
    /// This, and so many seconds after it was said.
    Told(Option<Message>, f64),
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
            beeps: suite.radios.audio.recorder.beeps,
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

    /// Orders what the communication radios receive, when that is something else, or what the
    /// recorder plays in the place of one, and its beeps.
    fn follow_radios(&mut self, suite: &Suite, give: &mut impl FnMut(Order) -> bool) {
        let [headset, ..] = suite.audio_mix().headsets;
        for (radio, receiving) in (0_u8..).zip(&mut self.receiving) {
            let (message, late_s) = heard_on(suite, &headset, radio);
            let order = Order::Receive {
                radio,
                message,
                // Every airport reads its broadcast out all the time: whoever tunes it hears
                // it from somewhere in the middle.
                from_s: suite.sensed.uptime_s - late_s,
            };
            let told = Receiving::Told(message, late_s);
            if *receiving != told && give(order) {
                *receiving = told;
            }
        }
        let beeps = suite.radios.audio.recorder.beeps;
        let own = headset.radio.map(TunerId::Com);
        let own = own.and_then(|radio| suite.radios.tuner(radio));
        let volume = own.map_or(0.0, |tuner| tuner.volume);
        if self.beeps != beeps && give(Order::Beeps(volume)) {
            self.beeps = beeps;
        }
    }
}

/// What is said on `radio` in `headset`, and how many seconds ago that was: what the recorder plays,
/// or else the broadcast that the radio gives now.
fn heard_on(suite: &Suite, headset: &Headset, radio: u8) -> (Option<Message>, f64) {
    let playing = suite.radios.audio.recorder.playing.as_ref();
    let playing = playing.filter(|_| headset.radio == Some(radio));
    playing.map_or_else(
        || (Message::of(suite.radios.said_on(&suite.sensed, radio)), 0.0),
        |playing| (Message::of(&playing.words), playing.late_s),
    )
}

/// How loud `radio` is in `headset`, and from where.
fn radio(headset: &Headset, radio: u8) -> Radio {
    let com = AudioSource::Com(radio);
    let monitored = headset.level(AudioSource::Monitored(radio));
    let placed = headset.hears.iter().find(|heard| heard.source == com);
    // What is recorded is the radio of whoever wears it.
    let is_own = headset.radio == Some(radio);
    let recording = headset
        .hears
        .iter()
        .find(|heard| is_own && heard.source == AudioSource::Recording);
    let recorded = recording.map_or(0.0, Heard::level);
    Radio {
        voice: headset.level(com).max(monitored).max(recorded),
        noise: headset.level(AudioSource::Noise(radio)),
        from_deg: recording.or(placed).and_then(|heard| heard.from_deg),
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
        let ident = suite.sensed.identified(receiver)?;
        let volume = headset.level(AudioSource::Nav(receiver));
        (volume > 0.0).then(|| Station::new(ident, volume))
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
        talked_on: headset.radio,
    }
}
