//! The lines of the legs that are not flown now stay from step to step, and are worked out again
//! before anybody could see that they are no longer right.

use super::drawn::{at, before, is_near, without_way};
use super::legs::published;
use super::steering::at_navigator;
use crate::command::{Command, VnavCommand};
use crate::demo::{Flier, STEP_S, point, steps_in};
use crate::legs::{Code, Given, Length, Segment, Side};
use crate::navdata::PointKind;
use crate::sensed::GpsFix;
use crate::suite::Suite;
use crate::suite::afcs::AfcsKey;
use crate::suite::afcs::installation::BankLimits;
use crate::suite::flight::{FlightData, Wind};
use crate::suite::fms::lines::KeptLines;
use crate::suite::fms::{
    Aboard, LegLine, Navigation, ParallelTrack, PlanCommand, PlanEdit, PlanLeg, PlanLines,
};
use crate::suite::vnav::VnavProfile;
use alloc::borrow::ToOwned;
use alloc::boxed::Box;
use alloc::vec::Vec;

fn fix(ident: &str, course_deg: f64, nm: f64) -> PlanLeg {
    PlanLeg::to(point(ident, PointKind::Fix, course_deg, nm))
}

fn coded(code: Code, ident: &str, place: [f64; 2], altitude_ft: f64) -> PlanLeg {
    let given = Given {
        course_deg: Some(90.0),
        turn: Some(Side::Right),
        length: Some(Length::Distance(2.0)),
        altitude_ft: Some(altitude_ft),
        ..Given::default()
    };
    published(code, ident, at(place[0], place[1]), given)
}

/// Toward the east, thirty miles west of the field, along a plan that turns at its points, goes
/// round a hold and climbs on a course to an altitude.
fn under_way() -> Flier {
    let hold = [280.0, 19.0];
    let legs = [
        fix("ONE", 270.0, 40.0),
        fix("TWO", 270.0, 25.0),
        fix("THREE", hold[0], hold[1]),
        coded(Code::Hf, "THREE", hold, 3_000.0),
        fix("FOUR", 270.0, 13.0),
        coded(Code::Ca, "", [270.0, 13.0], 4_000.0),
        fix("FIVE", 330.0, 4.0),
        fix("SIX", 90.0, 8.0),
        fix("SEVEN", 110.0, 20.0),
    ];
    let mut flier = before(legs.into(), 1);
    for key in [AfcsKey::Autopilot, AfcsKey::Navigation, AfcsKey::Altitude] {
        flier.send(Command::Afcs(key));
    }
    flier.fly(5.0);
    flier
}

fn of_navigator(flier: &Flier) -> &Navigation {
    &flier.suite.fms.navigator.flown
}

/// Takes the lines away that are kept.
fn forget(suite: &mut Suite) {
    suite.fms.own.kept = KeptLines::default();
    suite.fms.navigator.flown.kept = KeptLines::default();
}

fn lines(suite: &Suite) -> PlanLines {
    suite.lines_along(&suite.fms.navigator.flown)
}

/// The lines of `flier`, and those that would be worked out now.
fn shown_and_new(flier: &Flier) -> [PlanLines; 2] {
    let mut anew = flier.suite.clone();
    forget(&mut anew);
    [&flier.suite, &anew].map(lines)
}

/// How far the legs of two rows of lines end apart, the widest, nautical miles.
fn apart_nm(shown: &PlanLines, new: &PlanLines) -> f64 {
    let ends = |lines: &PlanLines| -> Vec<_> {
        let ends = lines.iter().map(|line| {
            let end = line.pieces.last().map(Segment::end);
            (line.index, line.is_active, end)
        });
        ends.collect()
    };
    let (shown, new) = (ends(shown), ends(new));
    assert_eq!(shown.len(), new.len());
    let ends = shown.iter().zip(&new).map(|(a, b)| {
        assert_eq!((a.0, a.1, a.2.is_some()), (b.0, b.1, b.2.is_some()));
        a.2.zip(b.2).map_or(0.0, |(a, b)| a.distance_nm(b))
    });
    ends.fold(0.0, f64::max)
}

#[test]
fn the_lines_ahead_stay_while_the_aircraft_flies_on_along_a_leg() {
    let mut flier = under_way();
    let of_own = |flier: &Flier| flier.suite.lines_along(&flier.suite.fms.own);
    let (begun, own) = (lines(&flier.suite), of_own(&flier));
    let mut to_go_nm = f64::INFINITY;
    for _ in 0..steps_in(10.0) {
        flier.fly(STEP_S);
        let now = lines(&flier.suite);
        assert!(now.are_kept_since(&begun));
        assert!(of_own(&flier).are_kept_since(&own));
        assert!(lines(&flier.suite).are_kept_since(&now));
        // The leg that is flown is worked out in every step.
        let left_nm = now.iter().find(|line| line.is_active).unwrap().to_go_nm;
        assert!(left_nm.unwrap() < to_go_nm);
        to_go_nm = left_nm.unwrap();
    }
}

/// Changes something of the plan, by the crew or otherwise.
type Change = fn(&mut Flier);

fn crew(flier: &mut Flier, command: PlanCommand) {
    flier.ask(at_navigator(command)).unwrap();
}

#[test]
fn a_change_of_the_plan_is_in_its_lines_before_the_next_step_is_over() {
    let changes: [(&str, Change); 7] = [
        ("a leg more", |flier| {
            let more = Box::new(point("MORE", PointKind::Fix, 200.0, 30.0));
            crew(flier, PlanCommand::Edit(PlanEdit::Insert(7, more)));
        }),
        ("a leg less", |flier| {
            crew(flier, PlanCommand::Edit(PlanEdit::Remove(7)));
        }),
        ("another leg flown", |flier| {
            crew(flier, PlanCommand::ActivateLeg(7));
        }),
        ("a way elsewhere", |flier| {
            let aside = Box::new(point("ASIDE", PointKind::Fix, 200.0, 20.0));
            crew(flier, PlanCommand::DirectTo(aside, None));
        }),
        ("beside the plan", |flier| {
            let track = ParallelTrack {
                side: Side::Left,
                nm: 5.0,
            };
            crew(flier, PlanCommand::Parallel(Some(track)));
        }),
        ("an empty plan", |flier| {
            flier.suite.fms.navigator.flown.plan.legs.clear();
        }),
        ("no procedures", |flier| {
            flier.suite.fms.navigator.flown.flies_procedures = false;
        }),
    ];
    for (told, change) in changes {
        let mut flier = under_way();
        let begun: Vec<LegLine> = lines(&flier.suite).iter().cloned().collect();
        change(&mut flier);
        let [shown, new] = shown_and_new(&flier);
        assert!(shown.iter().eq(new.iter()), "{told}");
        assert!(!shown.iter().eq(&begun), "{told}");
        flier.fly(STEP_S);
        let [shown, new] = shown_and_new(&flier);
        assert!(apart_nm(&shown, &new) < 0.001, "{told}");
    }
}

/// The plan of the navigator, flown as the test tells.
struct Told {
    navigation: Navigation,
    flight: FlightData,
    limits: BankLimits,
}

impl Told {
    fn of(flier: &Flier) -> Self {
        Self {
            navigation: of_navigator(flier).clone(),
            flight: flier.suite.flight,
            limits: flier.suite.aircraft.autopilot.banks,
        }
    }

    /// Level at 100.4 knots in a wind from the south.
    fn new() -> Self {
        let mut told = Self::of(&under_way());
        told.flight.tas_kt = Some(100.4);
        told.flight.wind = wind(20.0, 0.0);
        told.fix().vertical_fpm = Some(0.0);
        told.step();
        told
    }

    fn fix(&mut self) -> &mut GpsFix {
        self.flight.last_fix.as_mut().unwrap()
    }

    /// Climbs by so many feet in a mile over the ground.
    fn climb(&mut self, ft_nm: f64) {
        let fix = self.fix();
        fix.vertical_fpm = Some(ft_nm * fix.ground_speed_kt / 60.0);
    }

    /// The lines of the plan as `navigation` has it.
    fn lines(&self, navigation: &Navigation) -> PlanLines {
        let aboard = Aboard::of(&self.flight, &self.limits, None);
        navigation.lines(self.flight.last_fix.as_ref(), aboard)
    }

    /// Whether the step brings new lines, which are those that are worked out without any kept.
    fn step(&mut self) -> bool {
        let before = self.navigation.clone();
        let aboard = Aboard::of(&self.flight, &self.limits, None);
        self.navigation
            .keep_lines(self.flight.last_fix.as_ref(), aboard);
        let shown = self.lines(&self.navigation);
        assert!(self.lines(&self.navigation).are_kept_since(&shown));
        let is_new = !self.lines(&before).are_kept_since(&shown);
        let without = Navigation {
            kept: KeptLines::default(),
            ..before
        };
        assert!(!is_new || shown.iter().eq(self.lines(&without).iter()));
        is_new
    }
}

const fn wind(toward_north_kt: f64, toward_east_kt: f64) -> Option<Wind> {
    Some(Wind {
        toward_north_kt,
        toward_east_kt,
    })
}

#[test]
fn the_lines_are_new_when_the_flight_is_another_one_by_more_than_the_margin() {
    type Flown = fn(&mut Told);
    let cases: [(&str, Flown, bool); 15] = [
        ("nothing", |_| {}, false),
        ("0.9 kt faster", |t| t.flight.tas_kt = Some(101.3), false),
        ("1.1 kt faster", |t| t.flight.tas_kt = Some(101.5), true),
        ("1.1 kt slower", |t| t.flight.tas_kt = Some(99.3), true),
        ("0.8 kt of wind", |t| t.flight.wind = wind(20.6, 0.6), false),
        ("1.1 kt of wind", |t| t.flight.wind = wind(20.8, 0.8), true),
        ("less wind", |t| t.flight.wind = wind(18.9, 0.0), true),
        // As strong as before, and from elsewhere.
        ("another wind", |t| t.flight.wind = wind(19.95, 1.4), true),
        ("8 ft/NM", |t| t.climb(8.0), false),
        ("12 ft/NM", |t| t.climb(12.0), true),
        ("12 ft/NM down", |t| t.climb(-12.0), true),
        ("less bank", |t| t.limits.greatest_deg -= 0.1, true),
        ("51 kt", |t| t.fix().ground_speed_kt = 51.0, false),
        ("49 kt", |t| t.fix().ground_speed_kt = 49.0, true),
        ("no position", |t| t.flight.last_fix = None, true),
    ];
    for (name, change, is_new) in cases {
        let mut told = Told::new();
        change(&mut told);
        assert_eq!(told.step(), is_new, "{name}");
    }
}

#[test]
fn the_lines_are_new_when_anything_of_the_way_is_another() {
    type Flown = fn(&mut Navigation);
    let cases: [(&str, Flown); 5] = [
        ("the plan", |n| n.plan.legs.truncate(8)),
        ("the leg", |n| n.leg = None),
        ("the way beside it", |n| {
            let side = Side::Left;
            n.parallel = Some(ParallelTrack { side, nm: 5.0 });
        }),
        ("the way to the next leg", |n| n.flown = None),
        ("what is flown", |n| n.flies_procedures = false),
    ];
    for (name, change) in cases {
        let mut told = Told::new();
        change(&mut told.navigation);
        assert!(told.step(), "{name}");
    }
}

/// Before there is a position nobody knows that the leg has no way.
#[test]
fn the_lines_are_new_when_the_leg_that_is_flown_turns_out_to_have_no_way() {
    let legs = [
        fix("ONE", 270.0, 25.0),
        without_way(at(270.0, 25.0)),
        fix("TWO", 270.0, 5.0),
        fix("THREE", 90.0, 5.0),
    ];
    let mut flier = before(legs.into(), 0);
    (flier.at, flier.tas_kt) = (at(270.0, 25.0), 0.0);
    flier.fly(STEP_S);
    crew(&mut flier, PlanCommand::ActivateLeg(1));
    flier.fly(STEP_S);
    let mut told = Told::of(&flier);
    let here = told.flight.last_fix.take();
    told.step();
    told.flight.last_fix = here;
    assert!(told.step());
}

/// Where the aircraft flies as fast as the turns are drawn for that does not tell its speed, only
/// that it is too slow to fly them makes other lines of it.
#[test]
fn an_aircraft_that_becomes_too_slow_for_its_plan_has_new_lines_at_once() {
    let mut told = Told::new();
    told.flight.wind = wind(0.0, 0.0);
    told.step();
    told.fix().ground_speed_kt = 49.9;
    assert!(told.step());
    told.fix().ground_speed_kt = 50.0;
    assert!(told.step());
}

#[test]
fn a_change_too_small_to_be_seen_in_a_step_is_seen_when_it_has_grown() {
    let mut told = Told::new();
    let speed = |step: i32| 100.4 + 0.1 * f64::from(step);
    let mut begun = 0;
    for step in 1..=50 {
        told.flight.tas_kt = Some(speed(step));
        if told.step() {
            let grown_kt = speed(step) - speed(begun);
            assert!((0.99..1.11).contains(&grown_kt), "{grown_kt}");
            begun = step;
        }
    }
    assert!(begun > 40, "the last new lines came with step {begun}");
}

#[test]
fn the_lines_that_are_kept_are_neither_sent_nor_compared() {
    let flier = under_way();
    let mut without = flier.suite.clone();
    forget(&mut without);
    assert_eq!(flier.suite, without);
    let bytes = |suite: &Suite| postcard::to_allocvec(suite).unwrap();
    assert_eq!(bytes(&flier.suite), bytes(&without));
    // Whoever is sent the avionics works the lines out.
    let sent: Suite = postcard::from_bytes(&bytes(&flier.suite)).unwrap();
    assert!(lines(&sent).iter().eq(lines(&without).iter()));
}

/// The same flight in a wind, with a descent to the last point.
fn descending() -> Flier {
    let mut flier = under_way();
    flier.wind = [-6.0, 11.0];
    flier.send(Command::Vnav(VnavCommand::Set(Some(VnavProfile {
        waypoint: "SEVEN".to_owned(),
        rate_fpm: 500.0,
        altitude_ft: 2_000.0,
        above_waypoint: false,
        before_nm: 0.0,
    }))));
    assert!(flier.suite.vnav.profile.is_some());
    flier
}

/// The same flight with lines that are kept and with lines that are worked out in every step: past
/// turns, round a hold, up to an altitude and on, while the speed changes and a wind blows.
#[test]
fn what_is_flown_is_the_same_as_without_kept_lines() {
    let (mut keeps, mut forgets) = (descending(), descending());
    let (mut widest_nm, mut kept, mut steps) = (0.0_f64, 0, 0);
    let mut before = lines(&keeps.suite);
    while of_navigator(&keeps).active_index() < Some(7) {
        steps += 1;
        assert!(steps < steps_in(1_500.0), "{:?}", of_navigator(&keeps).leg);
        for flier in [&mut keeps, &mut forgets] {
            if steps == steps_in(50.0) {
                flier.trim_for(118.0);
            }
            if of_navigator(flier).active_index() == Some(5) && flier.altitude_ft < 4_100.0 {
                flier.altitude_ft += 40.0 * STEP_S;
            }
        }
        forget(&mut forgets.suite);
        for flier in [&mut keeps, &mut forgets] {
            flier.fly(STEP_S);
        }
        // The guidance on the leg that is flown and the descent, and now and then all there is.
        let guided = |flier: &Flier| {
            let suite = &flier.suite;
            (of_navigator(flier).guidance, suite.vnav.path, flier.at)
        };
        assert_eq!(guided(&keeps), guided(&forgets), "step {steps}");
        let shown = lines(&keeps.suite);
        kept += u32::from(shown.are_kept_since(&before));
        if steps % 10 == 0 {
            assert!(keeps.suite == forgets.suite, "step {steps}");
            let new = lines(&forgets.suite);
            let active = |lines: &PlanLines| lines.iter().find(|line| line.is_active).cloned();
            assert_eq!(active(&shown), active(&new));
            let unflown = |flier: &Flier| flier.suite.unflown_legs(of_navigator(flier));
            assert_eq!(unflown(&keeps), unflown(&forgets), "step {steps}");
            widest_nm = widest_nm.max(apart_nm(&shown, &new));
            assert_led_on(&shown);
        }
        before = shown;
    }
    assert!(widest_nm < 0.025, "{widest_nm}");
    assert!(steps - kept < steps / steps_in(5.0), "{kept} of {steps}");
}

/// Asserts that the leg behind the one that is flown begins where that one ends.
fn assert_led_on(lines: &PlanLines) {
    let mut lines = lines.iter().skip_while(|line| !line.is_active);
    let flown = lines.next().unwrap();
    if let Some((end, next)) = flown.pieces.last().zip(lines.next())
        && let Some(begin) = next.pieces.first()
    {
        assert!(is_near(end.end(), begin.start()), "{flown:?} {next:?}");
    }
}
