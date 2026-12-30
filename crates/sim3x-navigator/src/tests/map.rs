//! The page with the map (190-01004-03 Rev. P, sec. 8).

use sim3x_lines::GroundSpeed;

use super::*;

const REFUSED: Result<(), Refused> = Err(Refused::KeyInhibited);

/// The receiver finds that the aircraft flies along `track` with so many `knots`.
fn flies(bench: &mut Bench, track: f64, knots: f64) {
    bench.inputs.satellites.report = Some(PositionReport {
        track: Direction::new(track).ok(),
        ground_speed: GroundSpeed::new(knots).ok(),
        ..report()
    });
    bench.wait(STEP_S);
}

/// A unit on the page, in an aircraft whose heading it is not told.
fn mapping() -> Bench {
    let mut bench = Bench::new();
    bench.inputs.heading = None;
    bench.inputs.variation.deg = Some(-10.0);
    bench.wait(STEP_S);
    bench.touch(Touch::Home(HomeKey::Map)).unwrap();
    bench
}

fn shown(bench: &Bench) -> MapPageView {
    match bench.page() {
        PageView::Map(page) => page,
        other => panic!("{other:?}"),
    }
}

/// The true directions that are up and in which the nose points.
fn directions(bench: &Bench) -> [Option<f64>; 2] {
    let looks = shown(bench).looks.unwrap();
    [looks.up, looks.nose].map(|direction| direction.map(Direction::get))
}

fn zoom(bench: &mut Bench, zoom: Zoom) -> Result<(), Refused> {
    bench.touch(Touch::Map(MapTouch::Zoom(zoom)))
}

fn zoom_to(bench: &mut Bench, range: &str) {
    while shown(bench).range.as_str() != range {
        zoom(bench, Zoom::Out).unwrap();
    }
}

// Fig. 8-1
#[test]
fn the_map_has_the_aircraft_in_its_middle_and_its_track_up() {
    let mut bench = mapping();
    flies(&mut bench, 120.0, 100.0);
    let page = shown(&bench);
    let at = page.looks.unwrap().at;
    assert_eq!(at, (report().latitude, report().longitude));
    assert_eq!((page.up, page.up.as_str()), (MapUp::Track, "TRK UP"));
    assert_eq!(directions(&bench), [Some(120.0); 2]);
    let left = bench.view().left;
    assert_eq!(left.key, Some(LeftKey::Menu));
    assert_eq!(left.back, Some(BackKey::Back));
}

#[test]
fn the_nose_points_where_the_compass_says_and_not_along_the_track() {
    let mut bench = mapping();
    bench.inputs.heading = Direction::new(135.0).ok();
    flies(&mut bench, 120.0, 100.0);
    assert_eq!(directions(&bench), [Some(120.0), Some(125.0)]);
    // Without the variation the unit does not know the true heading.
    bench.inputs.variation.deg = None;
    bench.wait(STEP_S);
    assert_eq!(directions(&bench), [Some(120.0); 2]);
}

// Table 8-2 and sec. 8.1.2.1
#[test]
fn north_is_up_from_forty_miles_on() {
    let mut bench = mapping();
    flies(&mut bench, 120.0, 100.0);
    zoom_to(&mut bench, "25 NM");
    assert_eq!(shown(&bench).up, MapUp::Track);
    zoom(&mut bench, Zoom::Out).unwrap();
    assert_eq!(shown(&bench).range.as_str(), "40 NM");
    assert_eq!(shown(&bench).up, MapUp::North);
    assert_eq!(directions(&bench), [None, Some(120.0)]);
    zoom(&mut bench, Zoom::In).unwrap();
    assert_eq!(directions(&bench), [Some(120.0); 2]);
}

// Sec. 8.1
#[test]
fn the_last_track_stays_up_while_the_aircraft_hardly_moves() {
    let mut bench = mapping();
    flies(&mut bench, 120.0, 5.0);
    for (track, knots) in [(300.0, 4.9), (10.0, 0.0)] {
        flies(&mut bench, track, knots);
        assert_eq!(directions(&bench), [Some(120.0); 2], "{knots}");
    }
    flies(&mut bench, 200.0, 5.0);
    assert_eq!(directions(&bench), [Some(200.0); 2]);
}

#[test]
fn the_last_track_is_known_also_when_the_page_is_opened_later() {
    let mut bench = Bench::new();
    bench.inputs.heading = None;
    flies(&mut bench, 120.0, 100.0);
    flies(&mut bench, 300.0, 0.0);
    bench.touch(Touch::Home(HomeKey::Map)).unwrap();
    assert_eq!(directions(&bench), [Some(120.0); 2]);
}

#[test]
fn before_it_has_moved_the_nose_is_up_and_without_a_compass_north() {
    let mut bench = mapping();
    flies(&mut bench, 300.0, 0.0);
    assert_eq!(directions(&bench), [None; 2]);
    assert_eq!(shown(&bench).up, MapUp::Track);
    bench.inputs.heading = Direction::new(135.0).ok();
    bench.wait(STEP_S);
    assert_eq!(directions(&bench), [Some(125.0); 2]);
}

// Fig. 8-1
#[test]
fn in_and_out_go_through_all_ranges_and_stop_at_the_ends() {
    let mut bench = mapping();
    let ends = |closer, farther| Right::Zoom { closer, farther };
    assert_eq!(shown(&bench).range.as_str(), "5 NM");
    assert_eq!(bench.view().right, ends(true, true));
    while zoom(&mut bench, Zoom::In).is_ok() {}
    assert_eq!(shown(&bench).range.as_str(), "250 FT");
    assert_eq!(bench.view().right, ends(false, true));
    let mut ranges = Vec::new();
    loop {
        ranges.push(shown(&bench).range);
        if zoom(&mut bench, Zoom::Out).is_err() {
            break;
        }
    }
    assert!(ranges.into_iter().eq(MapRange::all()));
    assert_eq!(bench.view().right, ends(true, false));
}

/// Assumed: the crew finds the map as it left it.
#[test]
fn the_range_stays_until_power_goes() {
    let mut bench = mapping();
    zoom(&mut bench, Zoom::In).unwrap();
    assert_eq!(shown(&bench).range.as_str(), "4 NM");
    bench.press(Key::Home).unwrap();
    assert_eq!(zoom(&mut bench, Zoom::In), REFUSED);
    bench.touch(Touch::Home(HomeKey::Map)).unwrap();
    assert_eq!(shown(&bench).range.as_str(), "4 NM");
    bench.lose_supply();
    for touch in [Touch::Anywhere, Touch::Continue, Touch::Continue] {
        bench.touch(touch).unwrap();
    }
    bench.touch(Touch::Home(HomeKey::Map)).unwrap();
    assert_eq!(shown(&bench).range.as_str(), "5 NM");
}

// Sec. 1.10
#[test]
fn there_is_no_map_without_a_position() {
    let mut bench = mapping();
    bench.inputs.satellites.is_erroneous = true;
    bench.wait(STEP_S);
    assert_eq!(shown(&bench).looks, None);
    assert_eq!(MapPageView::NO_POSITION, "No GPS Position");
    bench.inputs.satellites.is_erroneous = false;
    bench.wait(STEP_S);
    assert!(shown(&bench).looks.is_some());
}

#[test]
fn the_menu_is_not_there_yet() {
    let mut bench = mapping();
    assert_eq!(bench.touch(Touch::Map(MapTouch::Menu)), REFUSED);
    assert_eq!(bench.view().notice, Some(Notice::NotAvailable));
    assert!(matches!(bench.page(), PageView::Map(_)));
}

#[test]
fn a_field_that_leads_from_the_map_leads_back_to_it() {
    let mut kept = memory();
    kept.settings.field = Field::Page(FieldPage::FlightPlan);
    let mut bench = Bench::of(kept, setup());
    bench.touch(Touch::Home(HomeKey::Map)).unwrap();
    bench.touch(Touch::Field).unwrap();
    assert!(matches!(bench.page(), PageView::Planning(_)));
    bench.touch(Touch::Back).unwrap();
    assert!(matches!(bench.page(), PageView::Map(_)));
    bench.touch(Touch::Back).unwrap();
    assert!(bench.is_home());
}
