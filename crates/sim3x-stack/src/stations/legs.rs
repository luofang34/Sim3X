//! What the navigator shows beside the legs of its plan and their rows do not have
//! (190-01004-03 Rev. P, sec. 4.3.6).

use alloc::vec::Vec;

use sim3x_avionics::Suite;
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{AltitudeLimit, NavDb};
use sim3x_avionics::suite::fms::{FlightPlan, PlanLeg, enroute_s};
use sim3x_avionics::suite::safe::SafeAltitudes;
use sim3x_lines::{Height, Seconds};
use sim3x_navigator::{LegAltitude, LegMore, LegsAsked, Navigator, PlanColumn};

use super::{Here, LIST_NM, Stations};
use crate::Stack;

/// The plan on whose list the crew works.
#[derive(Debug, Clone, Copy)]
struct Worked<'a> {
    plan: &'a FlightPlan,
    /// The leg that is flown. Nobody flies one of the catalogue.
    active: Option<usize>,
    /// Where the aircraft is.
    here: Option<LatLon>,
}

/// The way of a leg, straight over the ground.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Way {
    from: LatLon,
    to: LatLon,
}

/// The height that clears everything along a way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Cleared {
    /// The place of the leg in the plan.
    place: usize,
    way: Way,
    height: Option<Height>,
}

impl Way {
    /// That of the leg at `place`. One that was flown has none any more, and one that begins or
    /// ends at no point has none yet.
    fn of(place: usize, Worked { plan, active, here }: Worked<'_>) -> Option<Self> {
        let end = |place: usize| plan.legs.get(place).and_then(PlanLeg::place);
        let from = match active {
            Some(active) if place < active => return None,
            Some(active) if place == active => here?,
            _ => end(place.checked_sub(1)?)?,
        };
        Some(Self {
            from,
            to: end(place)?,
        })
    }

    /// Whether a height that was looked up for it holds for `now` too.
    fn is_still(&self, now: &Self) -> bool {
        self.to == now.to && self.from.distance_nm(now.from) < LIST_NM
    }
}

impl Stations {
    /// The answer to what the unit in the `stack` [asks](Navigator::asks_legs) about the legs of
    /// the plan on whose list the crew works: the one that `suite` flies or one of the catalogue.
    /// Nobody flies those, and so it is not known how long their legs take.
    pub fn legs(
        &mut self,
        stack: &Stack,
        suite: &Suite,
        db: &dyn NavDb,
    ) -> [Option<LegMore>; LegsAsked::COUNT] {
        let flown = &suite.fms.navigator.flown;
        let unit = stack.navigator();
        let asked = unit.and_then(Navigator::asks_legs);
        let (Some(unit), Some(asked), Some(plan)) = (unit, asked, stack.worked_plan(flown)) else {
            self.cleared = [None; LegsAsked::COUNT];
            return [None; LegsAsked::COUNT];
        };
        let is_flown = unit.edits().is_none();
        let worked = Worked {
            plan,
            active: flown.active_index().filter(|_| is_flown),
            here: Here::of(unit).map(|here| here.at),
        };
        self.clear(&asked, worked, db);
        let listed = if is_flown {
            flown.listed(&suite.unflown_legs(flown))
        } else {
            Vec::new()
        };
        let fix = suite.sensed.navigator.fix.as_ref();
        let time = |nm: Option<f64>| Seconds::new(enroute_s(nm?, fix?.ground_speed_kt)?).ok();
        asked.places.map(|place| {
            let place = place?;
            let leg = plan.legs.get(place)?;
            let figures = listed.get(place).copied().unwrap_or_default();
            let mut cleared = self.cleared.iter().flatten();
            let cleared = cleared.find(|cleared| cleared.place == place);
            Some(LegMore {
                place,
                enroute: time(figures.nm),
                until: time(figures.total_nm),
                altitude: leg.limit().and_then(altitude),
                safe: cleared.and_then(|cleared| cleared.height),
            })
        })
    }

    /// Looks up the heights along the legs that are `asked` for, if they are shown and not known.
    fn clear(&mut self, asked: &LegsAsked, worked: Worked<'_>, db: &dyn NavDb) {
        let known = self.cleared;
        let is_shown = asked.shows(PlanColumn::SafeAltitude);
        self.cleared = asked.places.map(|place| {
            let place = place.filter(|_| is_shown)?;
            let way = Way::of(place, worked)?;
            let mut known = known.into_iter().flatten();
            let still = known.find(|known| known.way.is_still(&way));
            let (way, height) = still.map_or_else(
                || {
                    let found = SafeAltitudes::from(way.from, Some(way.to), db);
                    (way, found.route_ft.and_then(height))
                },
                |known| (known.way, known.height),
            );
            Some(Cleared { place, way, height })
        });
    }
}

fn height(ft: f64) -> Option<Height> {
    Height::new(ft).ok()
}

/// `limit` in the terms of the unit.
fn altitude(limit: AltitudeLimit) -> Option<LegAltitude> {
    Some(match limit {
        AltitudeLimit::At(ft) => LegAltitude::At(height(ft)?),
        AltitudeLimit::AtOrAbove(ft) => LegAltitude::AtOrAbove(height(ft)?),
        AltitudeLimit::AtOrBelow(ft) => LegAltitude::AtOrBelow(height(ft)?),
        AltitudeLimit::Between(low, high) => LegAltitude::Between(height(low)?, height(high)?),
    })
}
