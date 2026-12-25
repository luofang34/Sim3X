//! When the accelerometer takes the compass's place.

use sim3x_avionics::sensed::Sensed;
use sim3x_avionics::suite::settings::GMeterView;

use super::{Crew, faulty, full, hold_attitude, set_up};
use crate::unit::act::{Popup, Setup};

/// Whether the dial stands where the compass was. The letters of the card are gone then.
fn dial(crew: &Crew) -> bool {
    let [dial, card] = ["G UNITS", "W"].map(|word| crew.words(word).len());
    assert_eq!(dial + card, 1, "one of the two");
    dial == 1
}

fn load(sensed: &mut Sensed, g: f64) {
    if let Some(attitude) = &mut sensed.attitude {
        attitude.normal_g = g;
    }
}

/// Page 71: beyond +2.1 and -0.5 g, and beyond 65 degrees of bank, 30 of pitch up and 20 of
/// pitch down.
#[test]
fn the_accelerometer_comes_beyond_the_loads_and_the_attitudes_of_the_guide() {
    type Case = (fn(&mut Sensed), bool);
    let loads: [Case; 5] = [
        (|sensed| load(sensed, 2.05), false),
        (|sensed| load(sensed, 2.15), true),
        (|sensed| load(sensed, 0.0), false),
        (|sensed| load(sensed, -0.45), false),
        (|sensed| load(sensed, -0.55), true),
    ];
    for (index, (sensed, comes)) in loads.into_iter().enumerate() {
        assert_eq!(dial(&faulty(sensed)), comes, "{index}");
    }
    for (roll, pitch, comes) in [
        (0.0, 29.0, false),
        (0.0, 31.0, true),
        (0.0, -19.0, false),
        (0.0, -21.0, true),
    ] {
        let mut crew = full();
        hold_attitude(&mut crew, roll, pitch);
        assert_eq!(dial(&crew), comes, "{roll} {pitch}");
    }
    for (roll, comes) in [(64.0, false), (66.0, true), (-64.0, false), (-66.0, true)] {
        // The load of the turn itself does not call for it.
        let mut crew = faulty(|sensed| load(sensed, 1.0));
        hold_attitude(&mut crew, roll, 0.0);
        assert_eq!(dial(&crew), comes, "{roll}");
    }
}

/// Page 23: the three choices by their names, chosen in the window.
#[test]
fn the_accelerometer_is_off_or_automatic_or_always_there() {
    let mut crew = full();
    for (name, view, at_rest, loaded) in [
        ("On (Replace HSI)", GMeterView::On, true, true),
        ("Off", GMeterView::Off, false, false),
        ("Auto Display", GMeterView::Auto, false, true),
    ] {
        crew.open(Popup::Setup(Setup::Pfd));
        crew.set("G Meter", name);
        crew.unit.state.popups.clear();
        assert_eq!(crew.flier.suite.settings.pfd.g_meter, view);
        for (fault, shown) in [
            ((|_| {}) as fn(&mut Sensed), at_rest),
            (|sensed| load(sensed, 2.5), loaded),
        ] {
            crew.flier.fault = fault;
            crew.pass(0.2);
            assert_eq!(dial(&crew), shown, "{name}");
        }
    }
}

/// The figure of page 72 has both boxes over the dial.
#[test]
fn the_boxes_of_heading_and_course_stay_with_the_accelerometer() {
    let mut crew = full();
    let boxes = |crew: &Crew| ["HDG", "CRS"].map(|name| crew.words(name).len());
    let before = boxes(&crew);
    assert_eq!(before, [1, 1]);
    set_up(&mut crew, |pfd| pfd.g_meter = GMeterView::On);
    assert!(dial(&crew));
    assert_eq!(boxes(&crew), before);
}

/// Page 72, whose dial has the words `PRESS TO RESET`: a touch of it puts the marks of the
/// extremes back, whether it came by itself or stays.
#[test]
fn a_touch_of_the_dial_puts_its_marks_back() {
    for view in [GMeterView::On, GMeterView::Auto] {
        let mut crew = full();
        set_up(&mut crew, |pfd| pfd.g_meter = view);
        crew.flier.fault = |sensed| load(sensed, 3.0);
        crew.pass(0.2);
        crew.flier.fault = |sensed| load(sensed, 2.2);
        crew.pass(0.2);
        let most = |crew: &Crew| crew.flier.suite.flight.g_extremes.unwrap()[1];
        assert!((most(&crew) - 3.0).abs() < 1e-6);
        crew.finger(&[crew.words("PRESS TO RESET")[0].middle()]);
        crew.pass(0.2);
        assert!((most(&crew) - 2.2).abs() < 1e-6, "{view:?}");
        assert_eq!(dial(&crew), view == GMeterView::On, "{view:?}");
    }
}
