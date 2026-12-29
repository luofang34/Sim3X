//! The window of the autopilot.

use sim_glass::{Point, Rect, Theme};

use super::crew::Crew;
use super::painted::Shape;
use crate::unit::Key;
use crate::unit::act::{Act, Popup};
use sim3x_avionics::command::Command;
use sim3x_avionics::suite::afcs::AfcsKey;

/// The buttons in the figure on page 298, row by row. This aircraft has no yaw damper.
const ROWS: [&[(&str, AfcsKey)]; 4] = [
    &[
        ("AP", AfcsKey::Autopilot),
        ("FD", AfcsKey::Director),
        ("ESP", AfcsKey::Protection(false)),
        ("LVL", AfcsKey::Level),
    ],
    &[
        ("HDG", AfcsKey::Heading),
        ("TRK", AfcsKey::Track),
        ("NAV", AfcsKey::Navigation),
        ("APPR", AfcsKey::Approach),
    ],
    &[
        ("IAS", AfcsKey::Airspeed),
        ("ALT", AfcsKey::Altitude),
        ("VS", AfcsKey::VerticalSpeed),
        ("VNAV", AfcsKey::Descent),
    ],
    &[
        ("Nose Up", AfcsKey::Wheel(1)),
        ("Nose Down", AfcsKey::Wheel(-1)),
    ],
];

/// The middle of the title.
fn title(crew: &Crew) -> Point {
    let titles = crew.words("Automatic Flight Control System");
    assert_eq!(titles.len(), 1);
    titles[0].middle()
}

/// Where the word on a button of the window is lettered.
fn at(crew: &Crew, name: &str) -> Point {
    let last = name.split(' ').next_back().unwrap();
    let title = title(crew);
    let mut words = crew.words(last);
    words.retain(|word| {
        let place = word.middle();
        (place.x - title.x).abs() < 250.0 && place.y > title.y
    });
    let [word] = &words[..] else {
        panic!("{last}: {words:?}");
    };
    word.middle()
}

/// Pages 285, 297 and 298.
#[test]
fn the_window_is_reached_from_the_main_menu_and_looks_like_its_figure() {
    let mut crew = Crew::aboard();
    crew.key(Key::Menu);
    crew.key(Key::Menu);
    let controls = |act: &Act| *act == Act::Instead(Popup::ModeController);
    assert!(crew.is_called(controls, "Flight Controls"));
    crew.tap_on(controls);
    // Along a plan without an approach, as in the figure.
    crew.flier.send(Command::Afcs(AfcsKey::Director));
    crew.flier.send(Command::Afcs(AfcsKey::Navigation));
    crew.pass(0.1);
    let mut above = title(&crew).y;
    for row in ROWS {
        let places: Vec<Point> = row.iter().map(|(name, _)| at(&crew, name)).collect();
        assert!(
            places
                .iter()
                .all(|place| (place.y - places[0].y).abs() < 1.0)
        );
        assert!(
            places.windows(2).all(|pair| pair[0].x < pair[1].x),
            "{row:?}"
        );
        assert!(places[0].y > above + 40.0, "{row:?}");
        above = places[0].y;
        for ((name, key), place) in row.iter().zip(places) {
            let hits = crew.unit.hits.iter().rev();
            let mut hits = hits.filter(|hit| hit.rect.contains(place));
            let button = hits.next().map(|hit| &hit.action);
            let dim = ["APPR", "VNAV"].contains(name);
            assert_eq!(
                button == Some(&Act::Send(Command::Afcs(*key))),
                !dim,
                "{name}"
            );
        }
    }
    for (name, over) in [("Nose Up", "IAS"), ("Nose Down", "ALT")] {
        assert!(
            (at(&crew, name).x - at(&crew, over).x).abs() < 1.0,
            "{name}"
        );
    }
    // A rule beneath the first row and one beneath the second.
    let middle = title(&crew).x;
    for (row, next) in [("AP", "HDG"), ("HDG", "IAS")] {
        let (from, to) = (at(&crew, row).y, at(&crew, next).y);
        let mut rules = crew.painted();
        rules.retain(|mark| {
            mark.shape == Shape::Stroke && mark.colour == sim_glass::Rgba8::rgb(171, 171, 171)
        });
        rules.retain(|mark| {
            let [left, right] = [mark.at[0], mark.at[1]];
            let across = right.x - middle > 150.0 && middle - left.x > 150.0;
            across && left.y == right.y && left.y > from && left.y < to
        });
        assert_eq!(rules.len(), 1, "{row}");
    }
}

/// The names of the buttons with a green bar beneath them.
fn lit(crew: &Crew) -> Vec<&'static str> {
    let names = ROWS.into_iter().take(3).flatten().map(|(name, _)| *name);
    let lit = names.filter(|name| {
        let place = at(crew, name);
        let under = Rect::new(place.x - 35.0, place.y, 70.0, 45.0);
        let mut bars = crew.painted_in(under, Theme::LAMP[0]);
        bars.retain(|mark| mark.shape == Shape::Filled);
        !bars.is_empty()
    });
    lit.collect()
}

/// Pages 285 and 298: a green bar beneath what is on. A second touch of the button of the
/// protection puts it off, and a third on again.
#[test]
fn a_green_bar_is_beneath_what_is_on() {
    let mut crew = Crew::aboard();
    crew.open(Popup::ModeController);
    for (key, wanted) in [
        (None, &["ESP"][..]),
        (Some(AfcsKey::Director), &["FD", "ESP"]),
        (Some(AfcsKey::Autopilot), &["AP", "FD", "ESP"]),
        (Some(AfcsKey::Protection(false)), &["AP", "FD"]),
        (Some(AfcsKey::Protection(true)), &["AP", "FD", "ESP"]),
        (Some(AfcsKey::Heading), &["AP", "FD", "ESP", "HDG"]),
        (Some(AfcsKey::Track), &["AP", "FD", "ESP", "TRK"]),
        (Some(AfcsKey::Navigation), &["AP", "FD", "ESP", "NAV"]),
        (Some(AfcsKey::Airspeed), &["AP", "FD", "ESP", "NAV", "IAS"]),
        (Some(AfcsKey::Altitude), &["AP", "FD", "ESP", "NAV", "ALT"]),
        (
            Some(AfcsKey::VerticalSpeed),
            &["AP", "FD", "ESP", "NAV", "VS"],
        ),
        (Some(AfcsKey::Level), &["AP", "FD", "ESP", "LVL"]),
    ] {
        if let Some(key) = key {
            crew.tap(&Act::Send(Command::Afcs(key)));
        }
        assert_eq!(lit(&crew), wanted, "{key:?}");
    }
}
