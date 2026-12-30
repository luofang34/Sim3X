//! What the databases tell the navigator of the waypoint whose page it shows.

#[cfg(test)]
mod tests;

use alloc::vec::Vec;

use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{
    Airport, AirportCriteria, AirportFrequency, COMMON_TRAFFIC, NavDb, NavPoint, NavaidKind,
    NavaidMark, PointKind, Runway, RunwayLights, StationClass, Traffic as Turns, Usage,
};
use sim3x_avionics::regions;
use sim3x_avionics::sensed::Weather;
use sim3x_avionics::suite::fms::Fms;
use sim3x_navigator::{
    AirportFacts, AirportWeather, Facts, Lights, NOTAMS, Navigator, Place, RunwayFacts, Service,
    Side, Text, Traffic, UserFacts, VRPS, VrpEntry, Waypoint, WaypointKind,
};

use super::kinds::{cut, notes};
use super::own::{own_place, reference};
use super::places::{bare, find, place, seen_from};
use super::{Here, Stations, frequency};

/// Half a side of the square in which the mark of a range is looked for, degrees.
const AROUND_DEG: f64 = 0.01;
/// More marks than ever stand in that square.
const MARKS: usize = 20;

impl Stations {
    /// All that `db` has of the waypoint that `unit` [asks about](Navigator::asks_about), whose
    /// plan and the waypoints of the crew `fms` has, at `utc_s`, seconds since the beginning of
    /// 1970.
    pub(crate) fn facts(
        &mut self,
        unit: &Navigator,
        fms: &Fms,
        weather: Option<&Weather>,
        utc_s: Option<f64>,
        db: &dyn NavDb,
    ) -> Option<Facts> {
        let Some(asked) = unit.asks_about() else {
            self.facts = None;
            return None;
        };
        self.follow_own(&fms.user_points);
        let known = self.facts.filter(|(of, _)| *of == asked);
        let (_, mut facts) = known.unwrap_or_else(|| (asked, facts(asked, fms, utc_s, db)));
        if let Some(airport) = facts.airport.as_mut() {
            (airport.weather, airport.notams) = reports(asked.ident.as_str(), weather);
        }
        self.facts = Some((asked, facts));
        Some(Facts {
            place: seen_from(Here::of(unit), facts.place),
            ..facts
        })
    }
}

/// They without the way to the waypoint.
fn facts(asked: Waypoint, fms: &Fms, utc_s: Option<f64>, db: &dyn NavDb) -> Facts {
    let at = LatLon::new(asked.latitude.get(), asked.longitude.get());
    let nothing = Facts {
        place: bare(asked),
        what: Text::EMPTY,
        city: Text::EMPTY,
        area: Text::EMPTY,
        variation_deg: db.variation_deg(at),
        class: Text::EMPTY,
        khz: None,
        nearest: nearest(asked.kind, at, db),
        airport: None,
        user: None,
    };
    if asked.kind == WaypointKind::User
        && let Some(facts) = of_own(asked, &fms.user_points, nothing, db)
    {
        return facts;
    }
    let Some(point) = find(asked, &fms.navigator.flown.plan, fms, db) else {
        return nothing;
    };
    let airport = match point.kind {
        PointKind::Airport => db.airport(&point.ident),
        _ => None,
    };
    let station = match point.kind {
        PointKind::Vor | PointKind::Ndb => db.station(&point),
        _ => None,
    };
    let of_airport = airport.as_ref().map(|airport| cut(&airport.city));
    let city = of_airport.or_else(|| station.as_ref().map(|station| cut(&station.city)));
    let city = city.unwrap_or(Text::EMPTY);
    let class = station.and_then(|station| station.class);
    Facts {
        place: Place {
            name: cut(&point.name),
            region: cut(&point.region),
            ..nothing.place
        },
        what: match &airport {
            Some(airport) => cut(usage(airport.usage)),
            None => cut(sends(&point, db)),
        },
        // Without a city no line but this one tells the country.
        area: match regions::region(&point.region, at) {
            Some(region) => cut(region),
            None if city.is_empty() => cut(&point.region),
            None => Text::EMPTY,
        },
        city,
        class: cut(class.map_or("", reaches)),
        khz: point.khz,
        airport: airport.map(|airport| of(&airport, utc_s, db)),
        ..nothing
    }
}

/// What is known of the waypoint of the crew that is called as the one that is `asked` about. It is
/// known by its name, since the crew can have moved it.
fn of_own(asked: Waypoint, own: &[NavPoint], nothing: Facts, db: &dyn NavDb) -> Option<Facts> {
    let point = own.iter().find(|point| cut(&point.ident) == asked.ident)?;
    Some(Facts {
        place: own_place(point, db)?,
        nearest: None,
        user: Some(UserFacts {
            is_airport: point.is_airport(),
            elevation_ft: point.elevation_ft,
            reference: reference(point.at, db),
        }),
        ..nothing
    })
}

/// The range nearest to an intersection, and the airport nearest to anything else that is none
/// (190-01004-03 Rev. P, sec. 7.3 to 7.6), with the way there. That any airport with a runway
/// counts is assumed.
fn nearest(kind: WaypointKind, at: LatLon, db: &dyn NavDb) -> Option<Place> {
    let found: Vec<NavPoint> = match kind {
        WaypointKind::Airport => return None,
        WaypointKind::Intersection => db.nearest(PointKind::Vor, at, 1),
        _ => {
            let any = AirportCriteria {
                private: true,
                ..AirportCriteria::default()
            };
            let airports = db.nearest_airports(at, &any, 1);
            airports.into_iter().map(|airport| airport.point).collect()
        }
    };
    let there = Here {
        at,
        track_deg: None,
    };
    Some(seen_from(Some(there), place(found.first()?)?))
}

const fn usage(usage: Usage) -> &'static str {
    match usage {
        Usage::Public => "Public",
        Usage::Private => "Private",
        Usage::Military => "Military",
        Usage::Unknown => "",
    }
}

/// What a range sends (fig. 7-18 and 12-9). The words of the figures for two of them, and words
/// like them for the others.
fn sends(point: &NavPoint, db: &dyn NavDb) -> &'static str {
    if point.kind != PointKind::Vor {
        return "";
    }
    let corner = |by_deg: f64| LatLon::new(point.at.lat_deg + by_deg, point.at.lon_deg + by_deg);
    let marks = db.navaid_marks([corner(-AROUND_DEG), corner(AROUND_DEG)], MARKS);
    let of_it =
        |mark: &&NavaidMark| mark.point.ident == point.ident && mark.point.kind == point.kind;
    match marks.iter().find(of_it).map(|mark| mark.kind) {
        Some(NavaidKind::Vortac) => "VORTAC",
        Some(NavaidKind::VorDme) => "VOR-DME",
        Some(NavaidKind::Tacan) => "TACAN",
        Some(NavaidKind::Dme) => "DME",
        _ => "VOR",
    }
}

/// How far a range is to be received, or what a beacon marks (fig. 7-18 and 7-20). The words for
/// the lower ranges are assumed, and that nothing stands there for a beacon on the way.
const fn reaches(class: StationClass) -> &'static str {
    match class {
        StationClass::High => "High Altitude",
        StationClass::Low => "Low Altitude",
        StationClass::Terminal => "Terminal",
        StationClass::Locator => "Compass Locator",
        StationClass::Medium | StationClass::Homing | StationClass::Powerful => "",
    }
}

fn of(airport: &Airport, utc_s: Option<f64>, db: &dyn NavDb) -> AirportFacts {
    let mut runways = airport.runways.iter().map(runway);
    let mut services = airport.frequencies.iter().filter_map(service);
    let near = db.nearest(PointKind::VisualPoint, airport.point.at, VRPS);
    let mut vrps = near.iter().filter_map(|point| {
        let found = place(point)?;
        Some(VrpEntry {
            waypoint: found.waypoint,
            name: found.name,
        })
    });
    AirportFacts {
        elevation_ft: airport.point.elevation_ft,
        fuel: fuel(airport),
        ahead_min: airport.time_zone.map(|zone| {
            let known = utc_s.map(|utc_s| zone.offset_min(utc_s));
            known.unwrap_or(zone.standard_min)
        }),
        runways: core::array::from_fn(|_| runways.next()),
        services: core::array::from_fn(|_| services.next()),
        vrps: core::array::from_fn(|_| vrps.next()),
        weather: AirportWeather::default(),
        notams: [None; NOTAMS],
    }
}

/// Extracts latest METAR, TAF, and NOTAM text for `ident` from live weather reports.
fn reports(ident: &str, weather: Option<&Weather>) -> (AirportWeather, [Option<Text<64>>; NOTAMS]) {
    let Some(weather) = weather else {
        return (AirportWeather::default(), [None; NOTAMS]);
    };
    let metar = weather
        .metars
        .iter()
        .find(|report| report.ident.eq_ignore_ascii_case(ident))
        .map(|report| clean_text(&report.text));
    let forecast = weather
        .forecasts
        .iter()
        .find(|report| report.ident.eq_ignore_ascii_case(ident))
        .map(|report| clean_text(&report.text));
    let mut notam_iter = weather
        .notams
        .iter()
        .filter(|note| note.ident.eq_ignore_ascii_case(ident))
        .map(|note| clean_text(&note.text));
    let notams = core::array::from_fn(|_| notam_iter.next());
    (AirportWeather { metar, forecast }, notams)
}

fn clean_text(raw: &str) -> Text<64> {
    let mut buf = [b' '; 64];
    let mut len = 0_usize;
    for byte in raw.bytes() {
        if len >= buf.len() {
            break;
        }
        let cleaned = if byte == b' ' || byte.is_ascii_graphic() {
            byte
        } else {
            b' '
        };
        if let Some(slot) = buf.get_mut(len) {
            *slot = cleaned;
            len = len.wrapping_add(1);
        }
    }
    let slice = buf.get(..len).unwrap_or_default();
    core::str::from_utf8(slice)
        .ok()
        .and_then(|s| Text::new(s.trim()).ok())
        .unwrap_or(Text::EMPTY)
}

/// A frequency that a radio of the unit can be tuned to.
pub(super) fn service(given: &AirportFrequency) -> Option<Service> {
    let com = frequency(Side::Com, given.khz);
    Some(Service {
        name: cut(&given.service),
        frequency: com.or_else(|| frequency(Side::Nav, given.khz))?,
        is_common: given.is_common(),
        // What the sign for the common frequency says is not said again (fig. 7-11).
        details: notes(given.notes.iter().filter(|note| *note != COMMON_TRAFFIC)),
    })
}

/// The kinds of fuel as in fig. 7-5. The words where the database has no kinds are assumed.
fn fuel(airport: &Airport) -> Option<Text<16>> {
    if airport.fuels.is_empty() {
        let is_sold = airport.fuel?;
        return Some(cut(if is_sold { "Available" } else { "None" }));
    }
    let names: Vec<&str> = airport
        .fuels
        .iter()
        .map(|fuel| short(fuel.name()))
        .collect();
    Some(cut(&names.join("/")))
}

/// The first word of a name.
fn short(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

fn runway(runway: &Runway) -> RunwayFacts {
    let [first, second] = &runway.ends;
    let ends = [first, second];
    RunwayFacts {
        ends: ends.map(|end| cut(&end.ident)),
        size_ft: [runway.length_ft, runway.width_ft],
        surface: cut(runway.surface.word()),
        traffic: ends.map(|end| {
            end.traffic.map(|turns| match turns {
                Turns::Left => Traffic::Left,
                Turns::Right => Traffic::Right,
            })
        }),
        lights: match runway.lights {
            RunwayLights::Unknown => Lights::Unknown,
            RunwayLights::None => Lights::None,
            RunwayLights::PartTime => Lights::PartTime,
            RunwayLights::FullTime => Lights::FullTime,
            RunwayLights::Piloted(khz) => {
                let com = frequency(Side::Com, khz);
                com.map_or(Lights::Unknown, Lights::Piloted)
            }
        },
    }
}
