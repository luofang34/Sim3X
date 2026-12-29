//! Whether satellites will be there where and when the crew arrives (190-01004-03 Rev. P,
//! sec. 14.3).
//!
//! The unit asks for the sky at some times around the arrival, one after the other, and judges
//! each as it is told. That these lie up to a quarter of an hour before and behind it is in
//! 190-02046-01 Rev. A, "RAIM Prediction"; how many there are is assumed. The section tells no
//! limit, and speaks of approaches: theirs, which is the narrowest, is assumed for any waypoint.

use sim3x_lines::{Latitude, Longitude, Refused, Seconds};

use crate::navigator::Navigator;
use crate::plan::{Purpose, Waypoint};
use crate::satellites::{SATELLITES, Sight, is_enough};

use super::TimeOf;

/// How long before the arrival the first sky is judged, seconds.
const BEFORE_S: f64 = 900.0;
/// The time from one to the next, seconds.
const APART_S: f64 = 300.0;
/// How many are judged.
const SKIES: u8 = 7;

/// A touch of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PredictionTouch {
    /// 'Waypoint'.
    Waypoint,
    /// 'Compute RAIM'.
    Compute,
}

/// Where and when the unit wants to know what satellites there are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkyAsked {
    /// The latitude.
    pub latitude: Latitude,
    /// The longitude.
    pub longitude: Longitude,
    /// The time, seconds since the beginning of 1970.
    pub utc: Seconds,
}

/// The satellites there that a receiver would use.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkyTold {
    /// Where and when.
    pub asked: SkyAsked,
    /// Where they stand.
    pub seen: [Option<Sight>; SATELLITES],
}

/// What is known of the waypoint and the time that are chosen (190-02327-03 Rev. H, "RAIM Status
/// Indications").
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) enum Prediction {
    /// Nothing was worked out for them.
    #[default]
    Unknown,
    /// It is being worked out for this time, and so many skies were good.
    Computing(Seconds, u8),
    /// The satellites check each other all the time.
    Available,
    /// They do not.
    Unavailable,
}

/// What the crew has chosen, and what came of it. That it goes with the power is assumed.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Arrival {
    pub(crate) waypoint: Option<Waypoint>,
    /// None as long as the time is the present one.
    pub(super) utc: Option<Seconds>,
    pub(crate) prediction: Prediction,
}

impl Navigator {
    /// The place and the time for which the unit wants to know the satellites.
    pub fn asks_sky(&self) -> Option<SkyAsked> {
        let arrival = &self.session.arrival;
        let Prediction::Computing(utc, good) = arrival.prediction else {
            return None;
        };
        let waypoint = arrival.waypoint?;
        Some(SkyAsked {
            latitude: waypoint.latitude,
            longitude: waypoint.longitude,
            utc: Seconds::new(utc.get() - BEFORE_S + f64::from(good) * APART_S).ok()?,
        })
    }

    /// Judges the sky that it is told.
    pub(crate) fn follow_prediction(&mut self) {
        let Prediction::Computing(utc, good) = self.session.arrival.prediction else {
            return;
        };
        let told = self.inputs.satellites.predicted;
        let Some(told) = told.filter(|told| Some(told.asked) == self.asks_sky()) else {
            return;
        };
        let good = good.saturating_add(1);
        self.session.arrival.prediction = if !is_enough(told.seen.into_iter().flatten()) {
            Prediction::Unavailable
        } else if good < SKIES {
            Prediction::Computing(utc, good)
        } else {
            Prediction::Available
        };
    }

    pub(super) fn touch_prediction(&mut self, touch: PredictionTouch) -> Result<(), Refused> {
        match touch {
            PredictionTouch::Waypoint => self.open_ident(Purpose::Prediction),
            PredictionTouch::Compute if self.can_predict() => {
                let utc = self.chosen_time(TimeOf::Arrival);
                self.session.arrival.prediction =
                    Prediction::Computing(utc.ok_or(Refused::KeyInhibited)?, 0);
                Ok(())
            }
            PredictionTouch::Compute => Err(Refused::KeyInhibited),
        }
    }

    /// All is chosen that it is worked out from, and it is not at it already.
    pub(crate) fn can_predict(&self) -> bool {
        let arrival = &self.session.arrival;
        let is_at_it = matches!(arrival.prediction, Prediction::Computing(..));
        arrival.waypoint.is_some() && self.chosen_time(TimeOf::Arrival).is_some() && !is_at_it
    }

    /// A waypoint was found for it, and its page is shown again.
    pub(crate) fn choose_arrival(&mut self, waypoint: Waypoint) -> Result<(), Refused> {
        let arrival = &mut self.session.arrival;
        arrival.waypoint = Some(waypoint);
        arrival.prediction = Prediction::Unknown;
        self.back_to_utilities()
    }
}
