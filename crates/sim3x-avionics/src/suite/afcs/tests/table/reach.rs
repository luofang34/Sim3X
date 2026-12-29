//! How near a course, a path or an altitude must be, asked from both sides of the limit.

use super::approach::{approach, beside_localizer, inbound, switched};
use super::vertical::{descending, past_the_start};
use super::*;
use crate::demo::{STEP_S, antenna};
use crate::navdata::FixRole;
use crate::suite::fms::PlanSource;
use crate::suite::nav::VerticalKind;

/// Full scale of a station is ten degrees, and of a localizer two and a half: a dot is half
/// of it. Within one the key follows the course at once, beyond it the mode is armed.
#[test]
fn a_course_is_followed_at_once_within_one_dot() {
    for (off_deg, shows) in [
        (4, "AP | VOR | PIT [ALTS]"),
        (6, "AP | [VOR] ROL | PIT [ALTS]"),
        (-4, "AP | VOR | PIT [ALTS]"),
        (-6, "AP | [VOR] ROL | PIT [ALTS]"),
    ] {
        let mut flier = on_radial();
        flier.send(Command::Select(Select::TurnCourse(off_deg)));
        press(&mut flier, &[AfcsKey::Autopilot, AfcsKey::Navigation]);
        assert_eq!(status_box(&flier), shows, "{off_deg} degrees");
    }
    for (off_deg, shows) in [
        (1.1, "AP | LOC | PIT [ALTS]"),
        (1.4, "AP | [LOC] ROL | PIT [ALTS]"),
        (-1.1, "AP | LOC | PIT [ALTS]"),
        (-1.4, "AP | [LOC] ROL | PIT [ALTS]"),
    ] {
        let mut flier = on_localizer();
        flier.at = antenna().moved(270.0 + off_deg, 9.0);
        flier.fly(STEP_S);
        press(&mut flier, &[AfcsKey::Autopilot, AfcsKey::Navigation]);
        assert_eq!(status_box(&flier), shows, "{off_deg} degrees");
    }
}

/// Where the source has changed itself beside the localizer, the satellite course leads on as
/// far as the final approach fix, and no further.
#[test]
fn the_satellite_course_leads_to_the_final_fix_and_no_further() {
    let mut flier = inbound();
    press(
        &mut flier,
        &[AfcsKey::Autopilot, AfcsKey::Navigation, AfcsKey::Altitude],
    );
    flier.fault = beside_localizer;
    assert!(flier.fly_until(1_500.0, switched));
    let legs = flier.suite.fms.plan.legs.iter();
    let last = legs.clone().find(|leg| leg.role() == FixRole::Final);
    let fix = last.and_then(|leg| leg.place()).unwrap();
    let before_nm = flier.at.distance_nm(fix);
    assert!(before_nm > 1.0, "{before_nm}");
    until_lateral(&mut flier, 1_500.0, Lateral::Roll);
    assert_eq!(status_box(&flier), "AP | [LOC] GPS! ROL | ALT");
    let nm = flier.at.distance_nm(fix);
    assert!(nm < 0.3, "given up {nm} before the fix");
}

/// The glide slope is met miles beside the localizer and not followed. On a way to the
/// localizer below the slope first the one is captured and then the other.
#[test]
fn a_glide_slope_is_taken_only_after_its_localizer() {
    let up = |flier: &Flier| flier.suite.nav.vdi.and_then(|vdi| vdi.up);
    let mut beside = at_localizer(282.0, 7.5, 90.0);
    approach(&mut beside);
    assert!(up(&beside).is_some_and(|up| up > 0.2));
    assert!(beside.fly_until(120.0, |f| up(f).is_some_and(|up| up < 0.0)));
    assert_eq!(status_box(&beside), "AP | [LOC] ROL | ALT [GS]");

    let mut below = at_localizer(275.0, 10.0, 130.0);
    approach(&mut below);
    until_lateral(&mut below, 300.0, Lateral::Localizer);
    assert_eq!(status_box(&below), "AP | LOC* | ALT [GS]");
    assert!(up(&below).is_some_and(|up| up > 0.2));
    until_vertical(&mut below, 300.0, Vertical::Glideslope);
    assert_eq!(below.suite.afcs.lateral(), Some(Lateral::Localizer));
    assert_eq!(below.suite.afcs.vertical(), Some(Vertical::Glideslope));
}

/// The profile takes over only when the crew has left it room: a selected altitude well under
/// the aircraft. With none selected the descent stays armed past its start.
#[test]
fn a_descent_begins_with_a_selected_altitude_75_feet_below() {
    let mut enough = descent(4_920.0);
    until_vertical(&mut enough, 1_200.0, Vertical::Descent);
    assert_eq!(status_box(&enough), "AP | GPS | VNAV* [ALTS]");
    let mut none = descent(1_500.0);
    none.suite.selections.altitude_ft = None;
    past_the_start(&mut none);
    assert_eq!(status_box(&none), "AP | GPS | ALT [VNAV]");
}

/// The setting of the altimeter puts the aircraft above the path or below it.
#[test]
fn a_fast_descent_is_given_up_beyond_two_hundred_feet_from_its_path() {
    let shown = |off_inhg: f64, wanted_ft: core::ops::Range<f64>| {
        let mut flier = descending();
        flier.send(Command::Select(Select::Baro(29.92 + off_inhg)));
        flier.fly(0.1);
        let path = flier.suite.vnav.path.unwrap();
        let above_ft = path.above_ft.unwrap();
        assert!(wanted_ft.contains(&above_ft.abs()), "{above_ft}");
        flier.tas_kt = 175.0;
        flier.fly(0.2);
        status_box(&flier)
    };
    for sign in [1.0, -1.0] {
        assert_eq!(shown(sign * 0.17, 140.0..195.0), "AP | GPS | VNAV [ALTV]");
        let given_up = "AP | GPS | VNAV! PIT [ALTV] [VNAV]";
        assert_eq!(shown(sign * 0.25, 205.0..270.0), given_up);
    }
}

fn descend_to(flier: &mut Flier, altitude_ft: f64) {
    flier.send(Command::Vnav(VnavCommand::Set(Some(VnavProfile {
        waypoint: "BRAVO".to_owned(),
        rate_fpm: 500.0,
        altitude_ft,
        above_waypoint: false,
        before_nm: 0.0,
    }))));
}

/// Section 4 of 190-02291-02: a descent never climbs to its altitude, neither to one that was
/// above the aircraft from the start nor to one that is raised above it on the way down.
#[test]
fn a_descent_to_an_altitude_above_the_aircraft_is_never_flown() {
    let level: fn() -> Flier = || descent(1_500.0);
    for (from, flown_before) in [(level, false), (descending, true)] {
        let mut flier = from();
        let flown = |flier: &Flier| flier.suite.afcs.vertical() == Some(Vertical::Descent);
        assert_eq!(flown(&flier), flown_before);
        let begun_ft = flier.altitude_ft;
        descend_to(&mut flier, begun_ft + 600.0);
        // To beyond the waypoint it is for.
        while flier.suite.fms.leg.as_ref().map(|leg| leg.to.ident()) != Some("KTST") {
            flier.fly(1.0);
            assert!(!flown(&flier), "{flown_before}");
            assert!(flier.altitude_ft < begun_ft + 30.0, "{flown_before}");
        }
    }
}

/// Page 315: a glidepath needs an external navigator. The display goes on along the same
/// approach without one, though not down.
#[test]
fn the_plan_of_the_display_has_no_glidepath_to_arm() {
    let mut flier = Flier::at(270.0, 36.0, 90.0);
    flier.altitude_ft = 2_000.0;
    select_altitude(&mut flier, 5_000.0);
    load(&mut flier, "R09");
    flier.send(Command::Plan(PlanCommand::ActivateApproach));
    flier.fly(0.2);
    approach(&mut flier);
    assert_eq!(status_box(&flier), "AP | GPS | ALT [GP]");
    flier.navigator = |sensed| sensed.navigator.fix = None;
    flier.fly(11.0);
    assert_eq!(flier.suite.fms.source, PlanSource::Internal);
    press(&mut flier, &[AfcsKey::Approach]);
    flier.fly(0.1);
    assert_eq!(status_box(&flier), "AP | GPS | ALT");
    let vdi = flier.suite.nav.vdi;
    assert!(vdi.is_none_or(|vdi| vdi.kind != VerticalKind::Glidepath));
}
