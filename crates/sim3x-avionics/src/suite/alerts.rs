//! Crew alerts, messages, sounds, the altitude alerter and the minimums.

use alloc::borrow::ToOwned;
use alloc::collections::VecDeque;
use alloc::string::String;
use alloc::vec::Vec;
use libm::round;

use serde::{Deserialize, Serialize};

use super::messages::Cause;

mod altitude;
mod minimums;

pub use altitude::AltitudeAlerter;
use minimums::Descent;
pub use minimums::MinimumsStage;

/// Sounds kept for a display that missed them.
const SOUNDS_KEPT: usize = 16;
/// Messages kept.
const MESSAGES_KEPT: usize = 60;
/// A message about something that is over goes this long after the pilot has read it,
/// seconds.
const READ_S: f64 = 60.0;

/// How urgent a crew alert is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AlertLevel {
    /// Tells that something is as it should be.
    Safe,
    /// For information.
    Advisory,
    /// Needs awareness.
    Caution,
    /// Needs immediate action.
    Warning,
}

/// A crew alert that holds while its cause does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrewAlert {
    /// Its text.
    pub text: String,
    /// How urgent it is.
    pub level: AlertLevel,
    /// The pilot has acknowledged it.
    pub acknowledged: bool,
}

/// A message of the system.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    /// Its text.
    pub text: String,
    /// When it came, seconds since power was applied.
    pub at_s: f64,
    /// The pilot has seen it.
    pub seen: bool,
    /// It is about what is installed, and not about the flight.
    pub system: bool,
    /// What it is about, while a cause that lasts holds it.
    about: Option<String>,
    urgency: u8,
    /// Seconds since the pilot has read it.
    read_s: f64,
}

/// Where to look for an airport.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WhereTo {
    /// The hour of a clock whose twelve is ahead, one to twelve.
    pub hour: u8,
    /// How far it is.
    pub away: Away,
}

/// How far away an airport is, as it is said.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Away {
    /// Less than one nautical mile.
    Nearer,
    /// So many half nautical miles, two to sixty.
    HalfMiles(u8),
    /// More than thirty nautical miles.
    Farther,
}

impl Away {
    /// The most half miles that are counted.
    const COUNTED: f64 = 60.0;

    /// What is said of `nm`.
    #[must_use]
    pub fn of(nm: f64) -> Self {
        let halves = round(nm * 2.0);
        if nm < 1.0 {
            Self::Nearer
        } else if halves > Self::COUNTED {
            Self::Farther
        } else {
            Self::HalfMiles(halves as u8)
        }
    }
}

/// A sound for the headset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sound {
    /// "Minimums, minimums."
    Minimums,
    /// The altitude alerter's tone.
    Altitude,
    /// The autopilot's disconnect tone.
    Disconnect,
    /// "Engaging autopilot."
    EngagingAutopilot,
    /// "Five hundred."
    FiveHundred,
    /// "Vertical track."
    VerticalTrack,
    /// "Traffic, traffic."
    Traffic,
    /// "Traffic not available."
    TrafficLost,
    /// "Caution, terrain."
    CautionTerrain,
    /// "Terrain ahead, pull up."
    TerrainPullUp,
    /// "Caution, obstacle."
    CautionObstacle,
    /// "Obstacle ahead, pull up."
    ObstaclePullUp,
    /// "Caution, sink rate."
    CautionSinkRate,
    /// "Sink rate, pull up."
    SinkRatePullUp,
    /// "Airspeed."
    Airspeed,
    /// A message's chime.
    Chime,
    /// A warning's tone.
    Warning,
    /// "Caution, terrain ahead."
    CautionTerrainAhead,
    /// "Terrain, terrain, pull up, pull up."
    TerrainTwicePullUp,
    /// "Caution, obstacle ahead."
    CautionObstacleAhead,
    /// "Obstacle, obstacle, pull up, pull up."
    ObstacleTwicePullUp,
    /// "Pull up."
    PullUp,
    /// The tone of the yaw damper letting go.
    YawDamper,
    /// "Airport, three o'clock, seven miles."
    AirportAt(WhereTo),
    /// "Maneuver and land. Airport, one o'clock, two miles."
    Land(WhereTo),
    /// "Approaching airport."
    ApproachingAirport,
    /// "Disconnect autopilot."
    DisconnectAutopilot,
    /// "Airport out of range."
    AirportOutOfRange,
    /// "No airports within glide range."
    NoAirports,
    /// "Emergency glide active."
    GlideActive,
    /// "Emergency glide disabled."
    GlideDisabled,
    /// "Emergency glide disabled. Low altitude."
    GlideTooLow,
    /// "Emergency glide canceled."
    GlideCancelled,
    /// "Emergency glide failure. Consider alternate landing area."
    GlideFailed,
    /// "Two thousand."
    TwoThousand,
    /// "One thousand."
    OneThousand,
}

/// Alerts, messages and sounds.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Alerts {
    /// The crew alerts now, the most urgent first.
    pub crew: Vec<CrewAlert>,
    /// Messages, latest first.
    pub messages: Vec<Message>,
    /// The last sounds with their serial numbers, oldest first.
    pub sounds: VecDeque<(u32, Sound)>,
    /// The altitude alerter.
    pub altitude: AltitudeAlerter,
    /// Where the aircraft is about the minimums.
    pub minimums: MinimumsStage,
    descent: Descent,
    next_serial: u32,
}

impl Alerts {
    /// Plays `sound` once.
    pub fn play(&mut self, sound: Sound) {
        self.next_serial = self.next_serial.wrapping_add(1);
        self.sounds.push_back((self.next_serial, sound));
        if self.sounds.len() > SOUNDS_KEPT {
            self.sounds.pop_front();
        }
    }

    /// Serial number of the last sound.
    #[must_use]
    pub const fn last_serial(&self) -> u32 {
        self.next_serial
    }

    /// The sounds after serial number `heard`, in order.
    pub fn sounds_after(&self, heard: u32) -> impl Iterator<Item = (u32, Sound)> + '_ {
        self.sounds
            .iter()
            .copied()
            .filter(move |(serial, _)| serial.wrapping_sub(heard).cast_signed() > 0)
    }

    /// Gives the message `text`, unless it is the one given last.
    pub fn tell(&mut self, text: impl Into<String>, at_s: f64) {
        let text = text.into();
        let repeated = self
            .messages
            .first()
            .is_some_and(|last| last.text == text && at_s - last.at_s < 30.0);
        if repeated {
            return;
        }
        self.put(Message {
            text,
            at_s,
            seen: false,
            system: false,
            about: None,
            urgency: 0,
            read_s: 0.0,
        });
    }

    fn put(&mut self, message: Message) {
        self.messages.insert(0, message);
        self.messages.truncate(MESSAGES_KEPT);
        self.play(Sound::Chime);
    }

    /// Holds the messages whose causes are in `causes`, and takes away those whose cause has
    /// ended or that were read `dt_s` too long ago.
    pub(super) fn hold_messages(&mut self, causes: &[Cause], at_s: f64, dt_s: f64) {
        self.messages.retain_mut(|message| {
            let Some(about) = &message.about else {
                message.read_s += if message.seen { dt_s } else { 0.0 };
                return message.read_s < READ_S;
            };
            let cause = causes.iter().find(|cause| cause.about == *about);
            // One that has become more urgent comes again, as a new message.
            let Some(cause) = cause.filter(|cause| cause.urgency <= message.urgency) else {
                return false;
            };
            message.text.clone_from(&cause.text);
            message.urgency = cause.urgency;
            true
        });
        for cause in causes {
            let mut held = self.messages.iter().filter_map(|m| m.about.as_ref());
            if held.any(|about| *about == cause.about) {
                continue;
            }
            self.put(Message {
                text: cause.text.clone(),
                at_s,
                seen: false,
                system: cause.system,
                about: Some(cause.about.clone()),
                urgency: cause.urgency,
                read_s: 0.0,
            });
        }
    }

    /// The message about the flight that has come last, until the pilot has read it.
    #[must_use]
    pub fn advice(&self) -> Option<&Message> {
        let mut messages = self.messages.iter();
        let last = messages.find(|message| !message.system)?;
        (!last.seen).then_some(last)
    }

    /// The pilot has looked at the messages.
    pub fn see_messages(&mut self) {
        for message in &mut self.messages {
            message.seen = true;
        }
    }

    /// The pilot acknowledges every crew alert.
    pub fn acknowledge(&mut self) {
        for alert in &mut self.crew {
            alert.acknowledged = true;
        }
    }

    /// Holds the crew alerts whose causes are in `causes`.
    pub(super) fn hold(&mut self, causes: &[(&str, AlertLevel)]) {
        // An alert that has become more urgent comes again, to be acknowledged again.
        self.crew.retain_mut(|alert| {
            let cause = causes.iter().find(|(text, _)| *text == alert.text);
            let Some((_, level)) = cause.filter(|(_, level)| *level <= alert.level) else {
                return false;
            };
            alert.level = *level;
            true
        });
        let mut warned = false;
        for (text, level) in causes {
            if self.crew.iter().any(|alert| alert.text == *text) {
                continue;
            }
            warned |= *level == AlertLevel::Warning;
            self.crew.push(CrewAlert {
                text: (*text).to_owned(),
                level: *level,
                acknowledged: false,
            });
        }
        self.crew
            .sort_by_key(|alert| core::cmp::Reverse(alert.level));
        if warned {
            self.play(Sound::Warning);
        }
    }

    pub(super) fn watch_altitude(
        &mut self,
        altitude_ft: Option<f64>,
        selected_ft: Option<f64>,
        sounds: bool,
        dt_s: f64,
    ) {
        if self.altitude.step(altitude_ft, selected_ft, dt_s) && sounds {
            self.play(Sound::Altitude);
        }
    }
}
