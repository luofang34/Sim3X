//! The heights that clear the ground around the navigator's aircraft and along its way.

use alloc::vec::Vec;

use sim3x_avionics::Suite;
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::suite::fms::Navigation;
use sim3x_avionics::suite::safe::SafeAltitudes;
use sim3x_lines::Height;
use sim3x_navigator::{Navigator, Plan, SafeHeights};

use super::{Here, LIST_NM, Stations};
use crate::Stack;

/// They, with where the aircraft was then and where the leg ended that it flew.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Heights {
    at: LatLon,
    leg_end: Option<LatLon>,
    safe: SafeHeights,
}

/// The height that clears everything along the stretch of a trip, with the places over which that
/// leads.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Along {
    way: Vec<LatLon>,
    height: Option<Height>,
}

impl Along {
    fn of(way: Vec<LatLon>, db: &dyn NavDb) -> Self {
        let legs = way.iter().zip(way.iter().skip(1));
        let heights = legs.map(|(from, to)| SafeAltitudes::from(*from, Some(*to), db).route_ft);
        // While one leg has none there is no highest: it could be that one.
        let highest = heights.reduce(|high, here| Some(high?.max(here?)));
        let height = highest.flatten().and_then(|ft| Height::new(ft).ok());
        Self { way, height }
    }

    /// Whether it holds for the `now` way too.
    fn is_still(&self, now: &[LatLon]) -> bool {
        let mut both = self.way.iter().zip(now);
        self.way.len() == now.len() && both.all(|(then, now)| then.distance_nm(*now) < LIST_NM)
    }
}

impl Stations {
    /// Puts the height that clears the ground along the stretch into the `plan` that the navigator
    /// of `stack` is told, while its crew plans a trip. `suite` flies.
    pub fn clear_trip(&mut self, stack: &Stack, suite: &Suite, plan: &mut Plan, db: &dyn NavDb) {
        let plans_trip = stack.navigator().is_some_and(Navigator::plans_trip);
        let known = plan.stretch.as_mut().filter(|_| plans_trip);
        // A leg that was flown has no way any more.
        let Some(known) = known.filter(|known| known.distance.is_some()) else {
            self.trip = None;
            return;
        };
        let way = stack.way(known, suite);
        let still = self.trip.take().filter(|trip| trip.is_still(&way));
        let trip = still.unwrap_or_else(|| Along::of(way, db));
        known.safe = trip.height;
        self.trip = Some(trip);
    }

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
