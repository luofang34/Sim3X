//! Holds that the crew makes (190-01004-03 Rev. P, sec. 4.2.3.1 and 5.8).

use super::direct::{direct, magnetic, with_waypoint};
use super::*;

fn hold(bench: &Bench) -> HoldView {
    match page(bench) {
        PlanPageView::Hold(view) => view,
        page => panic!("{page:?}"),
    }
}

fn degrees(deg: f64) -> Direction {
    Direction::new(deg).unwrap()
}

/// The page for a hold at KB, to which the plan leads due east where north by the compass is 11
/// degrees to the west.
fn opened() -> Bench {
    let mut bench = planning(plan(&["KA", "KB", "KC"], Some(1)));
    bench.inputs.variation.deg = Some(-11.0);
    bench.wait(STEP_S);
    bench.plan(PlanTouch::Point(1)).unwrap();
    bench.of_point(WaypointKey::Hold).unwrap();
    bench
}

impl Bench {
    fn hold(&mut self, touch: HoldTouch) -> Result<(), Refused> {
        self.plan(PlanTouch::Hold(touch))
    }

    fn number(&mut self, number: HoldNumber, digits: &[u8]) -> Result<(), Refused> {
        self.hold(HoldTouch::Number(number)).unwrap();
        self.digits(digits);
        self.touch(Touch::Enter)
    }

    fn loaded(&mut self) -> Hold {
        self.hold(HoldTouch::Load).unwrap();
        match self.unit.take_request() {
            Some(PlanRequest::HoldAt(at, hold)) if at == point(1, "KB") => hold,
            asked => panic!("{asked:?}"),
        }
    }
}

// Fig. 4-30.
#[test]
fn it_begins_with_the_course_of_the_leg_and_a_minute_to_the_right() {
    let mut bench = opened();
    let view = hold(&bench);
    assert_eq!(view.page.course, Some(degrees(101.0)));
    assert_eq!(
        (view.page.way, view.turn()),
        (HoldWay::Inbound, "Right Turn")
    );
    assert_eq!((view.length(), view.page.leg_s), (HoldNumber::Time, 60));
    assert_eq!(view.page.cleared_min, None);
    assert_eq!(view.side(), Some("W"));
    assert_eq!(view.at.name(), text("KB"));
    let shown = bench.view();
    assert_eq!(shown.left.back, Some(BackKey::Cancel));
    assert_eq!(shown.right, Right::LoadHold(true));
    let wanted = Hold {
        inbound: degrees(101.0),
        north_deg: None,
        turn: Hand::Right,
        length: HoldLength::Time(Seconds::new(60.0).unwrap()),
        cleared_min: None,
    };
    assert_eq!(bench.loaded(), wanted);
    assert_eq!(idents(&bench), ["KA", "KB", "KC"]);
}

// Steps 3 to 9.
#[test]
fn every_part_of_it_is_set_by_the_crew() {
    let mut bench = opened();
    bench.number(HoldNumber::Course, &[1, 6, 1]).unwrap();
    bench.hold(HoldTouch::Way).unwrap();
    bench.hold(HoldTouch::Turn).unwrap();
    bench.number(HoldNumber::Time, &[1, 3, 0]).unwrap();
    bench.number(HoldNumber::Cleared, &[2, 3, 4, 3]).unwrap();
    let view = hold(&bench);
    assert_eq!(view.turn(), "Left Turn");
    // The aircraft comes to it on 341 degrees, as in the figure.
    assert_eq!(view.side(), Some("S"));
    let hold = bench.loaded();
    assert_eq!((hold.inbound, hold.turn), (degrees(341.0), Hand::Left));
    let length = HoldLength::Time(Seconds::new(90.0).unwrap());
    assert_eq!(hold.length, length);
    assert_eq!(hold.cleared_min, Some(23 * 60 + 43));
}

#[test]
fn its_length_can_be_a_distance_that_the_crew_has_to_tell() {
    let mut bench = opened();
    bench.hold(HoldTouch::Legs).unwrap();
    assert_eq!(hold(&bench).length(), HoldNumber::Distance);
    assert_eq!(bench.view().right, Right::LoadHold(false));
    assert_eq!(bench.hold(HoldTouch::Load), REFUSED);
    let distance = HoldTouch::Number(HoldNumber::Distance);
    bench.hold(distance).unwrap();
    bench.digits(&[4]);
    bench.touch(Touch::Point).unwrap();
    bench.digits(&[5]);
    bench.touch(Touch::Enter).unwrap();
    let length = HoldLength::Distance(Miles::new(4.5).unwrap());
    assert_eq!(bench.loaded().length, length);
    // Of the others none has a point.
    let mut bench = opened();
    for number in [HoldNumber::Course, HoldNumber::Time, HoldNumber::Cleared] {
        bench.hold(HoldTouch::Number(number)).unwrap();
        assert_eq!(bench.touch(Touch::Point), REFUSED, "{number:?}");
        bench.touch(Touch::Back).unwrap();
    }
}

#[test]
fn a_number_that_is_none_is_refused_and_the_keypad_stays() {
    for (number, digits) in [
        (HoldNumber::Course, &[3, 6, 1][..]),
        (HoldNumber::Time, &[0]),
        (HoldNumber::Time, &[1, 6, 0]),
        (HoldNumber::Distance, &[0]),
        (HoldNumber::Cleared, &[2, 4, 0, 0]),
        (HoldNumber::Cleared, &[1, 2, 6, 0]),
    ] {
        let mut bench = opened();
        if number == HoldNumber::Distance {
            bench.hold(HoldTouch::Legs).unwrap();
        }
        let before = hold(&bench);
        let refused = bench.number(number, digits);
        assert_eq!(refused, Err(Refused::ValueOutOfRange), "{digits:?}");
        assert!(matches!(page(&bench), PlanPageView::Number(..)));
        bench.touch(Touch::Back).unwrap();
        assert_eq!(hold(&bench), before);
    }
    for (number, places) in [
        (HoldNumber::Course, 3),
        (HoldNumber::Time, 4),
        (HoldNumber::Distance, 2),
        (HoldNumber::Cleared, 4),
    ] {
        let mut bench = opened();
        if number == HoldNumber::Distance {
            bench.hold(HoldTouch::Legs).unwrap();
        }
        bench.hold(HoldTouch::Number(number)).unwrap();
        bench.digits(&[1, 0, 0, 0][..places]);
        let one_more = bench.touch(Touch::Digit(0));
        assert_eq!(one_more, Err(Refused::ValueOutOfRange), "{number:?}");
    }
}

/// The one who knows the variation at the waypoint works out what a course from another north is
/// there.
#[test]
fn its_course_goes_with_the_north_of_the_crew() {
    for (angle, north_deg) in [
        (NavAngle::Magnetic, None),
        (NavAngle::True, Some(0.0)),
        (NavAngle::User, Some(20.0)),
    ] {
        let mut bench = opened();
        let units = &mut bench.unit.memory.settings.units;
        (units.angle, units.variation) = (angle, 20);
        assert_eq!(bench.loaded().north_deg, north_deg);
    }
}

// Without a leg that leads there the crew has to tell the course.
#[test]
fn the_first_point_has_no_course_of_its_own() {
    let mut bench = planning(plan(&["KA", "KB"], None));
    bench.plan(PlanTouch::Point(0)).unwrap();
    bench.of_point(WaypointKey::Hold).unwrap();
    let view = hold(&bench);
    assert_eq!((view.page.course, view.side()), (None, None));
    assert_eq!(bench.view().right, Right::LoadHold(false));
    bench.number(HoldNumber::Course, &[9, 0]).unwrap();
    assert_eq!(bench.view().right, Right::LoadHold(true));
}

/// What the crew sees of it, and the key at the right, which loads it as that of its page does.
#[test]
fn a_hold_is_looked_at_before_it_is_loaded() {
    let mut bench = opened();
    bench.hold(HoldTouch::Turn).unwrap();
    bench.hold(HoldTouch::Preview).unwrap();
    let asked = bench.unit.preview().unwrap();
    let PreviewOf::Hold(at, seen) = asked.of else {
        panic!("{asked:?}");
    };
    assert_eq!((at, seen.turn), (HoldAt::Point(point(1, "KB")), Hand::Left));
    assert_eq!(bench.view().right, Right::LoadHold(true));
    assert_eq!(
        bench.hold(HoldTouch::Turn),
        REFUSED,
        "that key is on its page"
    );
    assert_eq!(bench.loaded(), seen);
    assert_eq!(idents(&bench), ["KA", "KB", "KC"]);

    let mut bench = opened();
    bench.hold(HoldTouch::Legs).unwrap();
    assert_eq!(bench.hold(HoldTouch::Preview), REFUSED, "it has no length");
    bench.hold(HoldTouch::Legs).unwrap();
    bench.hold(HoldTouch::Preview).unwrap();
    bench.touch(Touch::Back).unwrap();
    assert_eq!(hold(&bench).page.legs, HoldLegs::Time);
}

#[test]
fn a_picture_stays_when_its_hold_cannot_be_loaded() {
    let mut bench = opened();
    bench.hold(HoldTouch::Load).unwrap();
    bench.plan(PlanTouch::Point(1)).unwrap();
    bench.of_point(WaypointKey::Hold).unwrap();
    bench.hold(HoldTouch::Turn).unwrap();
    bench.hold(HoldTouch::Preview).unwrap();
    let shown = bench.view().page;
    assert_eq!(bench.hold(HoldTouch::Load), REFUSED, "the first waits");
    assert_eq!(bench.view().page, shown);
    let waiting = bench.unit.take_request();
    let turn = |asked| match asked {
        Some(PlanRequest::HoldAt(_, hold)) => hold.turn,
        asked => panic!("{asked:?}"),
    };
    assert_eq!(turn(waiting), Hand::Right);
    bench.hold(HoldTouch::Load).unwrap();
    assert_eq!(turn(bench.unit.take_request()), Hand::Left);

    // That of the plan has no hold to load.
    bench.plan(PlanTouch::Menu).unwrap();
    bench.plan(PlanTouch::Key(PlanKey::Preview)).unwrap();
    let shown = bench.view().page;
    assert_eq!(bench.hold(HoldTouch::Load), REFUSED);
    assert_eq!(bench.view().page, shown);
}

// Sec. 5.8, fig. 5-11 to 5-13.
#[test]
fn a_direct_course_ends_in_one() {
    let course = |bench: &Bench| match direct(bench) {
        DirectView::Waypoint { hold, .. } => hold,
        view @ DirectView::List(_) => panic!("{view:?}"),
    };
    let mut bench = with_waypoint();
    assert_eq!(course(&bench), None);
    bench.direct(DirectTouch::Hold).unwrap();
    let view = hold(&bench);
    assert_eq!(view.page.course, Some(degrees(41.0)), "straight on");
    assert_eq!(view.at.name(), text("KFRG"));
    bench.number(HoldNumber::Course, &[1, 0]).unwrap();
    bench.hold(HoldTouch::Preview).unwrap();
    let at = match bench.unit.preview().unwrap().of {
        PreviewOf::Hold(HoldAt::Direct(waypoint), _) => waypoint.ident,
        of => panic!("{of:?}"),
    };
    assert_eq!(at, text("KFRG"));
    bench.hold(HoldTouch::Load).unwrap();
    assert_eq!(bench.unit.take_request(), None);
    assert_eq!(course(&bench), Some(magnetic(190.0)));
    let right = Right::ActivateDirect {
        works: true,
        holds: true,
    };
    assert_eq!(bench.view().right, right);

    // What was loaded is there to be changed.
    bench.direct(DirectTouch::Hold).unwrap();
    assert_eq!(hold(&bench).page.course, Some(degrees(10.0)));
    bench.touch(Touch::Back).unwrap();
    bench.direct(DirectTouch::Activate).unwrap();
    let Some(PlanRequest::DirectTo(to, None, Some(asked))) = bench.unit.take_request() else {
        panic!("no hold");
    };
    assert_eq!((to.ident, asked.inbound), (text("KFRG"), degrees(10.0)));
}

#[test]
fn the_key_for_a_direct_course_leaves_its_page() {
    for touch in [HoldTouch::Number(HoldNumber::Course), HoldTouch::Preview] {
        let mut bench = with_waypoint();
        bench.direct(DirectTouch::Hold).unwrap();
        bench.hold(touch).unwrap();
        bench.press(Key::DirectTo).unwrap();
        assert!(matches!(direct(&bench), DirectView::Waypoint { .. }));
        bench.touch(Touch::Back).unwrap();
        assert!(bench.is_home());
    }
}

#[test]
fn a_message_tells_that_the_crew_waits_too_long() {
    let mut bench = planning(plan(&["KA", "KB"], Some(1)));
    assert_eq!(bench.messages(), []);
    bench.inputs.plan.as_mut().unwrap().is_hold_expired = true;
    bench.wait(STEP_S);
    assert_eq!(bench.messages(), [Message::HoldExpired]);
}

#[test]
fn hold_at_present_position_opens_from_menu_and_loads_hold_here() {
    let mut no_gps = planning(plan(&["KA", "KB"], Some(1)));
    no_gps.inputs.satellites.report = None;
    no_gps.inputs.satellites.are_too_few = true;
    no_gps.wait(6.0);
    no_gps.plan(PlanTouch::Menu).unwrap();
    let PageView::Planning(PlanPageView::Menu(menu)) = no_gps.page() else {
        panic!("{:?}", no_gps.page());
    };
    let hold_here = menu
        .keys
        .iter()
        .find(|(key, _)| *key == PlanKey::HoldHere)
        .unwrap();
    assert!(!hold_here.1, "disabled without position");

    let mut bench = planning(plan(&["KA", "KB"], Some(1)));
    bench.inputs.heading = Some(degrees(270.0));
    bench.wait(STEP_S);
    bench.plan(PlanTouch::Menu).unwrap();
    bench.plan(PlanTouch::Key(PlanKey::HoldHere)).unwrap();
    let view = hold(&bench);
    assert_eq!(view.title(), HoldView::TITLE_HERE);
    assert_eq!(view.at, HoldAt::PresentPosition);
    assert_eq!(view.at.name(), text("P.POS"));
    assert_eq!(view.page.course, Some(degrees(270.0)));
    assert_eq!(bench.hold(HoldTouch::Preview), REFUSED);
    bench.hold(HoldTouch::Load).unwrap();
    let Some(PlanRequest::HoldHere(asked)) = bench.unit.take_request() else {
        panic!("expected PlanRequest::HoldHere");
    };
    assert_eq!(asked.inbound, degrees(270.0));
}

// Sec. 6.7
#[test]
fn outbound_hold_timer_counts_and_resets_and_shows_on_guidance_and_plan() {
    use super::guidance::leg;
    let mut bench = planning(plan(&["KA", "KB"], Some(1)));
    let timed = |is_outbound: bool| Leg {
        hold: Some(HoldProgress {
            is_outbound,
            leg: HoldLeg::Time(Seconds::new(60.0).unwrap()),
        }),
        ..leg()
    };
    bench.inputs.leg = Some(timed(true));
    bench.wait(42.0);
    let shown = HoldShown::Time {
        elapsed_s: 42.0,
        is_outbound: true,
    };
    let PageView::Planning(PlanPageView::List(list)) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    assert_eq!(list.hold, Some(shown));

    bench.press(Key::Home).unwrap();
    bench
        .touch(Touch::Home(HomeKey::DefaultNavigation))
        .unwrap();
    let PageView::Guidance(GuidanceView::Shown(nav)) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    assert_eq!(nav.hold, Some(shown));

    // Turning inbound stops and resets the timer; next outbound pass counts anew.
    bench.inputs.leg = Some(timed(false));
    bench.wait(STEP_S);
    let PageView::Guidance(GuidanceView::Shown(nav)) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    assert_eq!(
        nav.hold,
        Some(HoldShown::Time {
            elapsed_s: 0.0,
            is_outbound: false,
        })
    );

    bench.inputs.leg = Some(timed(true));
    bench.wait(5.0);
    let PageView::Guidance(GuidanceView::Shown(nav)) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    assert_eq!(
        nav.hold,
        Some(HoldShown::Time {
            elapsed_s: 5.0,
            is_outbound: true,
        })
    );

    // Distance-based hold passes flown distance through directly.
    bench.inputs.leg = Some(Leg {
        hold: Some(HoldProgress {
            is_outbound: true,
            leg: HoldLeg::Distance {
                flown: Miles::new(2.4).unwrap(),
                target: Miles::new(4.0).unwrap(),
            },
        }),
        ..leg()
    });
    bench.wait(STEP_S);
    let PageView::Guidance(GuidanceView::Shown(nav)) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    assert_eq!(
        nav.hold,
        Some(HoldShown::Distance {
            flown: Miles::new(2.4).unwrap(),
            is_outbound: true,
        })
    );
}
