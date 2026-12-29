//! The heights that clear the ground around the navigator's aircraft and along its way.

use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::suite::fms::Navigation;
use sim3x_avionics::suite::safe::SafeAltitudes;
use sim3x_lines::Height;
use sim3x_navigator::{Navigator, SafeHeights};

use super::{Here, LIST_NM, Stations};

/// They, with where the aircraft was then and where the leg ended that it flew.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Heights {
    at: LatLon,
    leg_end: Option<LatLon>,
    safe: SafeHeights,
}

impl Stations {
    /// Them for `unit`, whose plan `flown` has, while it shows them.
    pub fn safe_heights(
        &mut self,
        unit: &Navigator,
        flown: &Navigation,
        db: &dyn NavDb,
    ) -> SafeHeights {
        let Some(Here { at, .. }) = Here::of(unit).filter(|_| unit.shows_safe_heights()) else {
            self.heights = None;
            return SafeHeights::NONE;
        };
        let leg_end = flown.leg.as_ref().and_then(|leg| leg.to.place());
        let still_hold =
            |known: &Heights| known.leg_end == leg_end && known.at.distance_nm(at) < LIST_NM;
        let known = self.heights.filter(still_hold).unwrap_or_else(|| {
            let found = SafeAltitudes::from(at, leg_end, db);
            let height = |feet: Option<f64>| Height::new(feet?).ok();
            Heights {
                at,
                leg_end,
                safe: SafeHeights {
                    around: height(found.around_ft),
                    route: height(found.route_ft),
                },
            }
        });
        self.heights = Some(known);
        known.safe
    }
}
