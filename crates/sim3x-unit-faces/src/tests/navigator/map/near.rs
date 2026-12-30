//! What lies around on the map (sec. 8.1.2.2 to 8.1.2.4, fig. 8-1).

use avionics_base::navdata::{
    AirportMark, AirspaceClass, AirwayLevel, NavaidKind, NavaidMark, RunwayEnd, Site, Surface,
    Usage,
};
use sim_glass::Rgba8;
use sim3x_chart::airspace::Airspace;
use sim3x_chart::airways::Airway;
use sim3x_chart::points::Points;
use sim3x_lines::Height;
use sim3x_navigator::MapThing;

use super::super::super::ink::{Word, common};
use super::*;
use crate::{Chosen, Nearby};

/// Waypoints of each kind by their courses and distances from the bench.
const AIRPORTS: [(&str, [f64; 2]); 2] = [("KUAO", [40.0, 8.0]), ("7S5", [285.0, 7.0])];
const NAVAIDS: [(&str, NavaidKind, [f64; 2]); 2] = [
    ("UBG", NavaidKind::VorDme, [120.0, 9.0]),
    ("LSO", NavaidKind::Ndb, [250.0, 9.0]),
];
const FIX: (&str, [f64; 2]) = ("ARTTY", [80.0, 13.0]);
const OWN: (&str, [f64; 2]) = ("CAMP", [310.0, 14.0]);
/// Airspaces by their radius, their floor and their ceiling, in which the bench is in the middle.
const SPACES: [(AirspaceClass, f64, [f64; 2]); 2] = [
    (AirspaceClass::B, 11.0, [4_000.0, 10_000.0]),
    (AirspaceClass::D, 4.2, [0.0, 2_700.0]),
];
const GRAY: Rgba8 = Rgba8::rgb(150, 154, 158);

fn point(ident: &str, kind: PointKind, [course_deg, nm]: [f64; 2]) -> NavPoint {
    NavPoint::new(Ident::new(ident).unwrap(), kind, HERE.moved(course_deg, nm))
}

/// Things round the bench.
pub(in super::super) struct Marks {
    airports: Vec<AirportMark>,
    navaids: Vec<NavaidMark>,
    fixes: Vec<NavPoint>,
    stored: Vec<NavPoint>,
    outlines: Vec<Vec<LatLon>>,
    grounds: Vec<grounds::Piece>,
}

impl Marks {
    pub(in super::super) fn new() -> Self {
        let airports = AIRPORTS.map(|(ident, at)| AirportMark {
            point: point(ident, PointKind::Airport, at),
            site: Site::Land,
            surface: Surface::Hard,
            serviced: true,
            usage: Usage::Public,
            instrument: Some(true),
        });
        let navaids = NAVAIDS.map(|(ident, kind, at)| {
            let is_beacon = kind == NavaidKind::Ndb;
            let of = if is_beacon {
                PointKind::Ndb
            } else {
                PointKind::Vor
            };
            NavaidMark {
                point: point(ident, of, at),
                kind,
            }
        });
        let circle = |nm: f64| {
            let corners = (0..36).map(|step| HERE.moved(f64::from(step) * 10.0, nm));
            corners.collect()
        };
        Self {
            airports: airports.to_vec(),
            navaids: navaids.to_vec(),
            fixes: vec![point(FIX.0, PointKind::Fix, FIX.1)],
            stored: vec![point(OWN.0, PointKind::User, OWN.1)],
            outlines: SPACES.map(|(_, nm, _)| circle(nm)).to_vec(),
            grounds: grounds::pieces(),
        }
    }

    /// The area at which the pointer is, if that `thing` is one.
    pub(in super::super) fn chosen(&self, thing: Option<MapThing>) -> Option<Chosen<'_>> {
        match thing? {
            MapThing::Waypoint(_) => None,
            MapThing::Airspace(_) => {
                let (class, _, [floor_ft, ceiling_ft]) = SPACES[0];
                Some(Chosen::Airspace(Airspace {
                    class,
                    floor_ft,
                    ceiling_ft,
                    outline: self.outlines.first()?,
                }))
            }
            MapThing::HotSpot(_) => Some(Chosen::HotSpot {
                outlines: grounds::hot_spot(&self.grounds),
                note: grounds::NOTE,
            }),
        }
    }

    /// They, or nothing, with the `ground` of the airport or without it.
    pub(in super::super) fn lent(&self, is_there: bool, ground: bool) -> Nearby<'_> {
        if !is_there {
            return Nearby::default();
        }
        let spaces = SPACES.iter().zip(&self.outlines);
        let spaces = spaces.map(|((class, _, [floor_ft, ceiling_ft]), outline)| Airspace {
            class: *class,
            floor_ft: *floor_ft,
            ceiling_ft: *ceiling_ft,
            outline,
        });
        let across = |route, level, from: [f64; 2], to: [f64; 2]| Airway {
            route,
            level,
            ends: [from, to].map(|[course_deg, nm]| HERE.moved(course_deg, nm)),
        };
        Nearby {
            points: Points {
                airports: &self.airports,
                navaids: &self.navaids,
                fixes: &self.fixes,
                stored: &self.stored,
            },
            main_course: &|_| Some(170.0),
            extended: vec![RunwayEnd {
                ident: "31",
                threshold: HERE.moved(180.0, 1.5),
                course_deg: 315.0,
                elevation_ft: 214.0,
                displaced_ft: 0.0,
                traffic: None,
            }],
            runways: ground.then(grounds::runway).into_iter().collect(),
            grounds: grounds::parts(&self.grounds).filter(|_| ground).collect(),
            airspaces: spaces.collect(),
            airways: vec![
                across("V495", AirwayLevel::Low, [200.0, 30.0], [60.0, 30.0]),
                across("J1", AirwayLevel::High, [150.0, 30.0], [340.0, 30.0]),
            ],
            ..Nearby::default()
        }
    }
}

/// The map with these things round it, set up with this `change`.
pub(super) fn surrounded(change: impl FnOnce(&mut MapSetup)) -> Bench {
    let mut bench = mapping_with(change);
    bench.has_near = true;
    bench
}

/// The lines on the map that are round about its middle and so many pixels wide.
fn circles(page: &Ink, radius: f32) -> Vec<&Shape> {
    let middle = on_screen(MAP).centre();
    let is_one = |line: &&Shape| {
        let at = line.over.centre();
        (line.over.w - 2.0 * radius).abs() < 4.0
            && (line.over.h - 2.0 * radius).abs() < 4.0
            && (at.x - middle.x).hypot(at.y - middle.y) < 2.0
    };
    page.strokes.iter().filter(is_one).collect()
}

#[test]
fn each_waypoint_stands_where_the_ground_has_it() {
    let frame = picture(&surrounded(|_| {}));
    let (_, map) = ground(&frame);
    let page = Ink::of(&frame);
    let navaids = NAVAIDS.map(|(ident, _, at)| (ident, at));
    for (ident, [course_deg, nm]) in [&AIRPORTS[..], &navaids[..], &[FIX, OWN]].concat() {
        let at = HERE.moved(course_deg, nm);
        let at = map.project(at.lat_deg, at.lon_deg);
        let name = page.word(ident).over.centre();
        assert!(is_near(name.x.into(), at.x.into()), "{ident}");
        assert!((0.0..40.0).contains(&(at.y - name.y)), "{ident}");
    }
    let bare = ink(&mapping());
    for (ident, _) in AIRPORTS {
        assert!(!bare.says(ident), "{ident}");
    }
}

/// Table 8-1: an airspace covers the waypoints, these cover the airways, and the plan all of them.
#[test]
fn what_matters_more_lies_over_what_matters_less() {
    let page = ink(&surrounded(|_| {}));
    let airways = page.word("V495").nth.max(page.word("J1").nth);
    let waypoints = AIRPORTS.map(|(ident, _)| page.word(ident).nth);
    assert!(waypoints.iter().all(|nth| airways < *nth), "{waypoints:?}");
    let radius = 11.0 / 5.0 * 46.0;
    let spaces = circles(&page, radius);
    let space = spaces.last().unwrap().nth;
    assert!(waypoints.iter().all(|nth| *nth < space), "{waypoints:?}");
    let plan = WAY.map(|(ident, ..)| page.word(ident).nth);
    assert!(plan.iter().all(|nth| space < *nth), "{plan:?}");
}

/// Sec. 8.1.2.4 and fig. 8-29.
#[test]
fn an_airspace_far_above_or_below_is_gray_unless_the_crew_wants_it_plain() {
    let radius = 11.0 / 5.0 * 46.0;
    let colour = |height_ft: f64, is_smart: bool| {
        let mut bench = surrounded(|setup| setup.airspace.is_smart = is_smart);
        let report = bench.inputs.satellites.report.as_mut().unwrap();
        report.height = Height::new(height_ft).ok();
        bench.wait(0.25);
        let page = ink(&bench);
        circles(&page, radius).last().unwrap().colour
    };
    let near = colour(5_480.0, true);
    assert_ne!(near, GRAY);
    assert_eq!(colour(2_000.0, true), GRAY);
    assert_eq!(colour(2_000.0, false), near);
    assert_eq!(colour(12_500.0, true), GRAY);
    assert_eq!(colour(11_900.0, true), near);
}

/// In hundreds of feet, the ceiling over the floor; that of a class D in brackets.
#[test]
fn the_limits_of_the_airspaces_stand_in_them_if_the_crew_wants_them() {
    let limits = |change: fn(&mut MapSetup)| {
        // Farther out the small one has no room for them.
        let page = ink(&zoomed(surrounded(change), Zoom::In, 2));
        ["100", "40", "27"].map(|limit| page.says(limit))
    };
    assert_eq!(limits(|_| {}), [true; 3]);
    assert_eq!(limits(|setup| setup.airspace.labels = None), [false; 3]);
}

/// Names that have a choice of places stand beside what the unit letters over the map, however near
/// they come to it.
#[test]
fn limits_and_airways_are_named_beside_what_stands_over_the_map() {
    let mut found = 0;
    for (way, times) in [(Zoom::Out, 1), (Zoom::In, 0), (Zoom::In, 1), (Zoom::In, 2)] {
        let page = ink(&zoomed(surrounded(|_| {}), way, times));
        let names = ["100", "40", "27", "V495", "J1"];
        let has_choice = |word: &&Word| names.contains(&word.text.as_str());
        for name in page.words.iter().filter(has_choice) {
            let over = page
                .words
                .iter()
                .find(|word| word.nth != name.nth && common(word.over, name.over).is_some());
            assert!(over.is_none(), "{name:?} {over:?}");
            found += 1;
        }
    }
    assert!(found > 12, "{found}");
}

#[test]
fn the_centre_line_before_a_runway_is_extended() {
    let green = Rgba8::rgb(108, 204, 92);
    let dashes = |bench: &Bench| {
        let page = ink(bench);
        let dashes = page.strokes.iter().filter(|line| line.colour == green);
        dashes.map(|line| line.over).collect::<Vec<_>>()
    };
    let found = dashes(&surrounded(|_| {}));
    let map = on_screen(MAP);
    // Before runway 31 is to its south-east.
    let middle = map.centre();
    assert!(found.len() > 5, "{found:?}");
    for dash in found {
        assert!(dash.x > middle.x - 1.0 && dash.y > middle.y, "{dash:?}");
        assert!(lies_in(dash, map), "{dash:?}");
    }
    assert!(dashes(&mapping()).is_empty());
}

/// One picture holds only so much, and a map of a crowded place has more.
#[test]
fn a_crowded_map_is_drawn_in_as_many_pictures_as_it_needs() {
    let marks = Marks::new();
    let bench = mapping();
    let screen = bench.unit.screen().unwrap();
    let drawn = |count: u32| {
        let airports = (0..count).map(|nth| {
            let mut mark = marks.airports[0].clone();
            mark.point.ident = Ident::new(&format!("K{nth:03}")).unwrap();
            // They stand in rows, each with the room that its name keeps.
            let [across, up] = [nth % 9, nth / 9].map(f64::from);
            let row = HERE.moved(0.0, (up - 4.5) * 2.6);
            mark.point.at = row.moved(90.0, (across - 4.0) * 4.6);
            mark
        });
        let airports: Vec<_> = airports.collect();
        let near = Nearby {
            points: Points {
                airports: &airports,
                ..Points::default()
            },
            ..Nearby::default()
        };
        let on_map = OnMap {
            near,
            ..OnMap::default()
        };
        let frame = faces().navigator(&screen, &on_map).unwrap();
        let scenes = frame.sheets.iter().map(|sheet| sheet.scenes.len());
        scenes.sum::<usize>()
    };
    assert_eq!(drawn(90), drawn(1) + 2);
}
