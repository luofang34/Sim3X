//! What is nearest to the aircraft, for the lists of the navigator (190-01004-03 Rev. P, sec. 12).

#[cfg(test)]
mod tests;

use alloc::vec::Vec;

use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{
    Airport, AirportCriteria, ApproachGuidance, NavDb, NavPoint, PointKind, ProcedureHead,
    ProcedureKind, Site, WantedSurface,
};
use sim3x_avionics::regions;
use sim3x_navigator::{
    FOUND, Frequency, Listed, NEAREST_NM, NearestAirports, Place, Side, SurfaceLimit, Text,
    WaypointKind,
};

use super::frequency;
use super::kinds::{cut, point_kind};
use super::own::{near, own_place};
use super::places::place;

/// How the guidance of an approach is written, the best first. The guide shows the first word and
/// the one for an airport without an approach ([`BY_SIGHT`]); the others and their order are
/// assumed.
const APPROACHES: [(ApproachGuidance, &str); 10] = [
    (ApproachGuidance::Ils, "ILS"),
    (ApproachGuidance::Lpv, "LPV"),
    (ApproachGuidance::LnavVnav, "L/VNAV"),
    (ApproachGuidance::LpPlusV, "LP+V"),
    (ApproachGuidance::Lp, "LP"),
    (ApproachGuidance::LnavPlusV, "LNAV+V"),
    (ApproachGuidance::Lnav, "LNAV"),
    (ApproachGuidance::Localizer, "LOC"),
    (ApproachGuidance::Vor, "VOR"),
    (ApproachGuidance::Ndb, "NDB"),
];
const BY_SIGHT: &str = "VFR";

/// The airports nearest to `here` that the crew wants to see, each with its best approach and its
/// longest runway. Those that the crew has made are among its `own` waypoints. Nobody knows their
/// runways, so no limit leaves them out; that is assumed.
pub(super) fn airports(
    here: LatLon,
    wanted: NearestAirports,
    own: &[NavPoint],
    db: &dyn NavDb,
) -> Vec<Place> {
    let airports = db.nearest_airports(here, &criteria(wanted), FOUND);
    let published = airports.iter().filter_map(|airport| {
        let point = &airport.point;
        let place = Place {
            listed: Listed::Landing {
                approach: cut(best_approach(&db.procedures(&point.ident))),
                runway_ft: longest_ft(airport),
            },
            ..place(point)?
        };
        Some((here.distance_nm(point.at), place))
    });
    let own = own
        .iter()
        .filter(|point| wanted.includes_own && point.is_airport());
    let own = near(here, own).filter_map(|(away_nm, point)| {
        let place = Place {
            listed: Listed::Landing {
                approach: cut(BY_SIGHT),
                runway_ft: None,
            },
            ..own_place(point, db)?
        };
        Some((away_nm, place))
    });
    let mut listed: Vec<(f64, Place)> = published.chain(own).collect();
    listed.sort_by(|(one, _), (other, _)| one.total_cmp(other));
    let listed = listed.into_iter().take(FOUND);
    listed.map(|(_, place)| place).collect()
}

/// The heliports nearest to `here` matching the surface/length filter.
pub(super) fn heliports(here: LatLon, wanted: NearestAirports, db: &dyn NavDb) -> Vec<Place> {
    let mut pads = criteria(wanted);
    pads.heliports = true;
    pads.runway_ft = 0.0;
    let found = db.nearest_airports(here, &pads, FOUND.saturating_mul(8));
    found
        .iter()
        .filter(|airport| airport.site == Site::Heliport)
        .filter_map(|airport| {
            let point = &airport.point;
            Some(Place {
                listed: Listed::Landing {
                    approach: cut(best_approach(&db.procedures(&point.ident))),
                    runway_ft: longest_ft(airport),
                },
                ..place(point)?
            })
        })
        .take(FOUND)
        .collect()
}

/// What the crew wants to see of the nearest airports, in the terms of the database. No setting
/// of the unit leaves private ones out (190-01004-03 Rev. P, sec. 15.4.3). That heliports are not
/// among them is assumed.
fn criteria(wanted: NearestAirports) -> AirportCriteria {
    AirportCriteria {
        surface: match wanted.surface {
            SurfaceLimit::Any => WantedSurface::Any,
            SurfaceLimit::Hard => WantedSurface::HardOnly,
            SurfaceLimit::HardOrSoft => WantedSurface::HardOrSoft,
            SurfaceLimit::Water => WantedSurface::WaterOnly,
        },
        runway_ft: f64::from(wanted.length_ft),
        private: true,
        heliports: false,
    }
}

fn best_approach(procedures: &[ProcedureHead]) -> &'static str {
    let offers = |guidance: ApproachGuidance| {
        let mut approaches = procedures
            .iter()
            .filter(|procedure| procedure.kind == ProcedureKind::Approach);
        approaches.any(|approach| approach.guidance == guidance)
    };
    let best = APPROACHES.iter().find(|(guidance, _)| offers(*guidance));
    best.map_or(BY_SIGHT, |(_, word)| word)
}

fn longest_ft(airport: &Airport) -> Option<f64> {
    let known = airport.runways.iter().map(|runway| runway.length_ft);
    known.reduce(f64::max).or(airport.point.longest_runway_ft)
}

/// The points of `kind` nearest to `here`.
pub(super) fn points(here: LatLon, kind: WaypointKind, db: &dyn NavDb) -> Vec<Place> {
    let around = db.nearest(point_kind(kind), here, FOUND);
    let near = around.iter().filter(|point| is_near(here, point));
    let listed = near.filter_map(|point| {
        let place = place(point)?;
        Some(Place {
            region: match regions::region(&point.region, point.at) {
                Some(region) => cut(region),
                None => place.region,
            },
            listed: point
                .khz
                .map_or(Listed::Nothing, |khz| sends(point.kind, khz)),
            ..place
        })
    });
    listed.collect()
}

/// A beacon is told as well, though no radio of the unit receives it.
fn sends(kind: PointKind, khz: u32) -> Listed {
    match (kind, frequency(Side::Nav, khz)) {
        (PointKind::Ndb, _) => Listed::Beacon(khz),
        (_, Some(frequency)) => Listed::Sends(frequency, Text::EMPTY),
        (_, None) => Listed::Nothing,
    }
}

/// The airports nearest to `here` with a frequency for speech on which their weather is read out.
/// Of several the first is taken; that is assumed.
pub(super) fn weather(here: LatLon, db: &dyn NavDb) -> Vec<Place> {
    let around = db.airports_within(here, NEAREST_NM);
    let listed = around.iter().filter_map(|point| {
        let (frequency, service) = broadcast(&db.airport(&point.ident)?)?;
        Some(Place {
            listed: Listed::Sends(frequency, service),
            ..place(point)?
        })
    });
    listed.take(FOUND).collect()
}

fn broadcast(airport: &Airport) -> Option<(Frequency, Text<8>)> {
    let mut services = airport.frequencies.iter();
    services.find_map(|given| {
        let heard = frequency(Side::Com, given.khz).filter(|_| given.is_automatic())?;
        Some((heard, cut(&given.service)))
    })
}

fn is_near(here: LatLon, point: &NavPoint) -> bool {
    here.distance_nm(point.at) <= NEAREST_NM
}
