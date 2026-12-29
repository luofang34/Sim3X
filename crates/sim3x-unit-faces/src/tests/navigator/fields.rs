//! The values that the crew can have in a field (190-01004-03 Rev. P, table 1-1).

use sim_glass::{Rgba8, Theme};
use sim3x_lines::{Direction, Guidance as Signal, NavChannel, NavSignal, StationIdent};
use sim3x_navigator::{
    FieldData, FieldTab, GuidanceTouch, HomeKey, Sensors, Setting, SystemKey, Touch,
};

use super::super::ink::Ink;
use super::bench::Bench;
use super::planning::press;
use super::route::leg;
use super::{Shots, ink};

/// The values that stand on the page with the guidance, row by row.
const CHOSEN: [&str; 6] = ["XTK", "TKE", "B/D APT", "NAV/COM", "VOR/LOC", "ACTV WPT"];

fn guide(bench: &mut Bench, touch: GuidanceTouch) {
    press(bench, Touch::Guidance(touch));
}

fn choose(bench: &mut Bench, place: usize, name: &str) {
    guide(bench, GuidanceTouch::Field(place));
    press(bench, Touch::Tab(FieldTab::Data));
    let nth = FieldData::ALL.iter().position(|data| data.as_str() == name);
    press(bench, Touch::Choice(nth.unwrap()));
}

/// Further ones, with the air that the display tells of.
const OTHERS: [&str; 4] = ["OAT (static)", "OAT (total)", "Wind", "OFF"];

fn chosen(names: &[&str]) -> Bench {
    let mut bench = Bench::new();
    let channel = NavChannel::new(110_300).unwrap();
    bench.inputs.nav_received = Some(NavSignal {
        channel,
        ident: StationIdent::new("ISLE").ok(),
        guidance: Signal::Vor {
            radial: Direction::new(312.0).unwrap(),
        },
        distance: None,
    });
    bench.inputs.sensors = Sensors {
        static_c: Some(-0.4),
        total_c: Some(9.0),
        true_kt: Some(100.0),
        ..Sensors::NONE
    };
    press(&mut bench, Touch::Home(HomeKey::DefaultNavigation));
    guide(&mut bench, GuidanceTouch::Menu);
    guide(&mut bench, GuidanceTouch::Configure);
    for (place, name) in names.iter().enumerate() {
        choose(&mut bench, place, name);
    }
    bench.wait(10.0);
    bench
}

pub(super) fn shots() -> Shots {
    let both = [("chosen", &CHOSEN[..]), ("others", &OTHERS[..])];
    let shots = both.into_iter().flat_map(|(name, names)| {
        let keys = chosen(names);
        let mut page = keys.clone();
        press(&mut page, Touch::Back);
        [(name.to_owned(), page), (format!("{name}_keys"), keys)]
    });
    shots
        .map(|(name, bench)| (format!("fields_{name}"), bench))
        .collect()
}

/// The bench is 0.2 NM to the right of its line, goes to the left of the desired track, and is
/// 46.7 NM from its airport, with 105 degrees true where the variation is 15 to the east.
const WRITTEN: [&str; 6] = [
    "0.20 NM R",
    "74\u{b0} L",
    "090\u{b0} 46.7 NM",
    "110.30 118.00",
    "ISLE 312\u{b0}",
    "KTTD",
];

/// It is cyan on a key and white on the page itself.
fn stands_once(page: &Ink, word: &str, colour: Rgba8) {
    let all = page.words.iter().filter(|one| one.text == word);
    let colours: Vec<_> = all.map(|one| one.colour).collect();
    assert_eq!(colours, [colour], "{word}");
}

#[test]
fn the_values_stand_whole_on_the_page_and_on_its_keys() {
    let mut bench = chosen(&CHOSEN);
    for word in WRITTEN {
        stands_once(&ink(&bench), word, Theme::CYAN);
    }
    press(&mut bench, Touch::Back);
    let [values @ .., _] = WRITTEN;
    for word in values {
        stands_once(&ink(&bench), word, Theme::WHITE);
    }
}

#[test]
fn the_temperatures_and_the_wind_stand_in_the_units_of_the_crew() {
    let mut bench = chosen(&OTHERS);
    let page = ink(&bench);
    // It goes to 359.7 degrees with 118 knots and points to 105 with 100.
    let [ground, nose] = [359.7_f64, 105.0].map(f64::to_radians);
    let north = 118.0 * ground.cos() - 100.0 * nose.cos();
    let east = 118.0 * ground.sin() - 100.0 * nose.sin();
    let from = (east.atan2(north).to_degrees() + 180.0 - 15.0).rem_euclid(360.0);
    let wind = format!("{from:03.0}\u{b0} {:.0} KT", north.hypot(east));
    for word in ["0\u{b0}C", "9\u{b0}C", &wind] {
        stands_once(&page, word, Theme::CYAN);
    }
    for touch in [
        Touch::Back,
        Touch::Back,
        Touch::Home(HomeKey::System),
        Touch::System(SystemKey::Units),
        Touch::Drag(5),
        Touch::Setting(Setting::Temperature),
        Touch::Choice(1),
        Touch::Back,
        Touch::Back,
        Touch::Home(HomeKey::DefaultNavigation),
    ] {
        press(&mut bench, touch);
    }
    for word in ["31\u{b0}F", "48\u{b0}F"] {
        stands_once(&ink(&bench), word, Theme::WHITE);
    }
}

/// A side is told only of what is written as more than nothing.
#[test]
fn what_is_on_its_line_is_on_no_side_of_it() {
    let mut bench = chosen(&CHOSEN);
    let mut leg = leg();
    let guidance = leg.guidance.as_mut().unwrap();
    guidance.across_nm = Some(-0.004);
    guidance.track = Direction::new(0.1).unwrap();
    bench.inputs.leg = Some(leg);
    bench.wait(0.25);
    for word in ["0.00 NM", "0\u{b0}"] {
        stands_once(&ink(&bench), word, Theme::CYAN);
    }
}
