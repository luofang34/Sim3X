//! What the navigator shows beside the legs of its plan and their rows do not have
//! (190-01004-03 Rev. P, sec. 4.3.6).

use sim3x_avionics::Suite;
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{AltitudeLimit, NavDb};
use sim3x_avionics::suite::fms::{Navigation, PlanLeg, enroute_s};
use sim3x_avionics::suite::safe::SafeAltitudes;
use sim3x_lines::{Height, Seconds};
use sim3x_navigator::{LegAltitude, LegMore, LegsAsked, Navigator, PlanColumn};

use super::{Here, LIST_NM, Stations};

/// The way of a leg, straight over the ground.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Way {
    from: LatLon,
    to: LatLon,
    /// It begins where the aircraft is.
    is_flown: bool,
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
    /// That of the leg at `place` of the plan `flown`, for an aircraft that is `here`. One that was
    /// flown has none any more, and one that begins or ends at no point has none yet.
    fn of(place: usize, flown: &Navigation, here: Option<LatLon>) -> Option<Self> {
        let end = |place: usize| flown.plan.legs.get(place).and_then(PlanLeg::place);
        let active = flown.active_index();
        let is_flown = active == Some(place);
        if active.is_some_and(|active| place < active) {
            return None;
        }
        Some(Self {
            from: if is_flown {
                here?
            } else {
                end(place.checked_sub(1)?)?
            },
            to: end(place)?,
            is_flown,
        })
    }

    /// Whether a height that was looked up for it holds for `now` too.
    fn is_still(&self, now: &Self) -> bool {
        let has_moved = self.from.distance_nm(now.from) >= LIST_NM;
        self == now || (self.is_flown && now.is_flown && self.to == now.to && !has_moved)
    }
}

impl Stations {
    /// The answer to what `unit` [asks](Navigator::asks_legs) about the legs of its plan, which
    /// `suite` has.
    pub fn legs(
        &mut self,
        unit: &Navigator,
        suite: &Suite,
        db: &dyn NavDb,
    ) -> [Option<LegMore>; LegsAsked::COUNT] {
        let flown = &suite.fms.navigator.flown;
        let Some(asked) = unit.asks_legs() else {
            self.cleared = [None; LegsAsked::COUNT];
            return [None; LegsAsked::COUNT];
        };
        let here = Here::of(unit).map(|here| here.at);
        self.clear(&asked, flown, here, db);
        let listed = flown.listed(&suite.unflown_legs(flown));
        let fix = suite.sensed.navigator.fix.as_ref();
        let time = |nm: Option<f64>| Seconds::new(enroute_s(nm?, fix?.ground_speed_kt)?).ok();
        let shows_altitude = asked.shows(PlanColumn::Altitude);
        asked.places.map(|place| {
            let place = place?;
            let leg = flown.plan.legs.get(place)?;
            let figures = listed.get(place).copied().unwrap_or_default();
            let mut cleared = self.cleared.iter().flatten();
            let cleared = cleared.find(|cleared| cleared.place == place);
            Some(LegMore {
                place,
                enroute: time(figures.nm),
                until: time(figures.total_nm),
                altitude: leg.limit().filter(|_| shows_altitude).and_then(altitude),
                safe: cleared.and_then(|cleared| cleared.height),
            })
        })
    }

    /// Looks up the heights along the legs that are `asked` for, if they are shown and not known.
    fn clear(
        &mut self,
        asked: &LegsAsked,
        flown: &Navigation,
        here: Option<LatLon>,
        db: &dyn NavDb,
    ) {
        let known = self.cleared;
        let is_shown = asked.shows(PlanColumn::SafeAltitude);
        self.cleared = asked.places.map(|place| {
            let place = place.filter(|_| is_shown)?;
            let way = Way::of(place, flown, here)?;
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
