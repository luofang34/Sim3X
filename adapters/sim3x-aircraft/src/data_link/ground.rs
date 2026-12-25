//! The ground stations of the data link.
//!
//! Where the real stations stand is not published. Here one stands at a towered airport in
//! every so many miles, which is about as many as there are.

use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{NavDb, PointKind};
use sim3x_avionics::sensed::GroundStation;

use super::chance::{chance, number};
use crate::horizon::{Mast, Outlook};

/// No two stations are nearer to each other than this, nautical miles.
const APART_NM: f64 = 40.0;
/// Airports looked through for them.
const AIRPORTS: usize = 400;
/// The weakest signal that is heard.
const WEAKEST: f64 = 0.05;

/// The stations about the aircraft.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Ground {
    outlook: Outlook,
    masts: Vec<Mast>,
}

impl Ground {
    /// Looks for the stations about `at`, when it is time to.
    pub(crate) fn look(&mut self, at: LatLon, now_s: f64, db: &dyn NavDb) {
        if self.outlook.is_due(at, now_s) {
            self.masts = masts(at, db);
        }
    }

    /// The stations heard at `at` and `altitude_ft` above the sea, the strongest first; none
    /// when the database has no towered airport anywhere near, and so does not tell where
    /// any may be.
    pub(crate) fn heard(&self, (at, altitude_ft): (LatLon, f64)) -> Option<Vec<GroundStation>> {
        if self.masts.is_empty() {
            return None;
        }
        let stations = self
            .masts
            .iter()
            .map(|mast| (mast.at, mast.nearness(at, altitude_ft)));
        let mut heard: Vec<_> = stations.filter(|(_, signal)| *signal >= WEAKEST).collect();
        heard.sort_by(|(_, one), (_, other)| other.total_cmp(one));
        let stations = heard.into_iter().map(|(at, signal)| GroundStation {
            at,
            signal: signal as f32,
        });
        Some(stations.collect())
    }
}

/// The towered airports with a station: of those near each other, the one chance picks.
fn masts(at: LatLon, db: &dyn NavDb) -> Vec<Mast> {
    let airports = db.nearest(PointKind::Airport, at, AIRPORTS);
    let mut towered: Vec<_> = airports
        .into_iter()
        .filter(|airport| airport.towered)
        .map(|airport| (chance(&[number(&airport.ident)]), airport))
        .collect();
    towered.sort_by(|(one, _), (other, _)| one.total_cmp(other));
    let mut masts: Vec<Mast> = Vec::new();
    for (_, airport) in towered {
        if masts
            .iter()
            .all(|mast| mast.at.distance_nm(airport.at) >= APART_NM)
        {
            masts.push(Mast {
                at: airport.at,
                elevation_ft: airport.elevation_ft.unwrap_or(0.0),
            });
        }
    }
    masts
}
