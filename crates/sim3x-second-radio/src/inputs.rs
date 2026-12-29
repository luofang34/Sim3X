//! What reaches the unit.

use sim3x_lines::{ComChannel, Miles, NavChannel, NavSignal};

use crate::course::Course;
use crate::find::Answer;
use crate::lookup::Labels;

/// What the database and the position together say of the station on a channel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KnownStation {
    /// The channel that was looked up.
    pub channel: NavChannel,
    /// The distance to it.
    pub distance: Miles,
}

/// Everything the unit knows of the world in one step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inputs {
    /// Its supply feeds it. Whoever has the supply judges its volts and rides through short
    /// gaps: for the unit it is there or it is not.
    pub is_fed: bool,
    /// There is a card in its slot that can be written.
    pub has_card: bool,
    /// The channels for speech on which somebody sends strongly enough for the squelch. The
    /// unit looks for its own among them, so a signal that was heard before it was tuned
    /// elsewhere counts for nothing.
    pub com_heard: [Option<ComChannel>; 2],
    /// What the receiver for navigation hears on its active channel. The name in it is the one
    /// the station sends: the unit takes its time to decode it.
    pub nav_active: Option<NavSignal>,
    /// What it hears on its standby, while [`crate::Tuning::nav_standby`] asks for that.
    pub nav_standby: Option<NavSignal>,
    /// The station on the active channel for navigation. Without a position or without a
    /// database there is none (RNV-017, RNV-026).
    pub known: Option<KnownStation>,
    /// A navigator tells it where it is.
    pub has_position: bool,
    /// It has no database of stations.
    pub lacks_database: bool,
    /// The stations on its channels, by the databases and the position, as
    /// [`SecondRadio::looks_up`](crate::SecondRadio::looks_up) asks for them.
    pub labels: Labels,
    /// What its databases say to [`SecondRadio::query`](crate::SecondRadio::query).
    pub answer: Option<Answer>,
    /// The course that is selected on an indicator beside the unit.
    pub course: Option<Course>,
    /// The two talk keys are held.
    pub talk: [bool; 2],
    /// The radio for speech has failed.
    pub com_failed: bool,
    /// The receiver for navigation has failed.
    pub nav_failed: bool,
}

impl Default for Inputs {
    /// A unit that is fed, with nothing at its antennas and nothing wrong with it.
    fn default() -> Self {
        Self {
            is_fed: true,
            has_card: false,
            com_heard: [None; 2],
            nav_active: None,
            nav_standby: None,
            known: None,
            has_position: false,
            lacks_database: false,
            labels: Labels::default(),
            answer: None,
            course: None,
            talk: [false; 2],
            com_failed: false,
            nav_failed: false,
        }
    }
}
