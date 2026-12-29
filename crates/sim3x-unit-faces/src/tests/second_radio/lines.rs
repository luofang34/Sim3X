//! The pages of the tabs Setup and System on the screen.

use sim3x_second_radio::{Edition, Text};

use super::*;

/// The page that is the `item` on `tab`, both counted from zero, on a unit that is told
/// everything.
fn page(tab: i32, item: i32) -> Bench {
    let setup = Setup {
        has_shortcuts: true,
        ..Setup::default()
    };
    let mut bench = Bench::new();
    bench.unit = SecondRadio::remembered(bench.unit.memory(), setup);
    bench
        .told(|inputs| {
            inputs.cockpit_light = Some(0.62);
            let [cycle, region, effective, expires] =
                ["2611", "USA", "26-NOV-2026", "24-DEC-2026"].map(|text| Text::new(text).unwrap());
            inputs.edition = Some(Edition {
                cycle,
                region,
                effective,
                expires,
            });
        })
        .pressed(Key::Menu)
        .act(&[Action::Outer(tab), Action::Inner(item)])
        .pressed(Key::DoubleKnob)
}

pub(super) fn shots() -> Vec<(&'static str, Bench)> {
    let mut stuck = Bench::new().told(|inputs| inputs.talk[0] = true);
    stuck.wait(31.0);
    vec![
        (
            "second_radio_setup",
            Bench::new().pressed(Key::Menu).act(&[Action::Outer(1)]),
        ),
        (
            "second_radio_system",
            Bench::new().pressed(Key::Menu).act(&[Action::Outer(2)]),
        ),
        ("second_radio_soft_keys", page(1, 1)),
        ("second_radio_units", page(1, 2)),
        ("second_radio_backlight", page(2, 1)),
        ("second_radio_database", page(2, 2)),
        ("second_radio_system_info", page(2, 3)),
        ("second_radio_com_status", page(2, 4)),
        ("second_radio_message", stuck),
    ]
}

/// What the unit is not told is grey dashes.
#[test]
fn a_line_without_a_value_has_dashes() {
    let ink = page(2, 4).ink();
    assert!(ink.says("RX Noise") && ink.says("10 W"));
    assert_eq!(ink.word("---").colour, Theme::DISABLED);
    let ink = page(2, 2).ink();
    assert!(ink.says("26-NOV-2026") && !ink.says("---"));
}

/// The picture is as light as the unit makes it.
#[test]
fn the_light_of_the_unit_is_that_of_its_picture() {
    let brightness = |bench: &Bench| {
        let frame = faces().of_second_radio(&bench.unit).unwrap();
        frame.unwrap().brightness
    };
    let dim = brightness(&page(2, 1));
    let light = brightness(&page(2, 1).act(&[Action::Inner(20)]));
    assert!(light > dim, "{light} after {dim}");
}
