//! The lists from which the crew chooses a waypoint whose identifier it does not know
//! (190-01004-03 Rev. P, sec. 4.1).

use alloc::vec::Vec;

use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{NavDb, NavPoint};
use sim3x_avionics::suite::fms::{FlightPlan, Fms};
use sim3x_navigator::{Place, Sought, WaypointKind, WaypointSource};

use super::kinds::named_kind;
use super::places::described;
use super::{LIST_NM, NAMES_NM, Stations, stations_of};

/// How far the aircraft goes before what was found for `source` is looked for again.
pub(super) const fn holds_for_nm(source: WaypointSource) -> f64 {
    match source {
        WaypointSource::Recent | WaypointSource::Plan => f64::INFINITY,
        WaypointSource::Nearest | WaypointSource::User => LIST_NM,
        WaypointSource::Name | WaypointSource::City => NAMES_NM,
    }
}

/// The points aboard among which `source` chooses, as they stand there. None are for a source
/// that is in the databases.
pub(super) fn aboard<'a>(
    source: WaypointSource,
    plan: Option<&'a FlightPlan>,
    fms: &'a Fms,
) -> Vec<&'a NavPoint> {
    match source {
        WaypointSource::Recent => fms.recent.iter().collect(),
        WaypointSource::Plan => plan.map(stations_of).unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// What the unit is told of `sought`: the nearest first, unless the points `aboard` have an order
/// of their own.
pub(super) fn places<'a>(
    sought: &Sought,
    near: LatLon,
    (aboard, own): (&'a [NavPoint], &'a [NavPoint]),
    db: &'a dyn NavDb,
) -> impl Iterator<Item = Place> + use<'a> {
    let text = sought.words.as_str();
    let mut points = match sought.source {
        WaypointSource::Name => db.searching(text, false, near, usize::MAX),
        WaypointSource::City => db.searching(text, true, near, usize::MAX),
        WaypointSource::User => {
            let mut points = own.to_vec();
            let away_nm = |point: &NavPoint| near.distance_nm(point.at);
            points.sort_by(|one, other| away_nm(one).total_cmp(&away_nm(other)));
            points
        }
        _ => aboard.to_vec(),
    };
    let wanted = sought.kind;
    points.retain(move |point| fits(point, wanted));
    let found = points.into_iter();
    found.filter_map(|point| described(&point, db))
}

/// Whether `point` has a name by which the crew can ask for it, and is what is `wanted`.
fn fits(point: &NavPoint, wanted: Option<WaypointKind>) -> bool {
    let kind = named_kind(point.kind);
    kind.is_some() && (wanted.is_none() || kind == wanted)
}

impl Stations {
    /// Looks again at what was found among the points aboard once they are no longer `points`:
    /// the crew can change the plan at the display as well.
    pub(super) fn follow_aboard(&mut self, points: &[&NavPoint]) {
        if !self.aboard.iter().eq(points.iter().copied()) {
            self.aboard = points.iter().map(|point| (*point).clone()).collect();
            self.places = None;
        }
    }
}
