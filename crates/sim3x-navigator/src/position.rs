//! The position by satellite, and what is left of it when something goes wrong.

use sim3x_lines::{PositionReport, Seconds};

use crate::home::SkyTold;
use crate::satellites::{Provider, Quality, SATELLITES, Satellite};
use crate::times::TOO_FEW_S;

/// What the receiver for satellites tells in one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Satellites {
    /// The position, if it works one out.
    pub report: Option<PositionReport>,
    /// It has fewer satellites than it needs to navigate.
    pub are_too_few: bool,
    /// The position is wrong, and what makes it wrong could not be excluded in time.
    pub is_erroneous: bool,
    /// Its own test of integrity fails.
    pub has_lost_integrity: bool,
    /// It has been looking for a position for longer than it usually takes.
    pub searches_long: bool,
    /// The satellites it knows of.
    pub seen: [Option<Satellite>; SATELLITES],
    /// How good the position is.
    pub quality: Option<Quality>,
    /// Whose corrections it receives.
    pub corrected_by: Option<Provider>,
    /// Which satellites it will find where [`Navigator::asks_sky`](crate::Navigator::asks_sky)
    /// asks, by the orbits that they have told it.
    pub predicted: Option<SkyTold>,
    /// The time of its own clock, which has a battery: seconds since the beginning of 1970.
    pub clock: Option<Seconds>,
}

impl Satellites {
    /// No satellite is received and nothing is known.
    pub const NONE: Self = Self {
        report: None,
        are_too_few: true,
        is_erroneous: false,
        has_lost_integrity: false,
        searches_long: false,
        seen: [None; SATELLITES],
        quality: None,
        corrected_by: None,
        predicted: None,
        clock: None,
    };
}

/// Why navigation by satellite is lost.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Loss {
    /// There are not enough satellites.
    TooFewSatellites,
    /// The position is wrong.
    Erroneous,
    /// The receiver does not answer.
    Receiver,
}

/// How navigation by satellite stands. Dead reckoning (sec. 1.10) is not among them: what the
/// unit is told of the guidance along the plan has none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Navigation {
    /// There was no position yet since power came.
    #[default]
    Acquiring,
    /// It works.
    Working,
    /// It works, but its integrity is not sure (NGP-017).
    WithoutIntegrity,
    /// It is lost: nothing that rests on it is to be used.
    Lost(Loss),
}

/// The state, and for how long the satellites have been too few.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Fix {
    pub(crate) navigation: Navigation,
    without_s: Option<f64>,
    had_position: bool,
}

impl Fix {
    /// The receiver tells `satellites`, or does not answer, `step_s` after the last time.
    pub(crate) fn follow(&mut self, satellites: &Satellites, is_silent: bool, step_s: f64) {
        let has_solution = satellites.report.is_some() && !satellites.are_too_few;
        self.without_s = if has_solution && !is_silent {
            None
        } else {
            Some(self.without_s.map_or(0.0, |for_s| for_s + step_s))
        };
        let is_over = self.without_s.is_some_and(|for_s| for_s > TOO_FEW_S);
        self.navigation = match self.navigation {
            _ if is_silent => Navigation::Lost(Loss::Receiver),
            _ if satellites.is_erroneous => Navigation::Lost(Loss::Erroneous),
            // It is back with the first good solution; that is assumed.
            _ if has_solution && satellites.has_lost_integrity => Navigation::WithoutIntegrity,
            _ if has_solution => Navigation::Working,
            Navigation::Working | Navigation::WithoutIntegrity if is_over => {
                Navigation::Lost(Loss::TooFewSatellites)
            }
            Navigation::Lost(_) if !self.had_position => Navigation::Acquiring,
            Navigation::Lost(_) => Navigation::Lost(Loss::TooFewSatellites),
            same => same,
        };
        self.had_position |= self.is_usable();
    }

    /// Whether what rests on the position may be used.
    pub(crate) const fn is_usable(self) -> bool {
        matches!(
            self.navigation,
            Navigation::Working | Navigation::WithoutIntegrity
        )
    }
}
