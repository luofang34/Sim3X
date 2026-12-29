//! What is flown on the legs of a procedure that lead to no waypoint (190-01004-03 Rev. P,
//! fig. 6-7).

use std::format;

use sim3x_avionics::legs::{Code, Given, Leg, Path};
use sim3x_navigator::{CourseBy, LegCourse, WaypointKey};

use super::*;

/// What is flown there, its true direction and whether it is all that there is to tell, with what
/// ends it.
type Told = (Option<(CourseBy, f64, bool)>, String);

fn told(course: Option<LegCourse>, ident: &str) -> Told {
    let course = course.map(|course| (course.by, course.direction.get(), course.is_all));
    (course, ident.to_owned())
}

/// The missed approach of the coded procedure climbs on a course and turns onto a heading.
/// `changed` has the climb on a heading and higher than the aircraft is, and the crew to end the
/// turn.
fn missing(changed: bool) -> Planning {
    let mut published = World::coded().procedures;
    published.retain(|it| it.head.title == "RNAV Y 09");
    let ways = published.iter_mut().flat_map(|it| &mut it.ways);
    let legs = ways.flat_map(|(_, legs)| legs);
    for leg in legs.filter(|leg| changed && leg.point.is_none()) {
        let climbs = matches!(leg.leg.path(), Path::Course { .. });
        let (code, course_deg, altitude_ft) = if climbs {
            (Code::Va, 90.0, Some(9_000.0))
        } else {
            (Code::Vm, 0.0, None)
        };
        let given = Given {
            course_deg: Some(course_deg),
            altitude_ft,
            ..Given::default()
        };
        let role = leg.leg.role;
        leg.leg = Leg::coded(code, &given).unwrap();
        leg.leg.role = role;
    }
    Planning::with_approach(published, 1)
}

fn rows(planning: &Planning) -> Vec<Told> {
    let rows = planning.bench.told.navigator.plan.unwrap().rows;
    let rows = rows.into_iter().flatten();
    // The way to a waypoint tells none, also along a course.
    rows.filter(|row| row.kind == RowKind::Leg || row.course.is_some())
        .map(|row| told(row.course, row.ident.as_str()))
        .collect()
}

#[test]
fn a_leg_to_no_waypoint_tells_what_is_flown_and_what_ends_it() {
    let north = (-VARIATION_DEG).rem_euclid(360.0);
    let turn = format!("HDG {north:03.0}");
    let (course, heading) = (CourseBy::Course, CourseBy::Heading);
    assert_eq!(
        rows(&missing(false)),
        [
            (Some((course, 90.0, false)), "600FT".to_owned()),
            (Some((heading, 0.0, true)), turn),
        ]
    );
    // Behind the turn the procedure goes on, so the crew can expect vectors to there.
    assert_eq!(
        rows(&missing(true)),
        [
            (Some((heading, 90.0, false)), "9000FT".to_owned()),
            (Some((heading, 0.0, false)), "Vectors".to_owned()),
        ]
    );
}

/// The unit names the row by what ends the leg, and the plan finds it again.
#[test]
fn the_crew_flies_such_a_leg_from_its_row() {
    let mut planning = missing(true);
    let place = |planning: &Planning| planning.flown().active_index().unwrap();
    let legs = planning.flown().plan.legs.iter();
    let climb = legs.clone().position(|leg| leg.ends_at().is_none());
    let climb = climb.unwrap();
    planning
        .display(PlanCommand::ActivateLeg(climb - 1))
        .unwrap();
    planning.step();
    planning.touch(Touch::Back);
    planning.touch(Touch::Home(HomeKey::FlightPlan));
    let line = planning
        .lines()
        .iter()
        .position(|line| line.course.is_some());
    planning.plan(PlanTouch::Point(line.unwrap()));
    planning.plan(PlanTouch::Waypoint(WaypointKey::Activate));
    planning.plan(PlanTouch::Accept);
    assert_eq!(place(&planning), climb);
    let leg = planning.bench.told.navigator.leg.unwrap();
    let to = told(leg.to.course, leg.to.ident.as_str());
    let flown = (CourseBy::Heading, 90.0, false);
    assert_eq!(to, (Some(flown), "9000FT".to_owned()));
    let next = leg.next.unwrap();
    assert_eq!(next.ident.as_str(), "Vectors");
}
