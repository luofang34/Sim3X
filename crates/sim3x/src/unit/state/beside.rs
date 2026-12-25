//! The map beside what a page or a window tells of a place. It has a range of its own: the
//! closest that shows what is told of, less or more the steps the pilot zooms.

use sim3x_avionics::Suite;
use sim3x_avionics::earth::{FEET_PER_NM, LatLon};
use sim3x_avionics::navdata::{Airport, NavPoint, PointKind};

use super::super::act::waypoint_tab::RUNWAYS;
use super::super::act::{Nearest, Page, Popup, Tabs};
use super::super::cache::Cache;
use super::super::popup;
use super::look::{BARS, RANGES_NM};
use super::{Sight, State};

/// Scale bars from the middle of the map to the nearer of its edges, less a margin.
const SHOWN: f64 = 1.8;
/// How far the map looks when there is no place to show, nautical miles.
const WITHOUT_PLACE_NM: f64 = 10.0;
/// The nearest it looks at what is no runway, nautical miles.
const CLOSEST_NM: f64 = 2.0;
/// The hours ahead in which an airspace is among the nearest.
const AIRSPACE_H: f64 = 1.0 / 6.0;

/// What such a map is about.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum About {
    /// The waypoint of the direct-to window.
    Direct(Option<String>),
    /// The runways of an airport.
    Runways(String),
    /// What is nearest.
    Nearest(Nearest),
}

/// How the pilot changed the range.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Beside {
    about: Option<About>,
    steps: i32,
}

impl Beside {
    /// The range of another place is not what the pilot chose for the last one.
    pub(super) fn follow(&mut self, about: Option<About>) {
        if about != self.about {
            *self = Self { about, steps: 0 };
        }
    }

    /// Its place in the list of ranges, where the closest that fits is at `fits`.
    fn range(&self, fits: usize) -> usize {
        let last = RANGES_NM.len() as i32 - 1;
        (fits as i32 - self.steps).clamp(0, last) as usize
    }
}

impl State {
    /// What the map beside the open page or window is about, where there is one.
    pub(super) fn beside(&self, suite: &Suite) -> Option<About> {
        match popup::with_map(self) {
            Some(Popup::Direct) => {
                let ident = self.offered(suite).map(|point| point.ident.clone());
                return Some(About::Direct(ident));
            }
            Some(_) => return None,
            None => {}
        }
        match self.page {
            _ if !self.split => None,
            Page::Nearest(nearest) => Some(About::Nearest(nearest)),
            Page::Waypoint if self.tab(Tabs::Waypoint) == RUNWAYS => {
                let airport = self
                    .subject(suite)
                    .filter(|point| point.kind == PointKind::Airport)?;
                Some(About::Runways(airport.ident.clone()))
            }
            _ => None,
        }
    }

    /// The waypoint the direct-to window offers: the one chosen, else the one being flown to.
    pub(crate) fn offered<'a>(&'a self, suite: &'a Suite) -> Option<&'a NavPoint> {
        let leg = self.flown(suite).leg.as_ref();
        self.direct.as_ref().or(leg.and_then(|leg| leg.to.point()))
    }

    /// Zooms the map beside the open page or window in, or out when negative.
    pub(crate) fn zoom_beside(&mut self, steps: i32, suite: &Suite, cache: &Cache) {
        let Some((_, fits)) = self.fitting(suite, cache) else {
            return;
        };
        self.beside.steps += steps;
        // A step past either end of the list would have to be taken back first.
        self.beside.steps = fits as i32 - self.beside.range(fits) as i32;
    }

    /// The middle of the map beside the open page or window, and the place in the list of
    /// ranges of the closest that shows what the map is about.
    fn fitting(&self, suite: &Suite, cache: &Cache) -> Option<(LatLon, usize)> {
        let here = suite.flight.last_fix.map(|fix| fix.at);
        let (centre, reach_nm) = match self.beside(suite)? {
            About::Direct(_) => {
                let place = self.offered(suite).map(|point| point.at);
                let (centre, reach_nm) = between(here, place)?;
                (centre, reach_nm.max(CLOSEST_NM))
            }
            About::Runways(ident) => around_runways(&cache.detail(&ident)?.airport)?,
            About::Nearest(nearest) => {
                let here = here?;
                let nm = nearest_nm(nearest, here, suite, cache);
                (here, nm.unwrap_or(WITHOUT_PLACE_NM).max(CLOSEST_NM))
            }
        };
        let fits = RANGES_NM.iter().position(|nm| nm * SHOWN >= reach_nm);
        Some((centre, fits.unwrap_or(RANGES_NM.len() - 1)))
    }

    /// What the map beside the open page or window looks at.
    pub(crate) fn sight_beside(&self, suite: &Suite, cache: &Cache) -> Option<Sight> {
        let (centre, fits) = self.fitting(suite, cache)?;
        let scale_nm = RANGES_NM.get(self.beside.range(fits)).copied()?;
        Some(Sight {
            centre,
            reach_nm: scale_nm * BARS,
            scale_nm,
        })
    }
}

/// The middle between the aircraft and a place, and how far either is from it.
fn between(here: Option<LatLon>, place: Option<LatLon>) -> Option<(LatLon, f64)> {
    match (here, place) {
        (Some(here), Some(place)) => {
            let half = here.distance_nm(place) / 2.0;
            Some((here.moved(here.course_deg(place), half), half))
        }
        (Some(at), None) | (None, Some(at)) => Some((at, WITHOUT_PLACE_NM)),
        (None, None) => None,
    }
}

/// The middle of the runways of an airport, and half the length of the longest.
fn around_runways(airport: &Airport) -> Option<(LatLon, f64)> {
    let ends = || airport.runways.iter().flat_map(|runway| &runway.ends);
    let longest = airport.runways.iter().map(|runway| runway.length_ft);
    let longest = longest.reduce(f64::max)?;
    let count = ends().count() as f64;
    let mean = |get: fn(LatLon) -> f64| ends().map(|end| get(end.threshold)).sum::<f64>() / count;
    let middle = LatLon::new(mean(|at| at.lat_deg), mean(|at| at.lon_deg));
    Some((middle, longest / FEET_PER_NM / 2.0))
}

/// How far away the nearest of a page is.
fn nearest_nm(nearest: Nearest, here: LatLon, suite: &Suite, cache: &Cache) -> Option<f64> {
    let first = |places: &mut dyn Iterator<Item = LatLon>| {
        let far = places.map(|at| here.distance_nm(at));
        far.reduce(f64::min)
    };
    match nearest {
        Nearest::Airport => first(&mut cache.airports.iter().map(|airport| airport.point.at)),
        Nearest::Weather => {
            let weather = suite.sensed.weather.as_ref()?;
            first(&mut weather.metars.iter().map(|metar| metar.at))
        }
        Nearest::User => first(&mut suite.fms.user_points.iter().map(|point| point.at)),
        Nearest::Airspace => {
            let speed_kt = suite.flight.last_fix.map(|fix| fix.ground_speed_kt)?;
            Some(speed_kt * AIRSPACE_H)
        }
        _ => first(&mut cache.nearest.iter().map(|point| point.at)),
    }
}
