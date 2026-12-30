//! Whole approaches flown by the autopilot along the legs of the external navigator's plan.

mod reversal;

use super::{modes, press};
use crate::command::{Command, RadioCommand, Select, TunerId};
use crate::demo::{FIELD, FIELD_FT, Flier, LOCALIZER_KHZ, World};
use crate::earth::{LatLon, wrap_180};
use crate::legs::Segment;
use crate::navdata::FixRole;
use crate::suite::afcs::{AfcsKey, Lateral, Vertical};
use crate::suite::fms::tests::steering::at_navigator;
use crate::suite::fms::{Mark, Phase, PlanCommand, Stroke};
use crate::suite::nav::NavSource;
use alloc::borrow::ToOwned;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// Where the wind blows to, knots.
const WINDS: [[f64; 2]; 3] = [[0.0, 0.0], [18.0, -9.0], [-14.0, 14.0]];

/// A way in: its transition, where the aircraft comes from, and the legs up to the final
/// approach fix.
type WayIn = (&'static str, [f64; 3], &'static [&'static str]);

const WAYS_IN: [WayIn; 3] = [
    ("INTER", [250.0, 18.0, 60.0], &["TF INTER", "HF INTER"]),
    ("FINAL", [300.0, 14.0, 150.0], &["TF FINAL", "PI FINAL"]),
    ("NORTH", [330.0, 18.0, 200.0], &["TF NORTH", "AF INTER"]),
];

/// One leg as it was flown.
#[derive(Debug, Default)]
struct Seen {
    leg: String,
    /// Farthest off its line once that had been met, nautical miles.
    off_nm: f64,
    bank_deg: f64,
    /// The plan waited for the crew on it.
    suspended: bool,
}

/// An aircraft at `from`, a bearing, a distance and a heading, with the approach `key`
/// activated and the autopilot along the plan.
pub(super) fn begun(
    key: &str,
    transition: &str,
    [deg, nm, heading]: [f64; 3],
    wind: [f64; 2],
) -> Flier {
    let mut flier = Flier::at(deg, nm, heading);
    flier.world = World::coded();
    flier.wind = wind;
    flier.altitude_ft = 2_000.0;
    let approach = PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: key.to_owned(),
        transition: Some(transition.to_owned()),
        activate: true,
    };
    flier.ask(at_navigator(approach)).unwrap();
    flier.fly(0.1);
    press(&mut flier, AfcsKey::Autopilot);
    press(&mut flier, AfcsKey::Navigation);
    press(&mut flier, AfcsKey::Altitude);
    flier
}

/// The leg being flown, by its letters and its fix.
fn leg(flier: &Flier) -> String {
    let to = &flier.suite.fms.leg.as_ref().unwrap().to;
    let letters = to.leg().code().letters();
    format!("{letters} {}", to.ident()).trim_end().to_owned()
}

/// Flies until `done`, and tells what was seen on each leg.
fn flown(flier: &mut Flier, seconds: f64, done: impl Fn(&Flier) -> bool) -> Vec<Seen> {
    let mut seen: Vec<Seen> = Vec::new();
    let mut is_on_line = false;
    for _ in 0..(seconds * 10.0) as u32 {
        flier.fly(0.1);
        let now = leg(flier);
        if seen.last().is_none_or(|last| last.leg != now) {
            seen.push(Seen {
                leg: now,
                ..Seen::default()
            });
        }
        let last = seen.last_mut().unwrap();
        let way = flier.suite.fms.guidance.unwrap();
        let across_nm = way.across_nm;
        // The turn onto the first line is not yet along it.
        let off_deg = wrap_180(flier.suite.sensed.gps.unwrap().track_deg - way.course_deg);
        is_on_line |= across_nm.is_some_and(|nm| nm.abs() < 0.01) && off_deg.abs() < 3.0;
        if is_on_line {
            last.off_nm = last.off_nm.max(across_nm.unwrap_or(0.0).abs());
        }
        last.bank_deg = last.bank_deg.max(flier.roll_deg.abs());
        last.suspended |= flier.suite.fms.is_suspended();
        if done(flier) {
            return seen;
        }
    }
    panic!("not done after {seconds} s: {seen:?}");
}

fn at_missed_point(flier: &Flier) -> bool {
    let leg = flier.suite.fms.leg.as_ref().unwrap();
    leg.to.role() == FixRole::MissedApproachPoint && flier.suite.fms.is_suspended()
}

fn climb(flier: &mut Flier) {
    flier.send(Command::Select(Select::Altitude(2_500.0)));
    press(flier, AfcsKey::Wheel(8));
    flier.thrust += 1.6;
}

fn legs(seen: &[Seen]) -> Vec<&str> {
    seen.iter().map(|seen| seen.leg.as_str()).collect()
}

#[test]
fn an_approach_is_flown_from_its_first_fix_to_the_hold_behind_the_missed_approach() {
    for wind in WINDS {
        for (transition, from, way_in) in WAYS_IN {
            let mut flier = begun("R09Y", transition, from, wind);
            let mut seen = flown(&mut flier, 2_000.0, at_missed_point);
            flier.fly(5.0);
            flier.ask(at_navigator(PlanCommand::Resume)).unwrap();
            // Twice round the hold.
            let rounds = 2.0 * 4.0 * 60.0 * 2.0;
            seen.extend(flown(&mut flier, 1_000.0, |f| {
                f.suite.fms.navigator.flown.is_holding()
            }));
            let begun_s = flier.uptime_s;
            seen.extend(flown(&mut flier, 2.0 * rounds, |f| {
                f.uptime_s > begun_s + rounds
            }));
            let told = format!("{transition} {wind:?}");
            let mut expected = way_in.to_vec();
            expected.extend(["CF FINAL", "TF STEPD", "TF RW09"]);
            // Above the height the climb ends at the heading follows at once.
            expected.extend(["VI", "CF MISSN", "HM MISSN", "HM MISSN"]);
            assert_eq!(legs(&seen), expected, "{told}");
            for seen in &seen {
                assert!(seen.off_nm < 0.1, "{told}: {seen:?}");
                assert!(seen.bank_deg < 26.0, "{told}: {seen:?}");
                let waits = ["TF RW09", "HM MISSN"].contains(&seen.leg.as_str());
                assert_eq!(seen.suspended, waits, "{told}: {seen:?}");
            }
            // Once round, only the pattern is left on the map.
            let lines = flier.suite.plan_lines();
            let holding = lines.iter().find(|line| line.is_active).unwrap();
            let is_round = |stroke: &Stroke| {
                stroke.phase == Phase::Active && matches!(stroke.mark, Mark::Arrows | Mark::Inbound)
            };
            assert!(holding.strokes.iter().all(is_round) && holding.strokes.len() == 2);
            let hold = crate::demo::point("", crate::navdata::PointKind::Fix, 59.0, 11.7).at;
            assert!(flier.at.distance_nm(hold) < 6.5, "{told}");
        }
    }
}

/// How far `at` is from the nearest of `pieces`, nautical miles.
fn off_nm(pieces: &[Segment], at: LatLon) -> f64 {
    let off = pieces.iter().map(|piece| {
        let place = piece.locate(at);
        let beyond = (place.along_nm - piece.length_nm()).max(-place.along_nm);
        place.across_nm.abs().max(beyond)
    });
    off.fold(f64::INFINITY, f64::min)
}

#[test]
fn the_way_drawn_ahead_is_the_way_that_is_flown() {
    for wind in WINDS {
        for (transition, from, _) in WAYS_IN {
            let told = format!("{transition} {wind:?}");
            let mut flier = begun("R09Y", transition, from, wind);
            // On the way to the first fix, before any of the turns.
            flier.fly(100.0);
            let drawn = flier.suite.plan_lines();
            let ways: Vec<Segment> = drawn
                .iter()
                .flat_map(|line| &line.strokes)
                .flat_map(|stroke| stroke.pieces.clone())
                .collect();
            let mut worst_nm = 0.0_f64;
            for _ in 0..20_000 {
                flier.fly(0.1);
                worst_nm = worst_nm.max(off_nm(&ways, flier.at));
                if at_missed_point(&flier) {
                    break;
                }
            }
            assert!(at_missed_point(&flier), "{told}");
            assert!(worst_nm < 0.05, "{told}: {worst_nm}");
        }
    }
}

/// The localizer approach from its procedure turn down to two hundred and fifty feet above the
/// runway.
fn at_minimums(wind: [f64; 2]) -> Flier {
    let mut flier = begun("I09Y", "FINAL", [300.0, 14.0, 150.0], wind);
    let tuned = RadioCommand::Active(TunerId::Nav(0), LOCALIZER_KHZ);
    flier.send(Command::Radio(tuned));
    // All of it is armed before the turn (p. 331).
    press(&mut flier, AfcsKey::Approach);
    let armed = |flier: &Flier| {
        (
            flier.suite.afcs.lateral_armed(),
            flier.suite.afcs.vertical_armed().path,
        )
    };
    let expected = (Some(Lateral::Localizer), Some(Vertical::Glideslope));
    assert_eq!(armed(&flier), expected, "{wind:?}");
    let by_localizer = |f: &Flier| f.suite.nav.source != NavSource::Gps;
    let seen = flown(&mut flier, 1_500.0, by_localizer);
    assert_eq!(legs(&seen), ["TF FINAL", "PI FINAL", "CF FINAL"]);
    let inbound = wrap_180(flier.heading_true - 90.0);
    assert!(inbound.abs() < 60.0, "{wind:?}: {inbound}");
    let on_slope = |f: &Flier| modes(f) == (Lateral::Localizer, Vertical::Glideslope);
    flown(&mut flier, 600.0, on_slope);
    assert_eq!(flier.suite.nav.source, NavSource::Vloc(0));
    flier.thrust -= 1.0;
    flown(&mut flier, 400.0, |f| f.altitude_ft < FIELD_FT + 250.0);
    let off_nm = flier.at.about(FIELD, 90.0).across_nm;
    assert!(off_nm.abs() < 0.03, "{wind:?}: {off_nm}");
    flier
}

/// Around with the button on the yoke or with the navigator's own key: along the final course to
/// the missed approach point, and along the published missed approach once navigation is
/// pressed.
#[test]
fn an_instrument_landing_system_is_flown_from_a_procedure_turn_and_missed() {
    let button: fn(&mut Flier) = |flier| press(flier, AfcsKey::TakeoffGoAround);
    let navigator: fn(&mut Flier) = |flier| {
        let missed = at_navigator(PlanCommand::MissedApproach);
        flier.ask(missed).unwrap();
    };
    for wind in WINDS {
        for (name, goes_around) in [("button", button), ("navigator", navigator)] {
            let mut flier = at_minimums(wind);
            goes_around(&mut flier);
            let told = format!("{name} {wind:?}");
            let on_missed = |f: &Flier| f.suite.fms.on_missed();
            let seen = flown(&mut flier, 60.0, on_missed);
            assert_eq!(seen[0].leg, "TF RW09", "{told}");
            climb(&mut flier);
            press(&mut flier, AfcsKey::Navigation);
            let seen = flown(&mut flier, 1_000.0, |f| {
                assert_eq!(f.suite.nav.source, NavSource::Gps, "{told}");
                f.suite.fms.navigator.flown.is_holding()
            });
            assert_eq!(legs(&seen), ["CA", "VI", "CF MISSN", "HM MISSN"], "{told}");
            assert!(seen[0].suspended && !seen[1].suspended, "{told}");
            assert!(seen.iter().all(|leg| leg.off_nm < 0.1), "{told}: {seen:?}");
            assert_eq!(flier.suite.afcs.lateral(), Some(Lateral::Gps), "{told}");
        }
    }
}

#[test]
fn a_heading_leg_is_flown_on_its_heading_and_turned_to_on_its_side() {
    let mut flier = begun("R09Y", "INTER", [270.0, 5.0, 90.0], [18.0, -9.0]);
    let first_missed = flier.suite.fms.plan.legs.iter();
    let first_missed = first_missed.clone().position(|leg| leg.role().is_missed());
    let climb = PlanCommand::ActivateLeg(first_missed.unwrap());
    flier.ask(at_navigator(climb)).unwrap();
    flown(&mut flier, 30.0, |f| leg(f) == "VI");
    let cdi = flier.suite.nav.cdi;
    assert_eq!(
        (cdi.right, cdi.flag, cdi.course()),
        (None, None, Some(11.0))
    );
    assert_eq!(flier.suite.afcs.lateral(), Some(Lateral::Gps));
    // Set down on the other side of the heading, where the near way is to the right.
    flier.heading_true = 200.0;
    flier.fly(5.0);
    assert!(flier.roll_deg < -10.0, "{}", flier.roll_deg);
    flown(&mut flier, 120.0, |f| wrap_180(f.heading_true).abs() < 1.0);
    flier.fly(10.0);
    assert!(wrap_180(flier.heading_true).abs() < 1.0);
    // The key that arms the course has nothing to wait for on a heading.
    press(&mut flier, AfcsKey::Heading);
    assert_eq!(flier.suite.afcs.lateral(), Some(Lateral::Heading));
    press(&mut flier, AfcsKey::Navigation);
    assert_eq!(flier.suite.afcs.lateral(), Some(Lateral::Gps));
}
