//! The pages of the system against the figures of the guide, 190-01004-03 Rev. P.

use sim_glass::{Point, Rect, Theme};
use sim3x_navigator::{HomeKey, Provider, Setting, SubKey, Switch, SystemKey, Touch};

use super::bench::Bench;
use super::planning::press;
use super::{Ink, ink, touched};

/// A unit on the page behind `key`.
fn on(key: SystemKey) -> Bench {
    let mut bench = Bench::new();
    press(&mut bench, Touch::Home(HomeKey::System));
    press(&mut bench, Touch::System(key));
    bench
}

fn middle(page: &Ink, word: &str) -> Point {
    page.word(word).over.centre()
}

/// `words` stand under each other, each as far below the one before.
fn stand_in_a_column(page: &Ink, words: &[&str]) {
    let at: Vec<Point> = words.iter().map(|word| middle(page, word)).collect();
    let pitch = at[1].y - at[0].y;
    assert!(pitch > 0.0, "{words:?}");
    for (one, next) in at.iter().zip(&at[1..]) {
        assert!((next.x - one.x).abs() < 0.6, "{words:?}: {at:?}");
        assert!((next.y - one.y - pitch).abs() < 0.6, "{words:?}: {at:?}");
    }
}

// Fig. 15-41 and 15-44.
#[test]
fn the_units_are_a_list_of_wide_keys_of_which_three_are_in_view() {
    let mut bench = on(SystemKey::Units);
    let names = [
        "Altitude/Vertical Speed",
        "Distance/Speed",
        "Fuel",
        "Magnetic Variation",
        "NAV Angle",
        "Position Format",
        "Pressure",
        "Temperature",
    ];
    for (first, in_view) in names.windows(3).enumerate() {
        let page = ink(&bench);
        assert!(page.says("System - Units"));
        stand_in_a_column(&page, in_view);
        for (nth, name) in names.iter().enumerate() {
            let is_in_view = (first..first + 3).contains(&nth);
            assert_eq!(page.says(name), is_in_view, "{name} from {first}");
        }
        if first < 5 {
            press(&mut bench, Touch::Down);
        }
    }
    let at = middle(&ink(&bench), "Temperature");
    let screen = bench.unit.screen().unwrap();
    let key = Touch::Setting(Setting::Temperature);
    for x in [at.x - 120.0, at.x + 120.0] {
        assert_eq!(touched(&screen, [x, at.y]), Some(key), "it is wide");
    }
}

// Fig. 15-7.
#[test]
fn the_providers_are_a_list_in_one_column() {
    let mut bench = on(SystemKey::GpsStatus);
    press(&mut bench, Touch::Sub(SubKey::Providers));
    let page = ink(&bench);
    assert!(page.says("SBAS Providers"));
    stand_in_a_column(&page, &["WAAS", "EGNOS", "MSAS"]);
    assert!(!page.says("GAGAN"));
    press(&mut bench, Touch::Down);
    press(&mut bench, Touch::Switch(Switch::Provider(Provider::Gagan)));
    stand_in_a_column(&ink(&bench), &["EGNOS", "MSAS", "GAGAN"]);
}

// Fig. 15-9.
#[test]
fn each_connected_unit_has_a_row_with_its_state_behind_a_line() {
    let page = ink(&on(SystemKey::ExternalUnits));
    assert!(!page.says("System - External LRUs"));
    let (title, heading) = (middle(&page, "External LRUs"), middle(&page, "Status"));
    assert!((title.y - heading.y).abs() < 0.6 && title.x < heading.x);
    let rows = ["Display", "Second radio"].map(|name| page.word(name).over);
    let marks = [Theme::GREEN, Theme::RED];
    for (row, colour) in rows.into_iter().zip(marks) {
        let beside = |over: &Rect| (over.centre().y - row.centre().y).abs() < 12.0;
        let mut signs = page.strokes.iter().filter(|it| it.colour == colour);
        let sign = signs.find(|it| beside(&it.over)).unwrap();
        assert!((sign.over.centre().x - heading.x).abs() < 4.0);
        let is_line = |over: &Rect| over.w < 3.0 && over.h > 40.0 && beside(over);
        let mut lines = page.strokes.iter().filter(|it| is_line(&it.over));
        assert!(lines.any(|it| (row.right()..sign.over.x).contains(&it.over.x)));
    }
}
