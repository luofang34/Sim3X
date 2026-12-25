//! What the crew hears of its asking for a glide.

use super::*;
use crate::sensed::NavigatorLink;

/// What is said when `glide` is asked for.
fn answered(flier: &mut Flier, glide: GlideCommand) -> Vec<Sound> {
    let last = flier.suite.alerts.last_serial();
    ask(flier, glide).ok();
    let sounds = flier.suite.alerts.sounds_after(last);
    sounds.map(|(_, sound)| sound).collect()
}

/// The two ways to ask that are there whether a glide can be begun or not.
const HARD_KEYS: [(GlideControl, GlideCommand); 2] = [
    (GlideControl::Switch, Switch),
    (GlideControl::Keys, NavigatorKey),
];

fn fitted(control: GlideControl, above_ft: f64) -> Flier {
    let mut flier = silent(7.0, above_ft, 30.0);
    flier.suite.aircraft.navigators.emergency_glide = control;
    flier
}

#[test]
fn a_glide_that_begins_is_named_before_the_airport() {
    for (control, key) in HARD_KEYS {
        for command in [key, Activate] {
            let mut flier = fitted(control, 6_000.0);
            let heard = answered(&mut flier, command);
            let first = [Sound::GlideActive, Sound::AirportAt(at(2, 14))];
            assert_eq!(heard.get(..2), Some(first.as_slice()), "{command:?}");
            // Led on to another airport it has not begun anew.
            assert!(!said(&hear(&mut flier, 60.0)).contains(&Sound::GlideActive));
        }
    }
    let mut nowhere = silent(60.0, 3_000.0, 90.0);
    let heard = answered(&mut nowhere, Switch);
    assert_eq!(
        heard.get(..2),
        Some([Sound::GlideActive, Sound::NoAirports].as_slice())
    );
}

#[test]
fn whoever_asks_too_low_hears_why_there_is_none() {
    for (control, key) in HARD_KEYS {
        let mut low = fitted(control, 900.0);
        assert_eq!(answered(&mut low, key), [Sound::GlideTooLow], "{key:?}");
        // The button on the display is not offered then.
        assert_eq!(answered(&mut low, Activate), []);
        assert_eq!(low.suite.emergency_glide.active, None);
    }
}

#[test]
fn whoever_asks_while_something_is_missing_hears_that_there_is_none() {
    for (control, key) in HARD_KEYS {
        for above_ft in [900.0, 6_000.0] {
            let mut flier = fitted(control, above_ft);
            flier.standby = false;
            flier.fault = |sensed| sensed.attitude = None;
            flier.fly(0.5);
            // Higher up there would be none either.
            assert_eq!(answered(&mut flier, key), [Sound::GlideDisabled], "{key:?}");
            assert_eq!(answered(&mut flier, Activate), []);
        }
    }
}

#[test]
fn a_navigator_that_is_dead_says_nothing() {
    let mut flier = fitted(GlideControl::Switch, 6_000.0);
    flier.navigator = |sensed| sensed.navigator.link = NavigatorLink::Silent;
    flier.fly(0.5);
    assert_eq!(answered(&mut flier, Switch), []);
}
