//! The page with the map (190-01004-03 Rev. P, sec. 8.1 and fig. 8-1).

use avionics_base::earth::{LatLon, METRES_PER_NM};
use avionics_base::legs::Segment;
use avionics_base::memory::Ident;
use avionics_base::navdata::{NavPoint, PointKind};
use sim_glass::{MapContent, MapProjection, Rect, Theme, UnitFrame};
use sim3x_chart::route::{Leg, Mark, Phase, Stroke};
use sim3x_lines::{Direction, GroundSpeed};
use sim3x_navigator::{Action, HomeKey, MapSetup, MapTouch, MapView, Touch, Zoom};

use super::super::ink::{Ink, Shape, lies_in};
use super::bench::Bench;
use super::preview::on_screen;
use super::{Shots, faces, ink, touches};
use crate::OnMap;
use crate::navigator::{ACTIVE, MAP};

mod corners;
pub(super) mod edit;
pub(super) mod grounds;
mod menu;
pub(super) mod near;
pub(super) mod pan;
mod rings;

/// Where the bench is.
const HERE: LatLon = LatLon::new(44.907, -122.995);
/// The points of a plan by their courses and distances from there. The aircraft flies to the
/// second one.
const WAY: [(&str, PointKind, [f64; 2]); 3] = [
    ("KSLE", PointKind::Airport, [180.0, 1.5]),
    ("NOONS", PointKind::Fix, [0.0, 3.0]),
    ("LAPEL", PointKind::Fix, [70.0, 5.0]),
];

/// What lies round the bench, as the host lends it to the page.
pub(super) struct Around {
    points: Vec<NavPoint>,
    lines: Vec<[Segment; 1]>,
}

impl Around {
    pub(super) fn new() -> Self {
        let points = WAY.map(|(ident, kind, [course_deg, nm])| {
            NavPoint::new(Ident::new(ident).unwrap(), kind, HERE.moved(course_deg, nm))
        });
        let legs = points.iter().zip(points.iter().skip(1));
        let lines = legs.map(|(from, to)| {
            [Segment::Line {
                from: from.at,
                course_deg: from.at.course_deg(to.at),
                length_nm: from.at.distance_nm(to.at),
            }]
        });
        Self {
            lines: lines.collect(),
            points: points.to_vec(),
        }
    }

    pub(super) fn on_map(&self) -> OnMap<'_> {
        let phases = [Phase::Active, Phase::Ahead];
        let legs = self.lines.iter().zip(phases).map(|(pieces, phase)| Leg {
            strokes: vec![Stroke {
                mark: Mark::Line,
                phase,
                pieces,
            }],
            open_end: None,
            is_active: phase == Phase::Active,
        });
        OnMap {
            legs: legs.collect(),
            points: self
                .points
                .iter()
                .map(|point| (is_flown_to(point), point))
                .collect(),
            ..OnMap::default()
        }
    }
}

fn is_flown_to(point: &NavPoint) -> bool {
    let (ident, ..) = WAY[1];
    point.ident == *ident
}

/// A unit on the page, in an aircraft that has no compass and flies nowhere: the crew has set the
/// range.
fn mapping() -> Bench {
    mapping_with(|_| {})
}

/// The same with this `change` to how the map is set up.
fn mapping_with(change: impl FnOnce(&mut MapSetup)) -> Bench {
    let mut bench = Bench::set_up(|settings| change(&mut settings.map));
    bench.inputs.heading = None;
    bench.inputs.leg = None;
    bench.act(Action::Touch(Touch::Home(HomeKey::Map)));
    bench = zoomed(bench, Zoom::Out, 1);
    bench.wait(0.25);
    bench
}

/// What tells one page behind the menu from another.
pub(super) fn kind(page: &MapView) -> String {
    let name = match page {
        MapView::Shown(page) => {
            let (pan, edit) = (page.pan.as_ref(), page.edit.as_ref());
            let edited = edit.map_or("", edit::kind);
            return format!("map{}", pan.map_or(edited, pan::kind));
        }
        MapView::Corners(_) => "corners",
        MapView::Menu(_) => "menu",
        MapView::Overlays(_) => "overlays",
        MapView::Setup(page) => return format!("map_setup_{}", page.tab.as_str().to_lowercase()),
    };
    format!("map_{name}")
}

/// The same while the aircraft flies along `track` with so many `knots`.
fn flying(track: f64, knots: f64) -> Bench {
    let mut bench = mapping();
    let report = bench.inputs.satellites.report.as_mut().unwrap();
    report.track = Direction::new(track).ok();
    report.ground_speed = GroundSpeed::new(knots).ok();
    bench.wait(0.25);
    bench
}

fn zoomed(mut bench: Bench, zoom: Zoom, times: usize) -> Bench {
    for _ in 0..times {
        let touch = Touch::Map(MapTouch::Zoom(zoom));
        bench.act(Action::Touch(touch));
    }
    bench
}

/// A unit that the satellites do not tell where it is.
fn lost() -> Bench {
    let mut bench = mapping();
    bench.inputs.satellites.is_erroneous = true;
    bench.wait(0.25);
    bench
}

/// The map in other states than that in which it is opened.
pub(super) fn shots() -> Shots {
    let mut turned = flying(90.0, 100.0);
    turned.inputs.heading = Direction::new(60.0).ok();
    turned.wait(0.25);
    let mut stands = Bench::unmoved();
    stands.act(Action::Touch(Touch::Home(HomeKey::Map)));
    stands.wait(0.25);
    let shots = [
        ("north", zoomed(mapping(), Zoom::Out, 5)),
        ("near", zoomed(mapping(), Zoom::In, 3)),
        ("turned", turned),
        ("stands", stands),
        ("lost", lost()),
        ("dead_reckoning", dead_reckoning_bench()),
        ("around", near::surrounded(|_| {})),
        ("moved", pan::moved_to(1)),
        ("moved_to_airspace", pan::moved_to(2)),
        ("moved_to_nothing", pan::moved_to(0)),
        ("taxiing", grounds::taxiing()),
        ("moved_to_hot_spot", grounds::at_hot_spot()),
        ("edited", edit::editing(edit::Come::Begun)),
        ("edited_pulled", edit::pulling().bench),
        ("edited_changed", edit::editing(edit::Come::Changed)),
        ("edited_several", edit::editing(edit::Come::Several(2))),
        ("edited_all", edit::editing(edit::Come::Several(6))),
        ("airspaces", zoomed(near::surrounded(|_| {}), Zoom::Out, 2)),
        ("overlays_page", overlays_page()),
        (
            "setup_traffic",
            menu::setup(sim3x_navigator::MapTab::Traffic),
        ),
        (
            "setup_weather",
            menu::setup(sim3x_navigator::MapTab::Weather),
        ),
    ];
    let shots = shots.map(|(name, bench)| (format!("map_{name}"), bench));
    shots.into()
}

fn picture(bench: &Bench) -> UnitFrame {
    bench.picture(&mut faces())
}

/// The only map of `frame`: where it lies, and where it looks.
fn ground(frame: &UnitFrame) -> (Rect, MapProjection) {
    let mut maps = frame.maps();
    let map = maps.next().unwrap();
    assert!(maps.next().is_none());
    let MapContent::TopDown(view) = &map.content else {
        panic!("{:?}", map.content);
    };
    (map.rect, view.projection)
}

fn is_near(one: f64, other: f64) -> bool {
    (one - other).abs() < 0.6
}

#[test]
fn the_ground_lies_beneath_the_page_and_looks_where_the_aircraft_is() {
    let bench = mapping();
    let frame = picture(&bench);
    let (rect, map) = ground(&frame);
    assert_eq!(rect, on_screen(MAP));
    assert_eq!(map.rect, rect);
    let edges = [rect.x, rect.y, rect.right(), rect.bottom()];
    assert_eq!(edges, edges.map(f32::round), "it begins at a whole pixel");
    assert_eq!([map.lat_deg, map.lon_deg], [HERE.lat_deg, HERE.lon_deg]);
    assert_eq!(map.up_true_deg, 359.7);
    let page = Ink::of(&frame);
    let covers = |fill: &&Shape| lies_in(rect, fill.over);
    assert_eq!(page.fills.iter().filter(covers).count(), 0);
    let north = ground(&picture(&zoomed(mapping(), Zoom::Out, 5))).1;
    assert_eq!(north.up_true_deg, 0.0);
}

#[test]
fn the_scale_is_as_long_as_it_says() {
    let ranges = [("5 NM", 5.0, 0), ("4 NM", 4.0, 1), ("2.5 NM", 2.5, 2)];
    for (words, miles, closer) in ranges {
        let frame = picture(&zoomed(mapping(), Zoom::In, closer));
        let (_, map) = ground(&frame);
        let page = Ink::of(&frame).with_units();
        assert!(page.says(words), "{words}");
        let foot = |line: &&Shape| {
            let over = line.over;
            line.colour == Theme::WHITE
                && is_near(over.h.into(), 7.0)
                && over.y > map.rect.y + 220.0
        };
        let long = page.strokes.iter().find(foot).unwrap().over.w;
        let nm = f64::from(long) * map.metres_per_pixel() / METRES_PER_NM;
        assert!((nm - miles).abs() < 0.01 * miles, "{words}: {nm}");
    }
}

/// The names of the points stand over the places where the ground has them.
#[test]
fn the_plan_lies_where_the_ground_has_its_points() {
    for bench in [mapping(), flying(90.0, 100.0), flying(200.0, 100.0)] {
        let frame = picture(&bench);
        let (_, map) = ground(&frame);
        let page = Ink::of(&frame);
        for (ident, _, [course_deg, nm]) in WAY {
            let at = HERE.moved(course_deg, nm);
            let at = map.project(at.lat_deg, at.lon_deg);
            let name = page.word(ident);
            let middle = name.over.centre();
            assert!(is_near(middle.x.into(), at.x.into()), "{ident}");
            assert!((0.0..40.0).contains(&(at.y - middle.y)), "{ident}");
            let is_flown = ident == WAY[1].0;
            assert_eq!(name.colour == Theme::MAGENTA, is_flown, "{ident}");
        }
        let leg = |line: &&Shape| {
            let is_wide = line.reach.w.min(line.reach.h) >= ACTIVE.width - 0.1;
            line.colour == Theme::MAGENTA && is_wide
        };
        let leg = page.strokes.iter().find(leg).unwrap();
        assert!(leg.over.inset(-1.0).contains(map.rect.centre()), "{leg:?}");
        // It has no light core, as that of the display has.
        let is_core = |line: &&Shape| line.nth > leg.nth && line.over == leg.over;
        assert_eq!(page.strokes.iter().filter(is_core).count(), 0);
    }
}

/// What is white and lies round the middle of the map.
fn aircraft(page: &Ink) -> &Shape {
    let middle = on_screen(MAP).centre();
    let mut found = page.fills.iter().filter(|fill| {
        fill.colour == Theme::WHITE && fill.over.inset(-1.0).contains(middle) && fill.over.w < 60.0
    });
    let last = found.next_back();
    last.unwrap()
}

#[test]
fn the_nose_of_the_aircraft_is_where_the_aircraft_is() {
    let middle = on_screen(MAP).centre();
    let of = |bench: &Bench| aircraft(&ink(bench)).over;
    let up = of(&mapping());
    assert!(is_near(up.y.into(), middle.y.into()), "{up:?}");
    assert!(is_near(up.centre().x.into(), middle.x.into()), "{up:?}");
    let mut turned = flying(90.0, 100.0);
    turned.inputs.heading = Direction::new(180.0).ok();
    turned.inputs.variation.deg = Some(0.0);
    turned.wait(0.25);
    let right = of(&turned);
    assert!(is_near(right.right().into(), middle.x.into()), "{right:?}");
    assert!(
        is_near(right.centre().y.into(), middle.y.into()),
        "{right:?}"
    );
}

/// Assumed: a disc, which points nowhere.
#[test]
fn an_aircraft_whose_nose_nobody_knows_is_a_disc() {
    let (_, bench) = shots().into_iter().nth(3).unwrap();
    let over = aircraft(&ink(&bench)).over;
    let middle = on_screen(MAP).centre();
    assert!(over.w < 12.0 && is_near(over.w.into(), over.h.into()));
    assert!(is_near(over.centre().x.into(), middle.x.into()));
    assert!(is_near(over.centre().y.into(), middle.y.into()));
}

#[test]
fn the_arrow_points_to_the_north_and_the_words_say_what_is_up() {
    let arrow = |bench: &Bench| {
        let page = ink(bench);
        // The ring round the aircraft has one too.
        let letter = page.words.iter().rfind(|word| word.text == "N").unwrap();
        let mut under = page.fills.iter().filter(|fill| {
            fill.colour == Theme::WHITE && fill.nth < letter.nth && lies_in(letter.over, fill.over)
        });
        let arrow = under.next_back().unwrap();
        // The mean of its corners lies toward its foot.
        let middle = arrow.over.centre();
        [arrow.mean[0] - middle.x, arrow.mean[1] - middle.y].map(|by| by.round() as i32)
    };
    let north = zoomed(mapping(), Zoom::Out, 5);
    let [across, down] = arrow(&north);
    assert_eq!(across, 0);
    assert!(down > 3, "{down}");
    // With east up north is at the left.
    assert_eq!(arrow(&flying(90.0, 100.0)), [down, 0]);
    assert!(ink(&north).says("NORTH UP"));
    assert!(ink(&mapping()).says("TRK UP"));
}

// Sec. 1.10
#[test]
fn without_a_position_there_are_words_and_no_map() {
    let frame = picture(&lost());
    assert_eq!(frame.maps().count(), 0);
    let page = Ink::of(&frame);
    let words = page.word("No GPS Position");
    assert_eq!(words.colour, Theme::YELLOW);
    let map = on_screen(MAP);
    assert!(lies_in(words.over, map));
    let covers = |fill: &&Shape| lies_in(map, fill.over) && fill.colour == Theme::BLACK;
    assert_eq!(page.fills.iter().filter(covers).count(), 1);
    for ident in ["TRK UP", "KSLE", "N"] {
        assert!(!page.says(ident), "{ident}");
    }
}

/// Assumed: as on the display, so that no one takes the black for flat ground.
#[test]
fn a_ground_that_cannot_be_drawn_is_crossed_out_beneath_the_plan() {
    let bench = mapping();
    let screen = bench.unit.screen().unwrap();
    let around = Around::new();
    let crosses = |is_lost| {
        let on_map = OnMap {
            is_lost,
            ..around.on_map()
        };
        let frame = faces().navigator(&screen, &on_map).unwrap();
        let page = Ink::of(&frame);
        let is_cross = |line: &&Shape| line.colour == Theme::RED && line.over.w > 370.0;
        let crosses = page.strokes.iter().filter(is_cross);
        crosses
            .map(|line| line.nth < page.word("KSLE").nth)
            .collect::<Vec<_>>()
    };
    assert_eq!(crosses(false), [false; 0]);
    assert_eq!(crosses(true), [true; 2]);
}

fn dead_reckoning_bench() -> Bench {
    use sim3x_navigator::{
        Guidance, Leg as NavLeg, LegBegin, LegPoint, Sequence, Stop, Text, ToFrom,
    };
    let name = |s: &str| Text::new(s).unwrap();
    let mut bench = zoomed(mapping(), Zoom::In, 3);
    let leg = NavLeg {
        begin: LegBegin::At(name("KSLE")),
        to: LegPoint {
            ident: name("KPDX"),
            fix: None,
            course: None,
        },
        next: None,
        sequence: Sequence::Runs(Some(Stop::Course)),
        guidance: Some(Guidance {
            phase: Text::new("ENR").unwrap(),
            track: Direction::new(360.0).unwrap(),
            needle: Some(0.0),
            across_nm: Some(0.0),
            to_from: Some(ToFrom::To),
            bearing: Direction::new(360.0).ok(),
            distance: sim3x_lines::Miles::new(25.0).ok(),
            enroute: sim3x_lines::Seconds::new(900.0).ok(),
            destination: None,
        }),
        hold: None,
    };
    bench.inputs.leg = Some(leg);
    bench.wait(0.25);
    bench.inputs.satellites.report = None;
    bench.inputs.satellites.are_too_few = true;
    bench.inputs.leg = Some(NavLeg {
        guidance: None,
        ..leg
    });
    bench.wait(6.0);
    bench
}

// Sec. 1.10
#[test]
fn dead_reckoning_overlays_dr_on_ownship_and_bottom_bar_without_no_gps_banner() {
    let bench = dead_reckoning_bench();
    assert!(bench.unit.is_dead_reckoning());
    let frame = picture(&bench);
    let page = Ink::of(&frame);
    assert!(!page.says("No GPS Position"));
    let dr_words: Vec<_> = page.words.iter().filter(|word| word.text == "DR").collect();
    assert_eq!(
        dr_words.len(),
        2,
        "expected DR on bar and ownship: {dr_words:?}"
    );
    let map = on_screen(MAP);
    assert!(dr_words.iter().any(|w| lies_in(w.over, map)));
    assert!(
        dr_words
            .iter()
            .any(|w| !lies_in(w.over, map) && w.colour == Theme::YELLOW)
    );
}

#[test]
fn a_finger_finds_the_menu_and_both_keys_of_the_range() {
    let zoom = |zoom| Touch::Map(MapTouch::Zoom(zoom));
    let keys = [Touch::Map(MapTouch::Menu), zoom(Zoom::In), zoom(Zoom::Out)];
    let found = |bench: &Bench| {
        let touches = touches(bench);
        keys.map(|key| touches.iter().any(|(touch, _)| *touch == key))
    };
    assert_eq!(found(&mapping()), [true; 3]);
    let mut nearest = mapping();
    while nearest.unit.act(Action::Touch(zoom(Zoom::In))).is_ok() {}
    assert_eq!(found(&nearest), [true, false, true]);
}

fn overlays_page() -> Bench {
    use sim3x_navigator::MapOverlay;
    let mut bench = menu::behind(&[MapTouch::Menu, MapTouch::Overlays]);
    for overlay in [MapOverlay::Terrain, MapOverlay::Rain, MapOverlay::Traffic] {
        bench.act(Action::Touch(Touch::Map(MapTouch::Overlay(overlay))));
    }
    bench
}
