//! The source of the needle, chosen by the crew or by the approach itself.

use super::*;
use crate::suite::nav::LocalizerSwitch;

/// On the way in to a localizer approach along its satellite course.
fn inbound() -> Flier {
    let mut flier = descent_to("I09");
    flier.send(Command::Vnav(VnavCommand::Set(None)));
    flier.altitude_ft = 2_000.0;
    flier.fly(0.1);
    flier
}

fn source_changes_itself(flier: &mut Flier) {
    let changed = |f: &Flier| f.suite.nav.source != NavSource::Gps;
    assert!(flier.fly_until(1_500.0, changed));
    assert_eq!(flier.suite.nav.localizer_switch, LocalizerSwitch::Automatic);
}

#[test]
fn the_source_the_crew_chose_stays_on_the_localizer_too() {
    let mut flier = inbound();
    press(
        &mut flier,
        &[AfcsKey::Autopilot, AfcsKey::Altitude, AfcsKey::Navigation],
    );
    source_changes_itself(&mut flier);
    until_lateral(&mut flier, 60.0, Lateral::Localizer);
    choose(&mut flier, NavSource::Gps);
    flier.fly(0.1);
    assert_eq!(status_box(&flier), "AP | LOC! ROL | ALT", "p. 322");
    press(&mut flier, &[AfcsKey::Navigation]);
    for _ in 0..120 {
        flier.fly(1.0);
        let right = flier.suite.sensed.nav[0]
            .as_ref()
            .map(|signal| &signal.guidance);
        assert!(right.is_some(), "the localizer is received all the time");
        assert_eq!(flier.suite.nav.source, NavSource::Gps, "p. 322");
        assert_eq!(flier.suite.afcs.lateral(), Some(Lateral::Gps));
        assert_eq!(flier.suite.afcs.lateral_armed(), None);
    }
    // The same source chosen once more changes nothing.
    let before = flier.suite.afcs.clone();
    choose(&mut flier, NavSource::Gps);
    assert_eq!(flier.suite.afcs, before);
}

#[test]
fn every_approach_brings_its_localizer_again() {
    let mut flier = inbound();
    press(
        &mut flier,
        &[AfcsKey::Autopilot, AfcsKey::Altitude, AfcsKey::Navigation],
    );
    for approach in ["first", "second"] {
        source_changes_itself(&mut flier);
        until_lateral(&mut flier, 60.0, Lateral::Localizer);
        assert_eq!(status_box(&flier), "AP | LOC* | ALT", "p. 322, {approach}");
        // Round again to the first fix, on satellites.
        flier.at = FIELD.moved(270.0, 34.0);
        flier.fly(0.1);
        flier.send(Command::Plan(PlanCommand::ActivateApproach));
        choose(&mut flier, NavSource::Gps);
        flier.fly(0.2);
        assert_eq!(flier.suite.nav.localizer_switch, LocalizerSwitch::Due);
        press(&mut flier, &[AfcsKey::Navigation]);
        flier.fly(11.0);
        assert_eq!(status_box(&flier), "AP | GPS | ALT", "after the {approach}");
    }
}

#[test]
fn an_in_scale_localizer_on_another_frequency_cannot_take_over() {
    let mut flier = inbound();
    press(
        &mut flier,
        &[AfcsKey::Autopilot, AfcsKey::Altitude, AfcsKey::Navigation],
    );
    flier.fault = |sensed| {
        if let Some(signal) = &mut sensed.nav[0] {
            signal.khz = 109_500;
        }
    };
    let received =
        |f: &Flier| f.suite.fms.approach_guidance().is_some() && f.suite.sensed.nav[0].is_some();
    assert!(flier.fly_until(1500.0, received));
    flier.fly(1.0);
    assert_eq!(flier.suite.nav.source, NavSource::Gps);
    assert_eq!(flier.suite.nav.localizer_switch, LocalizerSwitch::Due);
    flier.fault = |_| {};
    flier.fly(1.0);
    assert_eq!(flier.suite.nav.localizer_switch, LocalizerSwitch::Automatic);
}
