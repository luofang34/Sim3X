//! The waypoint at which a descent ends that the crew plans at the navigator (190-01004-03 Rev. P,
//! sec. 14.1).

use std::string::String;

use sim3x_navigator::{
    DescentNumber, DescentStatus, DescentTarget, DescentTouch, DescentView, UtilitiesView,
    UtilityKey, UtilityTouch,
};

use super::*;

impl Planning {
    fn descent(&mut self, touch: DescentTouch) {
        self.touch(Touch::Utility(UtilityTouch::Descent(touch)));
    }

    fn edit(&mut self, edit: PlanEdit) {
        self.display(PlanCommand::Edit(edit)).unwrap();
        self.step();
        self.step();
    }

    /// On the page of the calculator.
    fn descending(idents: &[&str]) -> Self {
        let mut planning = Self::with(idents);
        planning.touch(Touch::Back);
        planning.touch(Touch::Home(HomeKey::Utilities));
        planning.touch(Touch::Utility(UtilityTouch::Key(UtilityKey::VerticalPlan)));
        planning
    }

    /// Where the descent ends, as the unit is told.
    fn end(&self) -> DescentTarget {
        self.bench.told.navigator.plan.unwrap().descent.unwrap()
    }

    fn end_name(&self) -> String {
        self.end().waypoint.ident.as_str().to_owned()
    }

    /// How far the display says that the point at `place` is.
    fn total_nm(&self, place: usize) -> f64 {
        self.flown().listed(&[])[place].total_nm.unwrap()
    }

    fn is_as_far(&self, nm: f64) -> bool {
        (self.end().ahead_nm.unwrap() - nm).abs() < 1e-6
    }
}

/// The last waypoint is that of the plan, until the crew takes another from the list.
#[test]
fn the_descent_ends_at_the_last_waypoint_or_at_the_one_the_crew_chooses() {
    let mut planning = Planning::descending(&["BRAVO", "ALPHA", "KTST"]);
    assert_eq!(planning.end_name(), "KTST");
    assert!(planning.end().is_last && !planning.end().is_final);
    assert!(planning.is_as_far(planning.total_nm(2)));
    let field = planning.world.named("KTST", planning.at()).remove(0);
    let elevation = planning.end().elevation.unwrap();
    assert_eq!(Some(elevation.get()), field.elevation_ft);
    planning.descent(DescentTouch::Target);
    let PageView::Utilities(UtilitiesView::Descent(DescentView::Targets(lines))) = planning.page()
    else {
        panic!("{:?}", planning.page());
    };
    let at = lines
        .iter()
        .flatten()
        .position(|line| line.ident.as_str() == "ALPHA");
    planning.descent(DescentTouch::Line(at.unwrap()));
    assert_eq!(planning.end_name(), "ALPHA");
    assert!(!planning.end().is_last);
    assert_eq!(planning.end().elevation, None);
    assert!(planning.is_as_far(planning.total_nm(1)));
    // One more before it moves it down the plan, and it is the same.
    let extra = planning.world.named("KTST", planning.at()).remove(0);
    planning.edit(PlanEdit::Insert(1, extra.into()));
    assert_eq!(planning.end_name(), "ALPHA");
    assert!(planning.is_as_far(planning.total_nm(2)));
    // Without it the last is the end again.
    planning.edit(PlanEdit::Remove(2));
    assert_eq!(planning.end_name(), "KTST");
}

/// Sec. 14.1.6 takes the last waypoint of the plan. That this is the last of the missed approach
/// where an approach is loaded is assumed; the list has the runway too.
#[test]
fn with_an_approach_the_last_waypoint_is_that_of_the_missed_approach() {
    let mut planning = Planning::descending(&["BRAVO", "KTST"]);
    let load = PlanCommand::Load {
        airport: "KTST".into(),
        key: "R09".into(),
        transition: None,
        activate: false,
    };
    planning.display(load).unwrap();
    planning.step();
    planning.step();
    let idents = planning.idents();
    let runway = idents.iter().position(|ident| *ident == "RW09").unwrap();
    assert!(runway + 1 < idents.len(), "{idents:?}");
    assert!(planning.end().is_last);
    assert_eq!(idents.last().copied(), Some(planning.end_name().as_str()));
    planning.descent(DescentTouch::Target);
    let line = loop {
        let PageView::Utilities(UtilitiesView::Descent(DescentView::Targets(lines))) =
            planning.page()
        else {
            panic!("{:?}", planning.page());
        };
        let mut idents = lines.iter().map(|line| line.map(|line| line.ident));
        match idents.position(|ident| ident.is_some_and(|ident| ident.as_str() == "RW09")) {
            Some(line) => break line,
            None => planning.touch(Touch::Down),
        }
    };
    planning.descent(DescentTouch::Line(line));
    assert_eq!(planning.end_name(), "RW09");
    assert!(!planning.end().is_last);
}

/// A hold at the end of the missed approach is no waypoint of its own, and nobody knows how long the
/// aircraft stays there.
#[test]
fn the_hold_behind_the_last_waypoint_is_not_the_end_of_the_descent() {
    let mut planning = Planning::descending(&["BRAVO", "KTST"]);
    planning.world = World::coded();
    let load = PlanCommand::Load {
        airport: "KTST".into(),
        key: "R09Y".into(),
        transition: Some("INTER".into()),
        activate: false,
    };
    planning.display(load).unwrap();
    planning.step();
    planning.step();
    let listed = planning.flown().listed(&[]);
    let [.., before, hold] = listed.as_slice() else {
        panic!("{listed:?}");
    };
    assert!(planning.flown().plan.legs.last().unwrap().is_hold());
    assert_eq!(hold.total_nm, None);
    assert_eq!(planning.end_name(), "MISSN");
    assert!(planning.end().is_last);
    assert!(planning.is_as_far(before.total_nm.unwrap()));
}

/// Of two points of one name the crew has chosen the one at that place. The list begins with the end
/// of the first leg.
#[test]
fn of_two_waypoints_that_are_called_alike_the_nearer_place_counts() {
    let idents = ["BRAVO", "ALPHA", "KTST", "ALPHA", "BRAVO"];
    let planning = Planning::descending(&idents);
    let mut first = planning.clone_with(|_| {});
    first.descent(DescentTouch::Target);
    first.descent(DescentTouch::Line(0));
    assert_eq!(first.end_name(), "ALPHA");
    assert!(first.is_as_far(first.total_nm(1)));
    let field = first.world.named("KTST", first.at()).remove(0);
    first.edit(PlanEdit::Insert(0, field.into()));
    assert!(first.is_as_far(first.total_nm(2)));

    let mut second = planning;
    second.descent(DescentTouch::Target);
    second.descent(DescentTouch::Line(2));
    assert_eq!(second.end_name(), "ALPHA");
    assert!(second.is_as_far(second.total_nm(3)));
    second.edit(PlanEdit::Remove(2));
    assert!(second.is_as_far(second.total_nm(2)));
}

/// Behind it the way since then counts, so that a descent can end there.
#[test]
fn a_waypoint_behind_the_aircraft_is_as_far_as_the_plan_has_led_since() {
    let mut planning = Planning::descending(&["KTST", "BRAVO", "ALPHA", "KTST"]);
    planning.descent(DescentTouch::Target);
    planning.descent(DescentTouch::Line(0));
    planning.display(PlanCommand::ActivateLeg(3)).unwrap();
    planning.step();
    assert_eq!(planning.flown().active_index(), Some(3));
    let points = [1, 2, 3].map(|place| {
        let legs = &planning.flown().plan.legs;
        legs[place].point().unwrap().at
    });
    let track_deg = points[1].course_deg(points[2]);
    let since_nm = points[0].distance_nm(points[1]) + 0.5;
    let fix = planning.bench.readings.navigator.fix.as_mut().unwrap();
    fix.at = points[1].moved(track_deg, 0.5);
    planning.step();
    planning.step();
    let end = planning.end();
    assert_eq!(end.waypoint.ident.as_str(), "BRAVO");
    assert!((end.ahead_nm.unwrap() + since_nm).abs() < 0.05, "{end:?}");
}

/// A direct course to somewhere else has only its own end.
#[test]
fn a_direct_course_outside_the_plan_is_descended_along_to_its_end() {
    let mut planning = Planning::descending(&["BRAVO", "KTST"]);
    let alpha = planning.world.named("ALPHA", planning.at()).remove(0);
    let far_nm = planning.at().distance_nm(alpha.at);
    let direct = PlanCommand::DirectTo(alpha.into(), None);
    planning.display(direct).unwrap();
    planning.step();
    planning.step();
    assert_eq!(
        planning.flown().leg.as_ref().unwrap().kind,
        LegKind::DirectTo
    );
    assert_eq!(planning.end_name(), "ALPHA");
    assert!(planning.end().is_last);
    let ahead_nm = planning.end().ahead_nm.unwrap();
    assert!((ahead_nm - far_nm).abs() < 0.1, "{ahead_nm}, {far_nm}");
}

/// Sec. 14.1: neither on vectors to the final course nor behind the final approach fix.
#[test]
fn an_approach_that_is_joined_ends_the_calculator() {
    let mut planning = Planning::descending(&["BRAVO", "KTST"]);
    let load = PlanCommand::Load {
        airport: "KTST".into(),
        key: "R09".into(),
        transition: None,
        activate: false,
    };
    planning.display(load).unwrap();
    planning.step();
    assert!(!planning.end().is_final);
    planning.display(PlanCommand::VectorsToFinal).unwrap();
    planning.step();
    planning.step();
    assert!(planning.flown().on_vectors() && planning.end().is_final);
    let runway = planning.idents().iter().position(|ident| *ident == "RW09");
    let before = runway.unwrap() - 1;
    planning.display(PlanCommand::ActivateLeg(before)).unwrap();
    planning.step();
    planning.step();
    assert!(!planning.end().is_final, "the fix is ahead");
    planning
        .display(PlanCommand::ActivateLeg(before + 1))
        .unwrap();
    planning.step();
    planning.step();
    assert!(planning.end().is_final);
}

/// The time and the vertical speed are those that the figures of the display give.
#[test]
fn the_unit_descends_along_the_plan_of_the_display() {
    let mut planning = Planning::descending(&["BRAVO", "KTST"]);
    planning.descent(DescentTouch::Number(DescentNumber::Altitude));
    planning.touch(Touch::Digit(0));
    planning.touch(Touch::Enter);
    planning.descent(DescentTouch::Reference);
    let PageView::Utilities(UtilitiesView::Descent(DescentView::Shown(page))) = planning.page()
    else {
        panic!("{:?}", planning.page());
    };
    let altitude_ft = planning.bench.suite.flight.altitude_ft.unwrap();
    let kt = planning
        .bench
        .readings
        .navigator
        .fix
        .unwrap()
        .ground_speed_kt;
    let ahead_nm = planning.total_nm(1) - page.numbers[2];
    let wanted_fpm = -altitude_ft / (ahead_nm / kt * 60.0);
    let required_fpm = page.required_fpm.unwrap();
    assert!(
        (required_fpm - wanted_fpm).abs() < 0.5,
        "{required_fpm}, {wanted_fpm}"
    );
    let to_top_s = (ahead_nm / kt * 60.0 - altitude_ft / page.numbers[1]) * 60.0;
    match page.status {
        DescentStatus::Ahead(time) => assert!((time.get() - to_top_s).abs() < 1.0),
        status => assert!(to_top_s < 60.0, "{status:?}, {to_top_s}"),
    }
}
