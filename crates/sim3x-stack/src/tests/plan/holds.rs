//! Holds that the crew makes at the navigator (190-01004-03 Rev. P, sec. 4.2.3.1 and 5.8).

use sim3x_avionics::earth::wrap_360;
use sim3x_avionics::legs::Path;
use sim3x_navigator::{
    Action as Work, DirectTouch, HoldNumber, HoldTouch, HomeKey, Key, Message, MessageLine,
    PlanNumber, Setting, SystemKey,
};

use super::*;

impl Planning {
    fn hold(&mut self, touch: HoldTouch) {
        self.plan(PlanTouch::Hold(touch));
    }

    fn number(&mut self, number: HoldNumber, digits: &[u8]) {
        self.hold(HoldTouch::Number(number));
        let page = self.page();
        assert!(matches!(
            page,
            PageView::Planning(PlanPageView::Number(PlanNumber::Hold(..), _))
        ));
        for digit in digits {
            self.touch(Touch::Digit(*digit));
        }
        self.touch(Touch::Enter);
    }

    fn open_hold(&mut self, place: usize) {
        self.show(place);
        self.plan(PlanTouch::Waypoint(WaypointKey::Hold));
    }

    /// The holds of the plan with their places.
    fn holds(&self) -> Vec<(usize, Path)> {
        let legs = self.flown().plan.legs.iter().enumerate();
        let holds = legs.filter(|(_, leg)| leg.is_hold());
        holds.map(|(nth, leg)| (nth, *leg.leg().path())).collect()
    }
}

fn round(inbound_deg: f64, turn: Side, length: Length) -> Path {
    Path::Hold {
        inbound_deg,
        turn,
        length,
    }
}

/// The compass at the waypoint is what a magnetic course goes by, and not that at the aircraft.
#[test]
fn a_hold_that_is_loaded_stands_behind_its_waypoint_as_it_was_set() {
    let mut planning = Planning::with(&["ALPHA", "BRAVO", "CHARL"]);
    planning.world.variation_deg = -5.0;
    planning.open_hold(1);
    planning.number(HoldNumber::Course, &[0, 9, 0]);
    planning.hold(HoldTouch::Load);
    let minute = Length::Time(60.0);
    let first = (2, round(85.0, Side::Right, minute));
    assert_eq!(planning.holds(), [first]);
    assert_eq!(planning.lines()[2].kind, RowKind::Hold);

    // A second one at the waypoint takes its place.
    planning.open_hold(1);
    planning.number(HoldNumber::Course, &[0, 9, 0]);
    planning.hold(HoldTouch::Way);
    planning.hold(HoldTouch::Turn);
    planning.hold(HoldTouch::Legs);
    planning.number(HoldNumber::Distance, &[4]);
    planning.hold(HoldTouch::Load);
    let second = (2, round(265.0, Side::Left, Length::Distance(4.0)));
    assert_eq!(planning.holds(), [second]);

    for touch in [
        Touch::Back,
        Touch::Home(HomeKey::System),
        Touch::System(SystemKey::Units),
        Touch::Setting(Setting::NavAngle),
        Touch::Choice(1),
        Touch::Back,
        Touch::Back,
        Touch::Home(HomeKey::FlightPlan),
    ] {
        planning.touch(touch);
    }
    planning.open_hold(1);
    planning.number(HoldNumber::Course, &[0, 9, 0]);
    planning.hold(HoldTouch::Load);
    assert_eq!(planning.holds(), [(2, round(90.0, Side::Right, minute))]);
}

#[test]
fn a_direct_course_ends_in_its_hold() {
    let mut planning = Planning::with(&["ALPHA", "BRAVO"]);
    let unit = planning.bench.stack.navigator_mut().unwrap();
    unit.act(Work::Down(Key::DirectTo)).unwrap();
    unit.act(Work::Up(Key::DirectTo)).unwrap();
    planning.step();
    planning.plan(PlanTouch::Direct(DirectTouch::Waypoint));
    planning.enter("BRAVO");
    planning.plan(PlanTouch::Direct(DirectTouch::Hold));
    planning.number(HoldNumber::Course, &[1, 0]);
    planning.hold(HoldTouch::Load);
    assert_eq!(planning.holds(), []);
    planning.plan(PlanTouch::Direct(DirectTouch::Activate));
    let kind = planning.flown().leg.as_ref().map(|leg| leg.kind);
    assert_eq!(kind, Some(LegKind::DirectToPlan(1)));
    let wanted = round(
        wrap_360(10.0 + planning.world.variation_deg),
        Side::Right,
        Length::Time(60.0),
    );
    assert_eq!(planning.holds(), [(2, wanted)]);
}

/// Whether the unit tells its crew that the time of the clearance has come.
fn is_reminded(planning: &mut Planning) -> bool {
    for _ in 0..3 {
        planning.step();
    }
    let mut reads = planning.clone_with(|_| {});
    reads.touch(Touch::Messages);
    let PageView::Messages(page) = reads.page() else {
        panic!("{:?}", reads.page());
    };
    page.lines
        .contains(&Some(MessageLine::Unit(Message::HoldExpired)))
}

/// It is the next time that a clock shows it, and not one of the day before.
#[test]
fn the_unit_reminds_the_crew_of_its_clearance() {
    let mut planning = Planning::with(&["ALPHA", "BRAVO", "CHARL"]);
    planning.display(PlanCommand::ActivateLeg(1)).unwrap();
    let begun_s = planning.bench.readings.utc_s.unwrap();
    let since_midnight_s = begun_s % 86_400.0;
    assert!((8.0..9.0).contains(&(since_midnight_s / 3_600.0)));
    planning.open_hold(1);
    planning.number(HoldNumber::Cleared, &[7, 0, 0]);
    planning.hold(HoldTouch::Load);
    let reminds = |planning: &mut Planning, later_s: f64| {
        planning.bench.readings.utc_s = Some(begun_s - since_midnight_s + later_s);
        is_reminded(planning)
    };
    assert!(!reminds(&mut planning, since_midnight_s + 120.0));
    assert!(!reminds(&mut planning, 86_400.0 + 6.9 * 3_600.0));
    assert!(reminds(&mut planning, 86_400.0 + 7.1 * 3_600.0));
}

/// The display has no time while its receiver hears no satellites. The navigator has a clock of its
/// own, by which the crew asks for the reminder and gets it.
#[test]
fn the_unit_reminds_the_crew_of_its_clearance_while_the_display_has_no_time() {
    let mut planning = Planning::with(&["ALPHA", "BRAVO", "CHARL"]);
    planning.display(PlanCommand::ActivateLeg(1)).unwrap();
    let midnight_s = 20_812.0 * 86_400.0;
    let is_time = |planning: &mut Planning, hour: f64| {
        planning.bench.told.navigator.clock_utc_s = Some(midnight_s + hour * 3_600.0);
        is_reminded(planning)
    };
    planning.bench.readings.utc_s = None;
    planning.bench.readings.gps = None;
    assert!(!is_time(&mut planning, 6.5));
    planning.open_hold(1);
    planning.number(HoldNumber::Cleared, &[7, 0, 0]);
    planning.hold(HoldTouch::Load);
    assert_eq!(planning.holds().len(), 1);
    assert!(!is_time(&mut planning, 6.9));
    assert!(is_time(&mut planning, 7.1));
}

/// It is a moment in universal time, whichever of the two clocks it was entered by.
#[test]
fn a_reminder_keeps_its_moment_when_the_display_loses_the_time() {
    let mut planning = Planning::with(&["ALPHA", "BRAVO", "CHARL"]);
    planning.display(PlanCommand::ActivateLeg(1)).unwrap();
    let begun_s = planning.bench.readings.utc_s.unwrap();
    planning.open_hold(1);
    planning.number(HoldNumber::Cleared, &[7, 0, 0]);
    planning.hold(HoldTouch::Load);
    planning.bench.readings.utc_s = None;
    planning.bench.readings.gps = None;
    let next_midnight_s = begun_s - begun_s % 86_400.0 + 86_400.0;
    for (hour, is_told) in [(6.9, false), (7.1, true)] {
        let clock_s = next_midnight_s + hour * 3_600.0;
        planning.bench.told.navigator.clock_utc_s = Some(clock_s);
        assert_eq!(is_reminded(&mut planning), is_told, "at {hour}");
    }
}

#[test]
fn without_a_clock_nothing_can_be_reminded_of() {
    let mut planning = Planning::with(&["ALPHA", "BRAVO"]);
    planning.bench.readings.utc_s = None;
    planning.step();
    planning.open_hold(1);
    planning.number(HoldNumber::Cleared, &[7, 0, 0]);
    planning.hold(HoldTouch::Load);
    assert_eq!(planning.view().notice, Some(Notice::NotPossible));
    assert_eq!(planning.holds(), []);
    planning.open_hold(1);
    planning.hold(HoldTouch::Load);
    assert_eq!(planning.holds().len(), 1);
}

/// It is drawn as it would be flown, and nobody has made it yet.
#[test]
fn a_hold_is_looked_at_before_it_is_made() {
    let mut planning = Planning::with(&["ALPHA", "BRAVO", "CHARL"]);
    // No clock is needed to draw one with a reminder.
    planning.bench.readings.utc_s = None;
    planning.step();
    planning.open_hold(1);
    planning.number(HoldNumber::Course, &[0, 9, 0]);
    planning.hold(HoldTouch::Legs);
    planning.number(HoldNumber::Distance, &[4]);
    planning.number(HoldNumber::Cleared, &[7, 0, 0]);
    planning.hold(HoldTouch::Preview);
    let preview = planning.preview();
    let rows = preview.rows.iter().flatten();
    let rows: Vec<_> = rows.map(|row| (row.ident.as_str(), row.kind)).collect();
    let fix = RowKind::Waypoint(WaypointKind::Intersection);
    assert_eq!(rows, [("BRAVO", fix), ("BRAVO", RowKind::Hold)]);
    assert_eq!(planning.holds(), []);

    // To the west of the point where it comes from, and to the south with turns to the right.
    let marks: Vec<_> = preview.map.marks.iter().flatten().collect();
    assert_eq!(marks.len(), 1, "a hold is at its point");
    let [east, north] = marks[0].at;
    let miles = preview.map.range.nautical_miles();
    let corners = preview.map.corners.iter().flatten();
    let away = corners.map(|to| [east - to.at[0], north - to.at[1]].map(f64::from));
    let away: Vec<_> = away.map(|to| to.map(|to| to * miles)).collect();
    let most = |side: usize| away.iter().map(|to| to[side]).fold(f64::MIN, f64::max);
    let least = |side: usize| away.iter().map(|to| to[side]).fold(f64::MAX, f64::min);
    assert!((4.0..7.0).contains(&most(0)), "{}", most(0));
    assert!((0.5..4.0).contains(&most(1)), "{}", most(1));
    assert!(least(1) > -0.5, "{}", least(1));
    assert!(preview.map.aircraft.is_none());

    // The databases are not asked again in every step.
    planning.world.variation_deg = 90.0;
    planning.step();
    assert_eq!(planning.preview(), preview);
    planning.hold(HoldTouch::Load);
    assert_eq!(
        planning.view().notice,
        Some(Notice::NotPossible),
        "no clock"
    );
}

#[test]
fn hold_here_starts_a_holding_pattern_at_present_position() {
    let mut planning = Planning::with(&["ALPHA", "BRAVO"]);
    planning.touch(Touch::Plan(PlanTouch::Menu));
    planning.touch(Touch::Plan(PlanTouch::Key(
        sim3x_navigator::PlanKey::HoldHere,
    )));
    planning.hold(HoldTouch::Load);
    let flown = &planning.bench.suite.fms.navigator.flown;
    assert_eq!(flown.leg.as_ref().map(|leg| leg.to.ident()), Some("P.POS"));
    // Advance so the aircraft crosses the zero-distance fix and enters the hold pattern.
    for _ in 0..5 {
        planning.step();
    }
    let flown = &planning.bench.suite.fms.navigator.flown;
    let fix = planning.bench.suite.sensed.navigator.fix.as_ref();
    assert!(matches!(
        flown.hold_outbound(fix),
        Some(sim3x_avionics::suite::fms::HoldOutbound::Time { .. })
    ));
}
