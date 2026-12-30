//! The position by satellite, and what is left of it when something goes wrong.

use libm::{asin, atan2, cos, sin};
use sim3x_lines::{Latitude, Longitude, PositionReport, Seconds};

use crate::home::SkyTold;
use crate::plan::Leg;
use crate::satellites::{Provider, Quality, SATELLITES, Satellite};
use crate::text::Text;
use crate::times::TOO_FEW_S;

/// Mean Earth radius in nautical miles, for spherical dead-reckoning projection.
const EARTH_RADIUS_NM: f64 = 6_371_000.0 / 1_852.0;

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
    dr: DeadReckoning,
}

/// Estimated navigation from the last known position and speed after GPS loss (sec. 1.10).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct DeadReckoning {
    active: bool,
    last_report: Option<PositionReport>,
    last_phase: Option<Text<8>>,
    projected: Option<PositionReport>,
}

/// Dead reckoning is only allowed in En Route (`ENR`) and Oceanic (`OCN`) phases (sec. 1.10).
fn is_allowed_phase(phase: &str) -> bool {
    matches!(phase, "ENR" | "OCN")
}

/// Projects `report` forward by `step_s` seconds along its last known ground track and speed.
fn advance_report(report: PositionReport, step_s: f64) -> PositionReport {
    let utc = report
        .utc
        .and_then(|utc| Seconds::new(utc.get() + step_s).ok());
    let (Some(speed), Some(track)) = (report.ground_speed, report.track) else {
        return PositionReport {
            kind: None,
            accuracy: None,
            utc,
            ..report
        };
    };
    let speed_kt = speed.get();
    if speed_kt <= 0.0 || step_s <= 0.0 {
        return PositionReport {
            kind: None,
            accuracy: None,
            utc,
            ..report
        };
    }
    let dist_rad = (speed_kt * step_s / 3_600.0) / EARTH_RADIUS_NM;
    let brng = track.get().to_radians();
    let lat1 = report.latitude.get().to_radians();
    let lon1 = report.longitude.get().to_radians();
    let (sin_lat1, cos_lat1) = (sin(lat1), cos(lat1));
    let (sin_d, cos_d) = (sin(dist_rad), cos(dist_rad));
    let sin_lat2 = (sin_lat1 * cos_d + cos_lat1 * sin_d * cos(brng)).clamp(-1.0, 1.0);
    let lat2 = asin(sin_lat2);
    let lon2 = lon1 + atan2(sin(brng) * sin_d * cos_lat1, cos_d - sin_lat1 * sin_lat2);
    let lat_deg = lat2.to_degrees().clamp(-90.0, 90.0);
    let wrapped = ((lon2.to_degrees() + 180.0) % 360.0 + 360.0) % 360.0 - 180.0;
    PositionReport {
        latitude: Latitude::new(lat_deg).unwrap_or(report.latitude),
        longitude: Longitude::new(wrapped).unwrap_or(report.longitude),
        kind: None,
        accuracy: None,
        utc,
        ..report
    }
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

    /// Updates dead-reckoning state and advances the projected position (sec. 1.10).
    pub(crate) fn follow_dead_reckoning(
        &mut self,
        satellites: &Satellites,
        leg: Option<&Leg>,
        step_s: f64,
    ) {
        if self.is_usable() {
            self.dr.active = false;
            self.dr.projected = None;
            if let Some(report) = satellites.report {
                self.dr.last_report = Some(report);
            }
            if let Some(phase) = leg
                .and_then(|active| active.guidance.as_ref())
                .map(|guidance| guidance.phase)
            {
                self.dr.last_phase = Some(phase);
            } else if leg.is_none() {
                self.dr.last_phase = None;
            }
            return;
        }
        if !matches!(self.navigation, Navigation::Lost(_)) {
            self.dr.active = false;
            self.dr.projected = None;
            return;
        }
        let Some(active) = leg else {
            self.dr.active = false;
            self.dr.projected = None;
            return;
        };
        if let Some(guidance) = active.guidance.as_ref()
            && !is_allowed_phase(guidance.phase.as_str())
        {
            self.dr.active = false;
            self.dr.projected = None;
            return;
        }
        if !self.dr.active {
            let can_enter = self.dr.last_report.is_some()
                && self
                    .dr
                    .last_phase
                    .is_some_and(|phase| is_allowed_phase(phase.as_str()));
            if !can_enter {
                return;
            }
            self.dr.active = true;
            self.dr.projected = self.dr.last_report.map(|r| PositionReport {
                kind: None,
                accuracy: None,
                ..r
            });
        }
        if let Some(report) = self.dr.projected {
            self.dr.projected = Some(advance_report(report, step_s));
        }
    }

    /// Whether dead reckoning is active after a loss of GPS position (sec. 1.10).
    pub(crate) const fn is_dead_reckoning(self) -> bool {
        self.dr.active
    }

    /// The projected dead-reckoning position while active.
    pub(crate) const fn dead_reckoning_report(self) -> Option<PositionReport> {
        if self.dr.active {
            self.dr.projected
        } else {
            None
        }
    }

    /// Whether what rests on the position may be used.
    pub(crate) const fn is_usable(self) -> bool {
        matches!(
            self.navigation,
            Navigation::Working | Navigation::WithoutIntegrity
        )
    }
}
