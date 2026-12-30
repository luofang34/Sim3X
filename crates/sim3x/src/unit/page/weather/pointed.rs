//! What the weather is at the place on a map that is being looked at.

use sim_glass::{MapProjection, Point};

use sim3x_avionics::earth::{LatLon, wrap_360};
use sim3x_avionics::navdata::{NavDb, PointKind, surrounds};
use sim3x_avionics::sensed::{Advisory, AdvisoryKind, Metar, PilotReport, Weather};

use super::super::super::View;
use super::super::super::act::waypoint_tab::WEATHER;
use super::super::super::act::{Act, HazardWindow, PointFor, Popup, Tabs, WeatherChoice};
use super::super::super::fields;
use super::super::super::style::compass;
use super::super::layers;
use super::choice;
use super::product::Product;
use super::sky;

/// How far from the pointer a symbol still counts as touched, pixels.
const REACH_PX: f32 = 20.0;
/// The same of a station of the winds aloft, whose barb is large.
const STATION_PX: f32 = 34.0;

/// A report of the weather.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Report<'a> {
    /// Of an airport.
    Airport(&'a Metar),
    /// Of a pilot.
    Pilot(&'a PilotReport),
}

/// Something of the weather.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Pointed<'a> {
    /// What it belongs to.
    pub(crate) kind: &'static str,
    /// What it is.
    pub(crate) name: String,
    /// All that is known of it.
    pub(crate) text: String,
    /// Where it is, when it is at one place.
    pub(crate) at: Option<LatLon>,
    /// Where its sign stands on the screen, when it has one.
    pub(crate) sign: Option<Point>,
    /// The area it covers.
    pub(crate) area: Option<&'a Advisory>,
    /// The report it is.
    report: Option<Report<'a>>,
}

impl<'a> Pointed<'a> {
    /// The report it is, if it is one.
    pub(crate) const fn report(&self) -> Option<Report<'a>> {
        self.report
    }
}

impl Pointed<'_> {
    fn new(name: String, text: String, at: Option<LatLon>) -> Self {
        Self {
            kind: "Weather Info",
            name,
            text,
            at,
            sign: None,
            area: None,
            report: None,
        }
    }

    /// Shows everything there is to it: an airport's report and forecast on its page, the
    /// others in a window.
    pub(crate) fn open(&self, db: &dyn NavDb) -> Act {
        let airport = self.report.and_then(|report| match report {
            Report::Airport(metar) => Some(metar),
            Report::Pilot(_) => None,
        });
        let named = airport.and_then(|metar| {
            let near = db.nearest(PointKind::Airport, metar.at, 1);
            near.into_iter().find(|point| *point.ident == *metar.ident)
        });
        if let Some(airport) = named {
            return Act::All(vec![
                Act::Tab(Tabs::Waypoint, WEATHER),
                Act::Take(PointFor::Look, Box::new(airport)),
            ]);
        }
        Act::Open(Popup::Hazard(HazardWindow::Told {
            title: self.name.clone(),
            text: self.text.clone(),
        }))
    }
}

/// Every part of the weather `products` show at `at`.
pub(crate) fn pointed<'a>(
    view: &View<'a>,
    map: &MapProjection,
    at: LatLon,
    products: &[Product],
) -> Vec<Pointed<'a>> {
    let Some(weather) = &view.suite.sensed.weather else {
        return Vec::new();
    };
    let pointer = map.project(at.lat_deg, at.lon_deg);
    let place = |at: LatLon| map.project(at.lat_deg, at.lon_deg);
    let off = |p: Point| (p.x - pointer.x).hypot(p.y - pointer.y);
    let near = |at: LatLon, reach: f32| off(place(at)) < reach;
    let mut found = Vec::new();
    for product in products {
        match product {
            Product::Metars => {
                // The flag stands beside its airport, and either leads to the report.
                let flags = weather.metars.iter().map(|metar| {
                    let airport = place(metar.at);
                    (metar, airport, layers::report_place(map, metar.at))
                });
                let touched = |[airport, flag]: [Point; 2]| off(airport).min(off(flag)) < REACH_PX;
                let mut touched: Vec<_> = flags.filter(|(_, a, f)| touched([*a, *f])).collect();
                touched.sort_by(|(.., a), (.., b)| off(*a).total_cmp(&off(*b)));
                found.extend(touched.into_iter().map(|(metar, _, flag)| Pointed {
                    report: Some(Report::Airport(metar)),
                    sign: Some(flag),
                    ..Pointed::new(
                        format!("{} METAR", metar.ident),
                        metar.text.clone(),
                        Some(metar.at),
                    )
                }));
            }
            Product::PilotReports => {
                let reports = weather.pilot_reports.iter();
                let reports = reports.filter(|r| near(r.at, REACH_PX));
                found.extend(reports.map(|report| Pointed {
                    report: Some(Report::Pilot(report)),
                    ..Pointed::new("PIREP".to_owned(), report.text.clone(), Some(report.at))
                }));
            }
            Product::Lightning => {
                let strikes = weather.lightning.of.iter();
                found.extend(strikes.filter(|s| near(**s, REACH_PX)).take(1).map(|at| {
                    let text = "Lightning strike within the last 7 minutes".to_owned();
                    Pointed::new("Lightning".to_owned(), text, Some(*at))
                }));
            }
            _ => found.extend(value(view, weather, at, *product)),
        }
    }
    if matches!(products, [Product::Winds | Product::Temperatures]) {
        found.extend(aloft(view, weather, products, |at| near(at, STATION_PX)));
    }
    // Nothing lies within a line.
    let over = weather.advisories.iter().filter(|a| !a.kind.is_line());
    let over = over.filter(|a| sky::is_wanted(view, products, a) && surrounds(&a.outline, at));
    found.extend(over.map(|advisory| Pointed {
        kind: match advisory.kind {
            AdvisoryKind::FlightRestriction { .. } => "Airspace Info",
            _ => "Weather Info",
        },
        area: Some(advisory),
        ..Pointed::new(advisory_name(advisory.kind), advisory.text.clone(), None)
    }));
    found
}

fn advisory_name(kind: AdvisoryKind) -> String {
    match kind {
        AdvisoryKind::Sigmet => "SIGMET",
        AdvisoryKind::Airmet(_) => "G-AIRMET",
        AdvisoryKind::CentreAdvisory => "Center WX ADV",
        AdvisoryKind::FlightRestriction { .. } => "TFR",
    }
    .to_owned()
}

/// The names of the severities, as the forecasts number them.
const TURBULENCE: [&str; 6] = ["", "", "Light", "Moderate", "Severe", "Extreme"];
const ICE: [&str; 6] = ["", "Trace", "Light", "Moderate", "Heavy", "Heavy"];

/// What a picture that colours the ground says of a place.
fn value<'a>(
    view: &View<'_>,
    weather: &Weather,
    at: LatLon,
    product: Product,
) -> Option<Pointed<'a>> {
    let severity = |names: [&'static str; 6], level: Option<u8>| {
        let name = names.get(usize::from(level?)).copied();
        name.filter(|name| !name.is_empty())
    };
    let name = match product {
        Product::CloudTops => {
            let top = layers::top_ft(weather.cloud_tops.as_ref()?.at(at)?)?;
            format!("{} kft Top", top / 1_000.0)
        }
        Product::Turbulence => {
            let level = sky::turbulence(view, weather)?.severity.at(at);
            format!("{} Turbulence", severity(TURBULENCE, level)?)
        }
        Product::Icing => {
            let level = sky::ice(view, weather)?.severity.at(at);
            format!("{} Icing Potential", severity(ICE, level)?)
        }
        _ => return None,
    };
    Some(Pointed::new(name.clone(), name, None))
}

/// The wind or the temperature at the station that is touched.
fn aloft<'a>(
    view: &View<'_>,
    weather: &Weather,
    products: &[Product],
    near: impl Fn(LatLon) -> bool,
) -> Option<Pointed<'a>> {
    let winds = products.contains(&Product::Winds);
    let choice = if winds {
        WeatherChoice::Winds
    } else {
        WeatherChoice::Temperatures
    };
    let at_ft = choice::aloft_ft(view, choice);
    let station = weather.aloft.of.iter().find(|station| near(station.at))?;
    let level = station.levels.iter().find(|l| l.altitude_ft == at_ft)?;
    let name = if winds {
        let from = wrap_360(level.from_deg - view.suite.flight.variation_deg);
        format!("{}° {:.0}KT", compass(from), level.speed_kt)
    } else {
        let shown = fields::temperature(view.suite, Some(level.temperature_c));
        format!("{}{}", shown.text, shown.unit)
    };
    Some(Pointed::new(name.clone(), name, Some(station.at)))
}
