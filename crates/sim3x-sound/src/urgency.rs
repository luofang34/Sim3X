//! What is to be heard first.

use sim3x_avionics::suite::alerts::Sound;

/// How urgent a sound is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Urgency {
    /// It can wait for everything else.
    Message,
    /// The crew expects it, or can wait a moment for it.
    Advisory,
    /// The crew must know of it.
    Caution,
    /// The crew must act now; it cuts short what is less urgent.
    Warning,
}

impl Urgency {
    /// The urgency of `sound`.
    #[must_use]
    pub const fn of(sound: Sound) -> Self {
        match sound {
            Sound::TerrainPullUp
            | Sound::TerrainTwicePullUp
            | Sound::ObstaclePullUp
            | Sound::ObstacleTwicePullUp
            | Sound::SinkRatePullUp
            | Sound::PullUp => Self::Warning,
            Sound::CautionTerrain
            | Sound::CautionTerrainAhead
            | Sound::CautionObstacle
            | Sound::CautionObstacleAhead
            | Sound::Airspeed
            | Sound::Traffic
            | Sound::Warning
            | Sound::Disconnect
            | Sound::EngagingAutopilot
            | Sound::AirportAt(_)
            | Sound::Land(_)
            | Sound::DisconnectAutopilot
            | Sound::AirportOutOfRange
            | Sound::NoAirports
            | Sound::GlideFailed => Self::Caution,
            // It names what the airport and the autopilot after it are about, so that it may
            // not wait behind them.
            Sound::GlideActive => Self::Caution,
            // In TSO-C151b, appendix 1, tables 4-2 and 4-3, the caution of a sink comes after
            // the calls of a height.
            Sound::Minimums
            | Sound::FiveHundred
            | Sound::CautionSinkRate
            | Sound::VerticalTrack
            | Sound::Altitude
            | Sound::YawDamper
            | Sound::ApproachingAirport
            | Sound::GlideDisabled
            | Sound::GlideTooLow
            | Sound::GlideCancelled
            | Sound::TwoThousand
            | Sound::OneThousand
            | Sound::TrafficLost => Self::Advisory,
            Sound::Chime => Self::Message,
        }
    }

    /// Whether `sound` is heard between two words of a warning that is said again and again. The
    /// public order of the alerts of the ground names neither the speed that is lost nor the
    /// aircraft's own warnings, so that it does not keep them silent; that they come between is
    /// our own.
    pub(crate) const fn speaks_between(sound: Sound) -> bool {
        matches!(sound, Sound::Airspeed | Sound::Warning)
    }
}
