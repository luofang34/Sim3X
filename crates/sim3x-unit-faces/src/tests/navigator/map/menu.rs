//! The menu of the map and the pages behind it (sec. 8.1, fig. 8-3 and 8-11).

use sim_glass::TouchPhase;
use sim3x_navigator::{LandItem, MapItem, MapOverlay, MapTab, MapView, OwnItem, PageView};

use super::super::planning::{press, then};
use super::*;
use crate::NavigatorFingers;

pub(super) fn behind(touches: &[MapTouch]) -> Bench {
    let touches: Vec<Touch> = touches.iter().map(|touch| Touch::Map(*touch)).collect();
    then(mapping(), &touches)
}

fn menu() -> Bench {
    behind(&[MapTouch::Menu])
}

pub(super) fn setup(tab: MapTab) -> Bench {
    behind(&[MapTouch::Menu, MapTouch::Setup, MapTouch::Tab(tab)])
}

fn left_out(bench: &Bench) -> u8 {
    match bench.page() {
        PageView::Map(MapView::Menu(left_out)) => left_out,
        page => panic!("{page:?}"),
    }
}

/// The handle of the slider: the widest of the narrow shapes over its bar.
fn handle(bench: &Bench) -> Rect {
    let is_one = |fill: &&Shape| (fill.over.w - 80.0).abs() < 1.0 && fill.over.h < 20.0;
    let page = ink(bench);
    let mut found = page.fills.iter().filter(is_one);
    let handle = found.next().unwrap().over;
    assert!(found.next().is_none());
    handle
}

#[test]
fn the_menu_has_the_keys_of_its_figure_and_a_slider_for_what_is_shown() {
    let bench = menu();
    let page = ink(&bench);
    for word in ["Map Menu", "Map User Fields", "Most", "Least", "Map Setup"] {
        assert!(page.says(word), "{word}");
    }
    let [title, frame] = ["Map Menu", "Map User Fields"].map(|word| page.word(word).over);
    assert!(is_near(title.centre().x.into(), frame.centre().x.into()));
    let keys = [
        MapTouch::Overlays,
        MapTouch::Setup,
        MapTouch::Configure,
        MapTouch::UsualCorners,
    ];
    let places = keys.map(|key| {
        let touches = touches(&bench);
        let found = touches.iter().find(|(touch, _)| *touch == Touch::Map(key));
        found.unwrap().1
    });
    let [overlays, setup, change, restore] = places;
    assert_eq!([overlays[1], change[1]], [setup[1], restore[1]]);
    assert_eq!([overlays[0], setup[0]], [change[0], restore[0]]);
}

/// The handle stands under the finger, also when that leaves the slider at its side.
#[test]
fn the_handle_goes_with_the_finger_from_most_to_least() {
    let mut bench = menu();
    let mut fingers = NavigatorFingers::default();
    let mut move_to = |bench: &mut Bench, phase, [x, y]: [f32; 2]| {
        let screen = bench.unit.screen().unwrap();
        if let Some(touch) = fingers.touch(&screen, 1, phase, [x, y]) {
            press(bench, touch);
        }
    };
    let from = handle(&bench).centre();
    let foot = ink(&bench).word("Least").over.y;
    move_to(&mut bench, TouchPhase::Down, [from.x, from.y]);
    let mut before = from.y;
    for step in 1..=3_u8 {
        let to = from.y + 60.0 * f32::from(step);
        move_to(&mut bench, TouchPhase::Move, [from.x - 70.0, to + 9.0]);
        let now = handle(&bench);
        assert_eq!(left_out(&bench), step);
        assert!(is_near(now.centre().y.into(), to.into()), "{now:?}");
        assert!(now.y > before && now.bottom() < foot, "{now:?}");
        before = now.y;
    }
    move_to(&mut bench, TouchPhase::Up, [from.x, from.y + 180.0]);
    // A tap does the same.
    move_to(&mut bench, TouchPhase::Down, [from.x, from.y]);
    move_to(&mut bench, TouchPhase::Up, [from.x, from.y]);
    assert_eq!(left_out(&bench), 0);
}

/// Sec. 8.1.1: a bar under the name is green while the colours of the heights are on, and the
/// airways have a word there.
#[test]
fn an_overlay_says_whether_it_is_on() {
    let mut bench = behind(&[MapTouch::Menu, MapTouch::Overlays]);
    let has_lamp = |bench: &Bench| {
        let page = ink(bench);
        let name = page.word("TOPO").over;
        let lamp = |fill: &&Shape| {
            let is_green = Theme::LAMP.contains(&fill.colour);
            let [middle, under] = [fill.over.centre(), name.centre()];
            is_green && is_near(middle.x.into(), under.x.into()) && middle.y > under.y
        };
        page.fills.iter().any(|fill| lamp(&fill))
    };
    assert!(has_lamp(&bench));
    press(&mut bench, overlay(MapOverlay::Topography));
    assert!(!has_lamp(&bench));
    for (item, label) in [
        (MapOverlay::Terrain, "Terrain"),
        (MapOverlay::Rain, "NEXRAD"),
        (MapOverlay::Traffic, "Traffic"),
    ] {
        let lit = |bench: &Bench| {
            let page = ink(bench);
            let name = page.word(label).over;
            let lamp = |fill: &&Shape| {
                let is_green = Theme::LAMP.contains(&fill.colour);
                let [middle, under] = [fill.over.centre(), name.centre()];
                is_green && is_near(middle.x.into(), under.x.into()) && middle.y > under.y
            };
            page.fills.iter().any(|fill| lamp(&fill))
        };
        assert!(!lit(&bench), "{label}");
        press(&mut bench, overlay(item));
        assert!(lit(&bench), "{label}");
    }
    for airways in ["Off", "Low", "High", "All"] {
        assert_eq!(ink(&bench).word(airways).colour, Theme::CYAN);
        press(&mut bench, overlay(MapOverlay::Airways));
    }
    assert!(ink(&bench).says("Off"), "the first follows the last");
}

fn overlay(overlay: MapOverlay) -> Touch {
    Touch::Map(MapTouch::Overlay(overlay))
}

/// Fig. 8-11: no gap lies between the tab that is chosen and the frame round its list.
#[test]
fn the_list_grows_out_of_its_tab_on_either_side() {
    let tabs = [
        MapTab::Own,
        MapTab::Aviation,
        MapTab::Land,
        MapTab::Airspace,
        MapTab::Traffic,
        MapTab::Weather,
    ];
    for chosen in tabs {
        let bench = setup(chosen);
        let page = ink(&bench);
        let list = page.word("Map Setup").over.centre();
        let ground = |tab: MapTab| {
            let name = page
                .words
                .iter()
                .find(|word| word.text == tab.as_str() && word.colour == Theme::BLACK)
                .unwrap();
            let under = |fill: &&Shape| fill.nth < name.nth && lies_in(name.over, fill.over);
            page.fills.iter().rfind(under).unwrap()
        };
        let lit = ground(chosen).colour;
        for tab in tabs {
            assert_eq!(ground(tab).colour == lit, tab == chosen, "{tab:?}");
        }
        let edge = |fill: &Shape| {
            let ends = [fill.over.x, fill.over.right()].map(|x| (x - list.x).abs());
            ends[0].min(ends[1])
        };
        let of_tab = |fill: &&Shape| {
            let y = ground(chosen).over.centre().y;
            fill.colour == lit && fill.over.y < y && fill.over.bottom() > y && fill.over.w < 100.0
        };
        let reach = page.fills.iter().filter(of_tab).map(edge);
        let nearest = reach.fold(f32::MAX, f32::min);
        assert!(nearest < 116.0, "{chosen:?}: {nearest}");
    }
}

#[test]
fn each_line_of_a_list_has_its_value_under_its_name() {
    let mut bench = setup(MapTab::Own);
    let page = ink(&bench);
    for [name, value] in [
        ["Orientation", "Track Up"],
        ["North Up Above", "40 NM"],
        ["Visual APPR Selector", "10 NM"],
    ] {
        let [name, value] = [name, value].map(|word| page.word(word));
        assert_eq!([name.colour, value.colour], [Theme::WHITE, Theme::CYAN]);
        let [above, below] = [name.over.centre(), value.over.centre()];
        assert!(is_near(above.x.into(), below.x.into()) && above.y < below.y);
    }
    press(&mut bench, item(MapItem::Own(OwnItem::Orientation)));
    let page = ink(&bench);
    for word in ["Select Orientation", "North Up", "Heading Up"] {
        assert!(page.says(word), "{word}");
    }
    let mut last = setup(MapTab::Land);
    assert!(ink(&last).says("Road Detail") && !ink(&last).says("Restore Defaults"));
    for _ in 0..2 {
        press(&mut last, Touch::Down);
    }
    assert!(ink(&last).says("Restore Defaults"));
    press(&mut last, item(MapItem::Land(LandItem::Water)));
    assert!(ink(&last).says("Select River/Lake Detail"));
}

fn item(item: MapItem) -> Touch {
    Touch::Map(MapTouch::Item(item))
}

#[test]
fn overlays_draw_radar_metars_obstacles_traffic_tfr_and_legend() {
    use sim3x_chart::overlays::{
        FlightCategory, FuelRings, HazardLevel, MetarDot, ObstacleMark, RadarCell, RestrictionArea,
        TrafficAlert, TrafficTarget,
    };
    let bench = mapping_with(|setup| {
        setup.terrain = true;
        setup.rain = true;
        setup.traffic = true;
        setup.aviation.restrictions = true;
        setup.own.fuel_ring = true;
    });
    let screen = bench.unit.screen().unwrap();
    let around = Around::new();
    let ring: Vec<LatLon> = (0..=24)
        .map(|i| HERE.moved(f64::from(i) * 15.0, 4.0))
        .collect();
    let on_map = OnMap {
        near: crate::Nearby {
            obstacles: vec![ObstacleMark {
                at: HERE.moved(45.0, 1.8),
                height_ft: 1_200.0,
                top_msl_ft: 2_500.0,
                lighted: true,
                level: HazardLevel::Warning,
            }],
            traffic: vec![TrafficTarget {
                at: HERE.moved(300.0, 2.2),
                track_deg: Some(90.0),
                relative_ft: Some(500.0),
                alert: TrafficAlert::Alert,
                climbing: Some(true),
            }],
            metars: vec![MetarDot {
                at: HERE.moved(180.0, 1.5),
                category: FlightCategory::Vfr,
            }],
            radar: vec![RadarCell {
                at: HERE.moved(120.0, 2.0),
                size_deg: [0.04, 0.03],
                level: 5,
            }],
            lightning: vec![HERE.moved(135.0, 2.4)],
            restrictions: vec![RestrictionArea {
                outline: vec![
                    HERE.moved(0.0, 3.5),
                    HERE.moved(60.0, 3.5),
                    HERE.moved(60.0, 2.0),
                ],
                active: true,
            }],
            fuel_rings: Some(FuelRings {
                endurance: ring,
                reserve: None,
                low: false,
            }),
            ..crate::Nearby::default()
        },
        ..around.on_map()
    };
    let frame = faces().navigator(&screen, &on_map).unwrap();
    let page = Ink::of(&frame);
    assert!(page.says("TERR"));
    assert!(page.says("+05^"));
}
