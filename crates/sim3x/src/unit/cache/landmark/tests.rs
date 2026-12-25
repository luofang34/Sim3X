//! What the position is told from where the country has only some kinds of places.

use sim3x_avionics::demo::{FIELD, Flier, point};
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{
    Airport, AirportFrequency, Airspace, AirwayLeg, AirwayLevel, Edition, EmptyNavDb, NavDb,
    NavPoint, Obstacle, PointKind, ProcedureHead, ProcedureLeg,
};

/// A country with these places and nothing else.
struct Places(Vec<NavPoint>);

impl NavDb for Places {
    fn nearest(&self, kind: PointKind, near: LatLon, limit: usize) -> Vec<NavPoint> {
        let far = |point: &NavPoint| point.at.distance_nm(near);
        let mut found: Vec<_> = self.0.iter().filter(|p| p.kind == kind).cloned().collect();
        found.sort_by(|a, b| far(a).total_cmp(&far(b)));
        found.truncate(limit);
        found
    }
    fn editions(&self) -> Vec<Edition> {
        EmptyNavDb.editions()
    }
    fn airport(&self, ident: &str) -> Option<Airport> {
        EmptyNavDb.airport(ident)
    }
    fn named(&self, ident: &str, near: LatLon) -> Vec<NavPoint> {
        EmptyNavDb.named(ident, near)
    }
    fn starting_with(&self, prefix: &str, near: LatLon, limit: usize) -> Vec<NavPoint> {
        EmptyNavDb.starting_with(prefix, near, limit)
    }
    fn searching(&self, text: &str, city: bool, near: LatLon, limit: usize) -> Vec<NavPoint> {
        EmptyNavDb.searching(text, city, near, limit)
    }
    fn within(&self, corners: [LatLon; 2], kinds: &[PointKind], limit: usize) -> Vec<NavPoint> {
        EmptyNavDb.within(corners, kinds, limit)
    }
    fn procedures(&self, ident: &str) -> Vec<ProcedureHead> {
        EmptyNavDb.procedures(ident)
    }
    fn procedure(&self, ident: &str, key: &str, by: Option<&str>) -> Vec<ProcedureLeg> {
        EmptyNavDb.procedure(ident, key, by)
    }
    fn airway_through(&self, route: &str, through: &str) -> Vec<NavPoint> {
        EmptyNavDb.airway_through(route, through)
    }
    fn airway_legs(&self, at: LatLon, nm: f64, of: AirwayLevel, limit: usize) -> Vec<AirwayLeg> {
        EmptyNavDb.airway_legs(at, nm, of, limit)
    }
    fn airway(&self, route: &str, from: &str, to: &str) -> Vec<NavPoint> {
        EmptyNavDb.airway(route, from, to)
    }
    fn airspaces(&self, near: LatLon, radius_nm: f64) -> Vec<Airspace> {
        EmptyNavDb.airspaces(near, radius_nm)
    }
    fn airspace_frequencies(&self, space: &Airspace) -> Vec<AirportFrequency> {
        EmptyNavDb.airspace_frequencies(space)
    }
    fn obstacles(&self, near: LatLon, radius_nm: f64) -> Vec<Obstacle> {
        EmptyNavDb.obstacles(near, radius_nm)
    }
    fn terrain_ft(&self, at: LatLon) -> Option<f64> {
        EmptyNavDb.terrain_ft(at)
    }
    fn variation_deg(&self, at: LatLon) -> f64 {
        EmptyNavDb.variation_deg(at)
    }
}

/// The nearest large airport, station or city, in that order, however near the others are.
#[test]
fn without_a_choice_an_airport_goes_before_a_station_and_that_before_a_city() {
    let mut airport = point("KBIG", PointKind::Airport, 0.0, 90.0);
    airport.towered = true;
    let mut country = Places(vec![
        point("TOWN", PointKind::City, 0.0, 1.0),
        point("CROSS", PointKind::Fix, 0.0, 0.5),
        point("VRN", PointKind::Vor, 0.0, 30.0),
        point("VRF", PointKind::Vor, 0.0, 40.0),
        airport,
    ]);
    let suite = Flier::at(0.0, 0.0, 0.0).suite;
    for wanted in ["KBIG", "VRN", "VRF", "TOWN"] {
        let landmark = super::nearest(None, FIELD, &suite, &country).unwrap();
        assert_eq!(landmark.ident, wanted);
        country.0.retain(|place| place.ident != wanted);
    }
    assert_eq!(super::nearest(None, FIELD, &suite, &country), None);
}
