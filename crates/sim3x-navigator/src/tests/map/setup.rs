//! The menu of the map, and the lists behind it (sec. 8.1).

use super::*;

/// The page 'Map Setup' with the list of `tab`.
fn setting_up(tab: MapTab) -> Bench {
    let mut bench = mapping();
    for step in [MapTouch::Menu, MapTouch::Setup, MapTouch::Tab(tab)] {
        touch(&mut bench, step).unwrap();
    }
    bench
}

fn list(bench: &Bench) -> MapSetupView {
    match bench.page() {
        PageView::Map(MapView::Setup(page)) => page,
        other => panic!("{other:?}"),
    }
}

/// Every line of the list with its value, from its top to its end.
fn lines(bench: &mut Bench) -> Vec<(&'static str, &'static str)> {
    let mut lines = Vec::new();
    let words = |line: MapSetupLine| match line {
        MapSetupLine::Item(item, value) => (item.as_str(), value),
        MapSetupLine::Usual => ("Restore Defaults", ""),
    };
    lines.extend(list(bench).lines.into_iter().flatten().map(words));
    while bench.touch(Touch::Down).is_ok() {
        lines.extend(list(bench).lines.into_iter().flatten().last().map(words));
    }
    lines
}

/// The value of `item`, which the crew has just set.
fn held(bench: &Bench, item: MapItem) -> &'static str {
    let mut lines = list(bench).lines.into_iter().flatten();
    lines
        .find_map(|line| match line {
            MapSetupLine::Item(it, words) if it == item => Some(words),
            _ => None,
        })
        .unwrap()
}

fn choose(bench: &mut Bench, item: MapItem, words: &str) {
    touch(bench, MapTouch::Item(item)).unwrap();
    let place = Setting::Map(item)
        .words()
        .iter()
        .position(|it| *it == words);
    bench.touch(Touch::Choice(place.unwrap())).unwrap();
}

// Fig. 8-3
#[test]
fn the_menu_leads_to_the_overlays_the_lists_and_the_corners() {
    let mut bench = mapping();
    for (key, is_there) in [
        (MapTouch::Overlays, 0),
        (MapTouch::Setup, 1),
        (MapTouch::Configure, 2),
    ] {
        touch(&mut bench, MapTouch::Menu).unwrap();
        assert_eq!(bench.page(), PageView::Map(MapView::Menu(0)));
        assert_eq!(
            (bench.view().left.key, bench.view().right),
            (None, Right::Empty)
        );
        touch(&mut bench, key).unwrap();
        let place = match bench.page() {
            PageView::Map(MapView::Overlays(_)) => 0,
            PageView::Map(MapView::Setup(_)) => 1,
            PageView::Map(MapView::Corners(_)) => 2,
            other => panic!("{other:?}"),
        };
        assert_eq!(place, is_there);
        while !matches!(bench.page(), PageView::Map(MapView::Shown(_))) {
            bench.touch(Touch::Back).unwrap();
        }
    }
}

// Table 8-2
#[test]
fn the_list_of_the_map_begins_as_the_table_has_it() {
    let mut bench = setting_up(MapTab::Own);
    let expected = [
        ("Orientation", "Track Up"),
        ("North Up Above", "40 NM"),
        ("Visual APPR Selector", "10 NM"),
        ("Auto Zoom", "On"),
        ("Auto Zoom Min", "1.5 NM"),
        ("Auto Zoom Max", "25 NM"),
        ("Track Vector Length", "60 SEC"),
        ("Altitude Constraints", "Selected & Active"),
        ("Nav Range Ring", "On"),
        ("Fuel Range Ring", "Off"),
        ("Fuel Reserve Time", "45 MIN"),
        ("Topo Scale", "Off"),
        ("Point Obstacle Range", "5 NM"),
        ("Wire Obstacle Range", "1.5 NM"),
        ("Selected ALT Range Arc", "On"),
        ("Restore Defaults", ""),
    ];
    assert_eq!(lines(&mut bench), expected);
}

// Table 8-7
#[test]
fn the_list_of_aviation_begins_as_the_table_has_it() {
    let mut bench = setting_up(MapTab::Aviation);
    let expected = [
        ("Airport Range", "25 NM"),
        ("Heliports", "On"),
        ("SafeTaxi Diagrams", "1 NM"),
        ("Runway Extensions", "5 NM"),
        ("Intersection Range", "4 NM"),
        ("NDB Range", "5 NM"),
        ("VOR Range", "10 NM"),
        ("VRP Range", "4 NM"),
        ("User Wpt Range", "5 NM"),
        ("Airspace Detail", "Normal"),
        ("Airway Range", "25 NM"),
        ("TFR", "Off"),
        ("Restore Defaults", ""),
    ];
    assert_eq!(lines(&mut bench), expected);
}

// Table 8-9 and 8-10
#[test]
fn the_lists_of_the_land_and_the_airspaces_begin_as_the_tables_have_them() {
    let land = [
        ("Road Detail", "Normal"),
        ("City Detail", "Normal"),
        ("State/Province Names", "On"),
        ("River/Lake Detail", "Normal"),
        ("Restore Defaults", ""),
    ];
    assert_eq!(lines(&mut setting_up(MapTab::Land)), land);
    let airspace = [
        ("Airspace Label Range", "25 NM"),
        ("Smart Airspace", "Off"),
        ("Show Airspaces", "All"),
        ("Class B/TMA Range", "75 NM"),
        ("Class C/TCA Range", "15 NM"),
        ("Class A/D Range", "10 NM"),
        ("Restricted Range", "100 NM"),
        ("MOA (Military) Range", "15 NM"),
        ("Other/ADIZ Range", "100 NM"),
        ("Restore Defaults", ""),
    ];
    assert_eq!(lines(&mut setting_up(MapTab::Airspace)), airspace);
}

#[test]
fn a_line_with_a_list_opens_it_and_one_without_is_switched() {
    let mut bench = setting_up(MapTab::Own);
    let orientation = MapItem::Own(OwnItem::Orientation);
    choose(&mut bench, orientation, "Heading Up");
    assert_eq!(held(&bench, orientation), "Heading Up");
    let zoom = MapItem::Own(OwnItem::ZoomsItself);
    bench.touch(Touch::Drag(3)).unwrap();
    for words in ["Off", "On"] {
        touch(&mut bench, MapTouch::Item(zoom)).unwrap();
        assert_eq!(held(&bench, zoom), words);
    }
    // The list stands where it was when the crew comes back from another.
    choose(&mut bench, MapItem::Own(OwnItem::Closest), "250 FT");
    assert_eq!(held(&bench, MapItem::Own(OwnItem::Closest)), "250 FT");
}

/// Each line that is built takes each value of its list and holds it.
#[test]
fn every_value_of_every_list_can_be_chosen() {
    for tab in [
        MapTab::Own,
        MapTab::Aviation,
        MapTab::Land,
        MapTab::Airspace,
        MapTab::Traffic,
        MapTab::Weather,
    ] {
        let mut bench = setting_up(tab);
        for item in items(tab).filter(|item| item.is_built() && !is_switch(*item)) {
            let words = Setting::Map(item).words();
            assert!(words.len() > 2, "{item:?}");
            for (place, words) in words.iter().enumerate() {
                touch(&mut bench, MapTouch::Item(item)).unwrap();
                bench.touch(Touch::Choice(place)).unwrap();
                let settings = bench.unit.memory().settings;
                assert_eq!(value(&settings.map, item), *words, "{item:?}");
            }
        }
    }
}

fn items(tab: MapTab) -> impl Iterator<Item = MapItem> {
    MapItem::of(tab)
}

fn is_switch(item: MapItem) -> bool {
    Setting::Map(item).words() == ["Off", "On"]
}

fn value(setup: &MapSetup, item: MapItem) -> &'static str {
    let place = item.place(*setup).unwrap();
    Setting::Map(item).words()[place]
}

#[test]
fn what_the_map_does_not_have_yet_says_so() {
    let mut bench = setting_up(MapTab::Own);
    let setup = bench.unit.memory();
    for tab in [
        MapTab::Own,
        MapTab::Aviation,
        MapTab::Land,
        MapTab::Airspace,
        MapTab::Traffic,
        MapTab::Weather,
    ] {
        touch(&mut bench, MapTouch::Tab(tab)).unwrap();
        for item in items(tab).filter(|item| !item.is_built()) {
            assert_eq!(touch(&mut bench, MapTouch::Item(item)), REFUSED);
            assert_eq!(bench.view().notice, Some(Notice::NotAvailable), "{item:?}");
        }
    }
    assert_eq!(bench.unit.memory(), setup);
}

// Tables 8-11 to 8-14
#[test]
fn the_lists_of_traffic_and_weather_begin_as_the_tables_have_them() {
    let traffic = [
        ("Range", "10 NM"),
        ("Traffic", "All Traffic"),
        ("Restore Defaults", ""),
    ];
    assert_eq!(lines(&mut setting_up(MapTab::Traffic)), traffic);
    let weather = [
        ("METAR", "On"),
        ("Lightning", "On"),
        ("Cloud Tops", "Off"),
        ("Cell Movement", "Off"),
        ("Restore Defaults", ""),
    ];
    assert_eq!(lines(&mut setting_up(MapTab::Weather)), weather);
    let mut bench = setting_up(MapTab::Weather);
    let cloud_tops = MapItem::Weather(WeatherItem::CloudTops);
    touch(&mut bench, MapTouch::Item(cloud_tops)).unwrap();
    assert_eq!(held(&bench, cloud_tops), "On");
    touch(&mut bench, MapTouch::Usual).unwrap();
    assert_eq!(held(&bench, cloud_tops), "Off");
}

#[test]
fn a_line_of_another_list_does_nothing() {
    let mut bench = setting_up(MapTab::Land);
    let elsewhere = MapItem::Own(OwnItem::Ring);
    assert_eq!(touch(&mut bench, MapTouch::Item(elsewhere)), REFUSED);
    assert_eq!(touch(&mut bench, MapTouch::Zoom(Zoom::In)), REFUSED);
}

#[test]
fn the_defaults_come_back_to_one_list_only() {
    let mut bench = setting_up(MapTab::Own);
    let ring = MapItem::Own(OwnItem::Ring);
    let smart = MapItem::Airspace(AirspaceItem::Smart);
    touch(&mut bench, MapTouch::Item(ring)).unwrap();
    touch(&mut bench, MapTouch::Tab(MapTab::Airspace)).unwrap();
    touch(&mut bench, MapTouch::Item(smart)).unwrap();
    touch(&mut bench, MapTouch::Usual).unwrap();
    let setup = bench.unit.memory().settings.map;
    assert_eq!(setup.airspace, AirspaceSetup::default());
    assert!(!setup.own.ring);
}

// Sec. 8.1.1
#[test]
fn the_overlays_are_switched_and_the_airways_go_round() {
    let mut bench = mapping();
    for step in [MapTouch::Menu, MapTouch::Overlays] {
        touch(&mut bench, step).unwrap();
    }
    let page = |bench: &Bench| match bench.page() {
        PageView::Map(MapView::Overlays(page)) => (page.topography, page.airways.as_str()),
        other => panic!("{other:?}"),
    };
    assert_eq!(page(&bench), (true, "Off"));
    for words in ["Low", "High", "All", "Off"] {
        touch(&mut bench, MapTouch::Overlay(MapOverlay::Airways)).unwrap();
        assert_eq!(page(&bench), (true, words));
    }
    touch(&mut bench, MapTouch::Overlay(MapOverlay::Topography)).unwrap();
    assert_eq!(page(&bench), (false, "Off"));
    for overlay in [MapOverlay::Terrain, MapOverlay::Rain, MapOverlay::Traffic] {
        touch(&mut bench, MapTouch::Overlay(overlay)).unwrap();
    }
    match bench.page() {
        PageView::Map(MapView::Overlays(view)) => {
            assert!(view.terrain && view.rain && view.traffic && !view.topography);
        }
        other => panic!("{other:?}"),
    }
    let shows = MapShows::new(bench.unit.memory().settings.map, MapRange::Nm5);
    assert!(shows.terrain() && shows.rain() && shows.traffic() && shows.obstacles());
    let far = MapShows::new(bench.unit.memory().settings.map, MapRange::Nm25);
    assert!(!far.traffic() && !far.obstacles());
}
