//! Whether a leg that comes from outside can be flown.

use crate::earth::LatLon;
use crate::navdata::AltitudeLimit;

use super::{By, End, Leg, Length, Path};

/// No leg is longer or farther from its station than this, nautical miles.
const MOST_NM: f64 = 5_000.0;
/// No straight part of a hold takes longer than this, seconds.
const MOST_HOLD_S: f64 = 3_600.0;

impl Leg {
    /// Its places are on the Earth, its figures are numbers, and it has the fix that its path
    /// and its end need. A leg that is read from a file or a network was not made by one of
    /// the functions here.
    #[must_use]
    pub fn is_sound(&self) -> bool {
        let has_fix = self.fix.is_some();
        let is_placed = self.fix.as_ref().is_none_or(|fix| fix.at.is_on_earth());
        let is_kept = self.altitude.is_none_or(is_known)
            && self.speed.is_none_or(|limit| limit.kt.is_finite())
            && self.angle_deg.is_none_or(f64::is_finite);
        is_placed && is_kept && self.path.is_sound(has_fix) && self.end.is_sound(has_fix)
    }
}

impl Path {
    fn is_sound(&self, has_fix: bool) -> bool {
        match *self {
            Self::Start | Self::Track | Self::Direct => has_fix,
            Self::Course { deg, by } => deg.is_finite() && (has_fix || by == By::Here),
            Self::Heading { deg } => deg.is_finite(),
            Self::Arc { centre, .. } => has_fix && centre.is_on_earth(),
            Self::Hold {
                inbound_deg,
                length,
                ..
            } => {
                let is_long = match length {
                    Length::Time(s) => (0.0..=MOST_HOLD_S).contains(&s),
                    Length::Distance(nm) => (0.0..=MOST_NM).contains(&nm),
                };
                has_fix && inbound_deg.is_finite() && is_long
            }
            Self::Reversal {
                barb_deg,
                within_nm,
                ..
            } => has_fix && barb_deg.is_finite() && (0.0..=MOST_NM).contains(&within_nm),
        }
    }
}

impl End {
    fn is_sound(&self, has_fix: bool) -> bool {
        let is_near =
            |station: LatLon, nm: f64| station.is_on_earth() && (0.0..=MOST_NM).contains(&nm);
        match *self {
            Self::Fix => has_fix,
            Self::Altitude(ft) => ft.is_finite(),
            Self::Distance { station, nm, .. } => is_near(station, nm),
            Self::Radial { station, deg } => station.is_on_earth() && deg.is_finite(),
            Self::Length(nm) => has_fix && (0.0..=MOST_NM).contains(&nm),
            Self::NextLeg | Self::Crew => true,
        }
    }
}

fn is_known(limit: AltitudeLimit) -> bool {
    match limit {
        AltitudeLimit::At(ft) | AltitudeLimit::AtOrAbove(ft) | AltitudeLimit::AtOrBelow(ft) => {
            ft.is_finite()
        }
        AltitudeLimit::Between(low, high) => low.is_finite() && high.is_finite(),
    }
}
