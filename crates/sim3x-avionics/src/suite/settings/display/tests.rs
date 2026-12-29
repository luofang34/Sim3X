use super::*;

const NOON: f32 = 20_000.0;
const DUSK: f32 = 30.0;
const NIGHT: f32 = 0.01;

/// What follows the photocell looks the same to the crew at every hour, though it gives off a
/// twentieth of its light at night.
#[test]
fn the_eye_gets_used_to_the_dark_as_the_photocell_does() {
    for lux in [NOON, DUSK, NIGHT] {
        let light = DisplaySetup::by_photocell(lux);
        assert_eq!(DisplaySetup::seen(light, Some(lux)), 1.0, "{lux} lx");
    }
    assert_eq!(DisplaySetup::by_photocell(NIGHT), DisplaySetup::DIMMEST);
}

/// A backlight that was turned down by hand for the night cannot be read by day.
#[test]
fn a_backlight_set_by_hand_looks_darker_the_lighter_it_is() {
    let seen = |lux| DisplaySetup::seen(0.1, Some(lux));
    assert_eq!(seen(NOON), 0.1);
    assert!((0.1..1.0).contains(&seen(DUSK)));
    assert_eq!(seen(NIGHT), 1.0);
    assert_eq!(DisplaySetup::seen(0.1, None), 0.1, "nobody tells of it");
    assert_eq!(DisplaySetup::seen(0.0, Some(NIGHT)), 0.0, "it is off");
}
