//! The screen that is cleaned (190-01004-03 Rev. P, sec. 14.7).

use super::plan::REFUSED;
use super::*;

fn cleaning() -> Bench {
    let mut bench = Bench::new();
    bench.touch(Touch::Home(HomeKey::Utilities)).unwrap();
    let key = UtilityTouch::Key(UtilityKey::CleanScreen);
    bench.touch(Touch::Utility(key)).unwrap();
    bench
}

fn is_cleaned(bench: &Bench) -> bool {
    bench.unit.screen() == Some(Screen::Cleaning)
}

// Fig. 14-48
#[test]
fn a_cloth_on_the_screen_does_nothing_until_home_is_pressed() {
    let mut bench = cleaning();
    assert!(is_cleaned(&bench));
    for touch in [
        Touch::Anywhere,
        Touch::Back,
        Touch::Messages,
        Touch::ActiveWindow,
        Touch::StandbyWindow,
        Touch::Home(HomeKey::Map),
        Touch::Drag(3),
    ] {
        assert_eq!(bench.touch(touch), REFUSED, "{touch:?}");
    }
    assert!(is_cleaned(&bench));
    bench.press(Key::Home).unwrap();
    assert!(bench.is_home());
    bench.touch(Touch::Home(HomeKey::Utilities)).unwrap();
}

/// Assumed: what the crew would see at once goes on, and the rest waits.
#[test]
fn the_volume_can_be_set_meanwhile_and_no_frequency() {
    let mut bench = cleaning();
    let before = bench.unit.memory().radios;
    for knob in [Knob::Large, Knob::Small] {
        assert_eq!(bench.turn(knob, 1), REFUSED, "{knob:?}");
    }
    for key in [Key::SmallKnob, Key::DirectTo] {
        assert_eq!(bench.press(key), REFUSED, "{key:?}");
    }
    assert_eq!(bench.unit.memory().radios, before);
    bench.turn(Knob::Volume, -3).unwrap();
    assert_ne!(bench.unit.memory().radios, before);
    assert!(is_cleaned(&bench));
}

#[test]
fn a_unit_that_starts_again_can_be_touched() {
    let mut bench = cleaning();
    bench.lose_supply();
    bench.inputs = healthy();
    bench.wait(STEP_S);
    assert!(matches!(bench.unit.screen(), Some(Screen::Start(_))));
    bench.touch(Touch::Anywhere).unwrap();
    assert!(matches!(bench.unit.screen(), Some(Screen::Page(_))));
}
