//! The change of the needle to the localizer of an approach by itself.

use super::*;
use crate::demo::LOCALIZER_KHZ;
use crate::suite::nav::LocalizerSwitch;

/// The final fix lies so far west of the airport, nautical miles.
const FINAL_NM: f64 = 6.5;

/// On the way to the final fix of the approach by localizer, along its course.
fn on_vectors() -> Flier {
    let mut flier = Flier::at(270.0, FINAL_NM + 20.0, 90.0);
    flier.altitude_ft = 2_000.0;
    let tuned = RadioCommand::Active(TunerId::Nav(0), LOCALIZER_KHZ);
    flier.send(Command::Radio(tuned));
    flier.send(Command::Plan(PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: "I09".to_owned(),
        transition: None,
        activate: true,
    }));
    flier.fly(0.1);
    assert!(flier.suite.fms.on_vectors());
    flier
}

/// Sets the aircraft down `before_nm` before the final fix and `across_nm` beside the course.
fn put(flier: &mut Flier, before_nm: f64, across_nm: f64) -> NavSource {
    let on_course = FIELD.moved(270.0, FINAL_NM + before_nm);
    flier.at = on_course.moved(0.0, across_nm);
    flier.fly(0.1);
    flier.suite.nav.source
}

/// Navigator's guide, "ILS Approaches".
#[test]
fn the_needle_changes_on_the_way_to_the_final_fix_and_not_nearer_to_it() {
    let localizer = NavSource::Vloc(0);
    for (before_nm, across_nm, wanted) in [
        (15.5, 0.0, NavSource::Gps),
        (14.5, 0.0, localizer),
        (8.0, 1.3, NavSource::Gps),
        (8.0, 1.1, localizer),
        (8.0, -1.1, localizer),
        (2.2, 0.0, localizer),
        (1.8, 0.0, NavSource::Gps),
        (-1.0, 0.0, NavSource::Gps),
    ] {
        let mut flier = on_vectors();
        let found = put(&mut flier, before_nm, across_nm);
        assert_eq!(found, wanted, "{before_nm} {across_nm}");
    }
}

#[test]
fn once_past_the_place_for_it_the_crew_changes_the_needle() {
    let mut flier = on_vectors();
    put(&mut flier, 1.9, 0.0);
    let is_low = |f: &Flier| {
        assert_eq!(f.suite.nav.source, NavSource::Gps);
        f.at.distance_nm(FIELD) < 2.0
    };
    assert!(flier.fly_until(400.0, is_low));
    let show = |flier: &mut Flier, source| {
        flier.send(Command::Nav(NavCommand::Source(source)));
        flier.fly(1.0);
        flier.suite.nav.source
    };
    assert_eq!(show(&mut flier, NavSource::Vloc(0)), NavSource::Vloc(0));
    assert_eq!(show(&mut flier, NavSource::Gps), NavSource::Gps);
}

#[test]
fn what_the_crew_chooses_stays() {
    let mut flier = on_vectors();
    assert_eq!(put(&mut flier, 10.0, 0.0), NavSource::Vloc(0));
    flier.send(Command::Nav(NavCommand::Source(NavSource::Gps)));
    assert_eq!(flier.suite.nav.localizer_switch, LocalizerSwitch::ByHand);
    for before_nm in [9.0, 5.0, 2.5] {
        assert_eq!(put(&mut flier, before_nm, 0.0), NavSource::Gps);
    }
    // Another way in is another approach.
    flier.at = FIELD.moved(270.0, 30.0);
    flier.send(Command::Plan(PlanCommand::ActivateApproach));
    flier.fly(0.1);
    flier.send(Command::Plan(PlanCommand::VectorsToFinal));
    assert_eq!(put(&mut flier, 9.0, 0.0), NavSource::Vloc(0));
}

/// Navigator's guide, "CDI Scale Selection".
#[test]
fn a_navigator_that_is_set_to_manual_leaves_the_needle_to_the_crew() {
    let mut flier = on_vectors();
    flier.suite.fms.navigator.captures_localizer = false;
    for before_nm in [14.0, 8.0, 2.5] {
        assert_eq!(put(&mut flier, before_nm, 0.0), NavSource::Gps);
    }
    assert_eq!(flier.suite.nav.localizer_switch, LocalizerSwitch::Due);
    let localizer = NavSource::Vloc(0);
    flier.send(Command::Nav(NavCommand::Source(localizer)));
    assert_eq!(put(&mut flier, 2.2, 0.0), localizer);

    let mut flier = on_vectors();
    flier.suite.fms.navigator.captures_localizer = false;
    assert_eq!(put(&mut flier, 9.0, 0.0), NavSource::Gps);
    flier.suite.fms.navigator.captures_localizer = true;
    assert_eq!(put(&mut flier, 8.0, 0.0), localizer);
}
