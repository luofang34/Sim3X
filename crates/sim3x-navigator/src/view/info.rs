//! What stands on the pages with what is known of a waypoint (190-01004-03 Rev. P, sec. 7).

use sim3x_lines::{Direction, Latitude, Longitude, Miles};

use crate::frequency::Frequency;
use crate::info::{
    AirportKey, AirportWeather, Facts, InfoPage, RunwayFacts, Service, Subject, VrpEntry,
};
use crate::navigator::Navigator;
use crate::place::WrittenAngle;
use crate::plan::{Place, PointName, Waypoint, WaypointKind};
use crate::text::Text;
use crate::view::LINES_IN_VIEW;
use crate::view::airspace::AirspaceView;
use crate::view::angle::Angle;
use crate::view::direct::DirectView;
use crate::view::user::UserPointView;

/// A page with what is known of a waypoint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InfoView {
    /// The kinds of waypoints (fig. 7-1), of which [`InfoKey::ALL`](crate::InfoKey::ALL) are the
    /// keys.
    Menu,
    /// A waypoint.
    Point(PointView),
    /// A waypoint of the crew.
    User(UserPointView),
    /// An airport (fig. 7-5).
    Airport(AirportView),
    /// A runway (fig. 7-9).
    Runway(RunwayView),
    /// The list of runways.
    Runways(RunwaysView),
    /// The frequencies of an airport (fig. 7-11) or of an airspace.
    Services(ServicesView),
    /// One of them (fig. 7-12).
    Service(ServiceView),
    /// Visual reporting points near an airport (sec. 7.2.9, fig. 7-16).
    Vrps(VrpsView),
    /// Latest METAR and TAF reports for an airport.
    Weather(WeatherInfoView),
    /// Active NOTAMs for an airport.
    Notices(NoticesView),
    /// An airspace (fig. 12-19).
    Airspace(AirspaceView),
}

/// Weather observations and forecast for an airport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeatherInfoView {
    /// Airport identifier.
    pub airport: PointName,
    /// METAR and TAF text.
    pub weather: AirportWeather,
}

/// Active NOTAMs for an airport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoticesView {
    /// Airport identifier.
    pub airport: PointName,
    /// Visible NOTAM text rows.
    pub lines: [Option<Text<64>>; LINES_IN_VIEW],
}

impl InfoView {
    /// The title of the page with the kinds.
    pub const MENU: &str = "Waypoint Info";
    /// What stands on the key for the waypoint until one was chosen.
    pub const EMPTY: &str = DirectView::EMPTY;
}

/// A waypoint, and the way to it (fig. 7-4, 7-17, 7-18, 7-20 and 12-12).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointView {
    /// What is looked for.
    pub kind: WaypointKind,
    /// It, once one was chosen.
    pub chosen: Option<Waypoint>,
    /// Its name.
    pub name: Text<24>,
    /// How far it is.
    pub distance: Option<Miles>,
    /// The bearing to it.
    pub bearing: Option<Angle>,
    /// Where it lies, clockwise from the way the aircraft flies.
    pub ahead: Option<Direction>,
    /// Where it lies.
    pub position: Option<[WrittenAngle; 2]>,
    /// What it is exactly.
    pub what: Text<8>,
    /// Its city.
    pub city: Text<24>,
    /// The part of the world it is in.
    pub area: Text<16>,
    /// How far it is to be received, or what it marks.
    pub class: Text<16>,
    /// Magnetic variation there, degrees, east positive.
    pub variation_deg: Option<f64>,
    /// The frequency it sends on, kilohertz.
    pub khz: Option<u32>,
    /// The same, if a radio of the unit can be tuned to it: then it is a key.
    pub frequency: Option<Frequency>,
    /// The nearest range or airport.
    pub nearest: Option<BesideView>,
    /// The keys of an airport, and whether each leads anywhere.
    pub keys: [Option<(AirportKey, bool)>; AirportKey::ALL.len()],
}

/// What is nearest to a waypoint, seen from there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BesideView {
    /// Its identifier.
    pub ident: PointName,
    /// What it is.
    pub kind: WaypointKind,
    /// How far it is.
    pub distance: Option<Miles>,
    /// The bearing to it.
    pub bearing: Option<Angle>,
}

impl PointView {
    /// What stands over the nearest range or airport.
    pub const fn nearest_title(&self) -> &'static str {
        match self.kind {
            WaypointKind::Intersection => "Nearest VOR:",
            WaypointKind::Visual => "Nearest APT:",
            _ => "Nearest Airport",
        }
    }
}

/// More of an airport.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirportView {
    /// It.
    pub place: Place,
    /// Where it lies.
    pub position: [WrittenAngle; 2],
    /// Who may land there.
    pub what: Text<8>,
    /// Its city.
    pub city: Text<24>,
    /// The part of the world it is in.
    pub area: Text<16>,
    /// How high it lies, feet.
    pub elevation_ft: Option<f64>,
    /// The fuel that is sold there.
    pub fuel: Option<Text<16>>,
    /// How far its clocks are ahead of coordinated universal time, minutes.
    pub ahead_min: Option<i16>,
}

/// A runway of an airport.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RunwayView {
    /// The airport.
    pub airport: PointName,
    /// The runway.
    pub runway: RunwayFacts,
}

/// The runways of an airport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunwaysView {
    /// Those in view: the place in the whole list, the ends, and whether it is the one that was
    /// chosen.
    pub lines: [Option<(usize, [Text<4>; 2], bool)>; LINES_IN_VIEW],
}

impl RunwaysView {
    /// Its title.
    pub const TITLE: &str = "Select Runway";
}

/// The frequencies of an airport or of whoever controls an airspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServicesView {
    /// The identifier of the airport, or the name of the airspace.
    pub of: Text<24>,
    /// Those in view.
    pub lines: [Option<Service>; LINES_IN_VIEW],
}

/// A frequency of an airport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServiceView {
    /// It.
    pub service: Service,
}

/// Visual reporting points near an airport (sec. 7.2.9, fig. 7-16).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VrpsView {
    /// The airport identifier.
    pub airport: PointName,
    /// Those in view, nearest first.
    pub lines: [Option<VrpEntry>; LINES_IN_VIEW],
}

impl Navigator {
    /// What the databases do not tell any more leads back to the page of the airport or of the
    /// airspace.
    pub(super) fn info_view(&self, page: InfoPage) -> InfoView {
        let point = |kind, chosen| match kind {
            WaypointKind::User => InfoView::User(self.user_point_view(chosen)),
            _ => InfoView::Point(self.point_view(kind, chosen)),
        };
        let known = match page {
            InfoPage::Menu => Some(InfoView::Menu),
            InfoPage::Point(kind, chosen) => return point(kind, chosen),
            InfoPage::Airport(_) => self.airport_view().map(InfoView::Airport),
            InfoPage::Runway(airport, nth) => self.runway(nth).map(|runway| {
                InfoView::Runway(RunwayView {
                    airport: airport.ident,
                    runway: *runway,
                })
            }),
            InfoPage::Runways(_, chosen, scroll) => {
                let first = scroll.first(self.runway_count(), LINES_IN_VIEW);
                Some(InfoView::Runways(RunwaysView {
                    lines: core::array::from_fn(|line| {
                        let nth = first.saturating_add(line);
                        let runway = self.runway(nth)?;
                        Some((nth, runway.ends, nth == chosen))
                    }),
                }))
            }
            InfoPage::Services(of, scroll) => {
                let first = scroll.first(self.service_count(), LINES_IN_VIEW);
                Some(InfoView::Services(ServicesView {
                    of: match of {
                        Subject::Airport(airport) => {
                            Text::new(airport.ident.as_str()).unwrap_or(Text::EMPTY)
                        }
                        Subject::Airspace(sector) => sector.name,
                    },
                    lines: core::array::from_fn(|line| self.service(first.saturating_add(line))),
                }))
            }
            InfoPage::Service(_, nth) => {
                let service = self.service(nth);
                service.map(|service| InfoView::Service(ServiceView { service }))
            }
            InfoPage::Vrps(airport, scroll) => {
                let first = scroll.first(self.vrp_count(), LINES_IN_VIEW);
                Some(InfoView::Vrps(VrpsView {
                    airport: airport.ident,
                    lines: core::array::from_fn(|line| {
                        self.vrp(first.saturating_add(line)).copied()
                    }),
                }))
            }
            InfoPage::Weather(airport) => {
                let weather = self
                    .airport_facts()
                    .map_or_else(AirportWeather::default, |facts| facts.weather);
                Some(InfoView::Weather(WeatherInfoView {
                    airport: airport.ident,
                    weather,
                }))
            }
            InfoPage::Notices(airport, scroll) => {
                let first = scroll.first(self.notam_count(), LINES_IN_VIEW);
                let notams = self.airport_facts().map(|facts| &facts.notams);
                let mut iter = notams
                    .into_iter()
                    .flat_map(|list| list.iter().flatten().copied())
                    .skip(first);
                Some(InfoView::Notices(NoticesView {
                    airport: airport.ident,
                    lines: core::array::from_fn(|_| iter.next()),
                }))
            }
            InfoPage::Airspace(_) => None,
        };
        known.unwrap_or_else(|| match page.airspace() {
            Some(sector) => InfoView::Airspace(self.airspace_view(sector)),
            None => point(WaypointKind::Airport, page.waypoint()),
        })
    }

    fn point_view(&self, kind: WaypointKind, chosen: Option<Waypoint>) -> PointView {
        let facts = self.facts();
        let text = |of: fn(&Facts) -> Text<16>| facts.map_or(Text::EMPTY, of);
        let way = facts.map(|facts| &facts.place);
        PointView {
            kind,
            chosen,
            name: way.map_or(Text::EMPTY, |way| way.name),
            distance: way.and_then(|way| way.distance),
            bearing: way.and_then(|way| self.angle(way.bearing?)),
            ahead: way.and_then(|way| way.ahead),
            position: chosen.map(|chosen| self.written(chosen.latitude, chosen.longitude)),
            what: facts.map_or(Text::EMPTY, |facts| facts.what),
            city: facts.map_or(Text::EMPTY, |facts| facts.city),
            area: text(|facts| facts.area),
            class: text(|facts| facts.class),
            variation_deg: facts.map(|facts| facts.variation_deg),
            khz: facts.and_then(|facts| facts.khz),
            frequency: self.range_frequency(),
            nearest: facts.and_then(|facts| self.beside(facts)),
            keys: AirportKey::ALL.map(|key| {
                let is_airport = kind == WaypointKind::Airport && chosen.is_some();
                is_airport.then(|| (key, self.airport_key_works(key)))
            }),
        }
    }

    /// What is nearest to the waypoint, where the compass has another north than at the aircraft.
    fn beside(&self, facts: &Facts) -> Option<BesideView> {
        let nearest = facts.nearest?;
        let bearing = nearest.bearing;
        Some(BesideView {
            ident: nearest.waypoint.ident,
            kind: nearest.waypoint.kind,
            distance: nearest.distance,
            bearing: bearing.and_then(|bearing| self.angle_there(bearing, facts.variation_deg)),
        })
    }

    fn airport_view(&self) -> Option<AirportView> {
        let facts = self.facts()?;
        let airport = facts.airport.as_ref()?;
        let waypoint = &facts.place.waypoint;
        Some(AirportView {
            place: facts.place,
            position: self.written(waypoint.latitude, waypoint.longitude),
            what: facts.what,
            city: facts.city,
            area: facts.area,
            elevation_ft: airport.elevation_ft,
            fuel: airport.fuel,
            ahead_min: airport.ahead_min,
        })
    }

    /// Both parts of a place, in the format that is chosen.
    pub(super) fn written(&self, latitude: Latitude, longitude: Longitude) -> [WrittenAngle; 2] {
        let format = self.memory.settings.units.position;
        [
            WrittenAngle::latitude(latitude, format),
            WrittenAngle::longitude(longitude, format),
        ]
    }
}
