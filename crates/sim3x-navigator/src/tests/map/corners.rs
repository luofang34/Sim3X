//! The values in the corners of the map (sec. 8.1.3).

use super::*;

fn names(bench: &Bench) -> [Option<&'static str>; 4] {
    let corners = shown(bench).corners;
    corners.map(|corner| corner.map(|corner| corner.field.as_str()))
}

/// The page on which the corners are keys.
fn configuring() -> Bench {
    let mut bench = mapping();
    for step in [MapTouch::Menu, MapTouch::Configure] {
        touch(&mut bench, step).unwrap();
    }
    bench
}

fn put(bench: &mut Bench, corner: usize, tab: FieldTab, words: &str) -> Result<(), Refused> {
    touch(bench, MapTouch::Corner(corner)).unwrap();
    bench.touch(Touch::Tab(tab))?;
    let setting = Setting::Field(FieldPlace::Corner(corner), tab);
    let place = setting.words().iter().position(|it| *it == words);
    bench.touch(Touch::Choice(place.unwrap()))
}

// Fig. 8-1
#[test]
fn the_corners_have_height_track_speed_and_distance_at_first() {
    let mut bench = mapping();
    flies(&mut bench, 120.0, 100.0);
    assert_eq!(names(&bench), ["GSL", "TRK", "GS", "DIS"].map(Some));
    let speed = shown(&bench).corners[2].unwrap().value;
    let knots = GroundSpeed::new(100.0).unwrap();
    assert_eq!(speed, Some(FieldValue::Speed(knots)));
    // Without a plan there is no distance.
    assert_eq!(shown(&bench).corners[3].unwrap().value, None);
}

// Fig. 8-35 and 8-36
#[test]
fn the_crew_chooses_what_stands_in_a_corner() {
    let mut bench = configuring();
    assert_eq!(MapPageView::CONFIGURE, "Configure User Fields");
    put(&mut bench, 0, FieldTab::Data, "XTK").unwrap();
    assert!(matches!(bench.page(), PageView::Map(MapView::Corners(_))));
    put(&mut bench, 1, FieldTab::Data, "OFF").unwrap();
    assert_eq!(names(&bench), [Some("XTK"), None, Some("GS"), Some("DIS")]);
    bench.touch(Touch::Back).unwrap();
    assert!(matches!(bench.page(), PageView::Map(MapView::Shown(_))));
    for step in [MapTouch::Menu, MapTouch::UsualCorners] {
        touch(&mut bench, step).unwrap();
    }
    assert_eq!(names(&bench), ["GSL", "TRK", "GS", "DIS"].map(Some));
}

// Sec. 8.1.3
#[test]
fn only_the_last_corner_takes_a_page_or_a_function() {
    let mut bench = configuring();
    for corner in 0..3 {
        touch(&mut bench, MapTouch::Corner(corner)).unwrap();
        for tab in [FieldTab::Function, FieldTab::Page] {
            assert_eq!(bench.touch(Touch::Tab(tab)), REFUSED, "{corner}");
        }
        bench.touch(Touch::Back).unwrap();
    }
    put(&mut bench, 3, FieldTab::Page, "Flight Plan").unwrap();
    assert_eq!(names(&bench)[3], Some("Flight Plan"));
    bench.touch(Touch::Back).unwrap();
    touch(&mut bench, MapTouch::Corner(3)).unwrap();
    assert!(matches!(bench.page(), PageView::Planning(_)));
    bench.touch(Touch::Back).unwrap();
    assert!(matches!(bench.page(), PageView::Map(MapView::Shown(_))));
}

#[test]
fn a_value_in_a_corner_is_no_key_on_the_map() {
    let mut bench = mapping();
    for corner in 0..5 {
        assert_eq!(touch(&mut bench, MapTouch::Corner(corner)), REFUSED);
    }
    let mut bench = configuring();
    assert_eq!(touch(&mut bench, MapTouch::Corner(4)), REFUSED);
}

#[test]
fn a_safe_height_in_a_corner_is_asked_for() {
    let mut kept = memory();
    kept.settings.map.corners[1] = Field::Data(FieldData::MinimumSafeAltitude);
    assert!(Bench::of(kept, setup()).unit.shows_safe_heights());
    assert!(!Bench::new().unit.shows_safe_heights());
}
