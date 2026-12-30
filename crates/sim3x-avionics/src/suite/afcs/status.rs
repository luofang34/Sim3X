//! What the mode annunciator says about the autopilot itself.

use super::{Disconnected, ServoTest, Shown};

/// The state of the autopilot, the gravest first where several hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutopilotStatus {
    /// The servos test themselves before the flight.
    Testing,
    /// It disconnected itself, and the crew has not acknowledged it.
    Failed,
    /// Neither the director nor the autopilot can work.
    NoDirector,
    /// The crew disconnected it a moment ago.
    Disengaged,
    /// The autopilot cannot engage; the director works.
    NoAutopilot,
    /// It flies the aircraft.
    Engaged,
    /// It is off, and ready.
    Off,
}

/// The state of the yaw damper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YawDamperStatus {
    /// It disconnected itself, and the crew has not acknowledged it.
    Failed,
    /// The crew turned it off a moment ago.
    Disengaged,
    /// It works.
    Engaged,
    /// It is off, or there is none.
    Off,
}

impl From<&Shown> for AutopilotStatus {
    fn from(shown: &Shown) -> Self {
        let servos = &shown.servos;
        match shown.disconnected {
            _ if servos.test == ServoTest::Runs => Self::Testing,
            Some(Disconnected {
                by_itself: true, ..
            }) => Self::Failed,
            _ if !shown.has_attitude => Self::NoDirector,
            Some(_) => Self::Disengaged,
            None if !servos.are_ready => Self::NoAutopilot,
            None if shown.is_engaged => Self::Engaged,
            None => Self::Off,
        }
    }
}

impl From<&Shown> for YawDamperStatus {
    fn from(shown: &Shown) -> Self {
        match shown.yaw_undamped {
            Some(Disconnected {
                by_itself: true, ..
            }) => Self::Failed,
            Some(_) => Self::Disengaged,
            None if shown.is_yaw_damped => Self::Engaged,
            None => Self::Off,
        }
    }
}
