//! What the points of an approach are for, in the plan and on the page with the guidance
//! (190-01004-03 Rev. P, fig. 4-47, 6-20, 6-22 and 8-48).

use sim3x_avionics::demo::Procedure;
use sim3x_avionics::navdata::{FixRole, ProcedureLeg};
use sim3x_navigator::ApproachFix::{self, Final, Initial, MissedHold, MissedPoint};

use super::*;

impl Planning {
    /// With the coded approach `title` by the way in at `line` of their list. The first of them
    /// are vectors.
    fn coded(title: &str, line: usize) -> Self {
        let coded = World::coded().procedures.into_iter();
        Self::with_approach(coded.filter(|it| it.head.title == title).collect(), line)
    }

    /// The same with the one approach of `published`.
    pub(super) fn with_approach(published: Vec<Procedure>, line: usize) -> Self {
        let mut planning = Self::to_the_field();
        let title = published[0].head.title.clone();
        planning.world.procedures = published;
        planning.procedure(ProcedureTouch::Kind(ProcedureKind::Approach));
        planning.select(SelectionKey::Procedure);
        let names = planning.named_in_list();
        let nth = names.iter().position(|name| *name == title).unwrap();
        planning.procedure(ProcedureTouch::Choose(nth));
        planning.select(SelectionKey::Transition);
        planning.procedure(ProcedureTouch::Choose(line));
        planning.select(SelectionKey::Load);
        planning.touch(Touch::Back);
        planning.touch(Touch::Home(HomeKey::FlightPlan));
        planning
    }

    /// The rows of the approach: the points at their ends and what these are for.
    fn fixes(&self) -> Vec<(String, Option<ApproachFix>)> {
        let plan = self.bench.told.navigator.plan.unwrap();
        let rows = plan.rows.into_iter().flatten();
        let rows = rows.skip_while(|row| !matches!(row.kind, RowKind::Procedure(_)));
        rows.skip(1)
            .filter(|row| matches!(row.kind, RowKind::Waypoint(_) | RowKind::Hold))
            .map(|row| (row.ident.as_str().to_owned(), row.fix))
            .collect()
    }
}

fn named(rows: &[(&str, Option<ApproachFix>)]) -> Vec<(String, Option<ApproachFix>)> {
    let rows = rows.iter();
    rows.map(|(ident, fix)| ((*ident).to_owned(), *fix))
        .collect()
}

#[test]
fn the_rows_of_an_approach_tell_what_its_points_are_for() {
    // Round a hold where it begins, and by a missed approach that ends in one.
    let planning = Planning::coded("RNAV Y 09", 1);
    let rows = [
        ("INTER", Some(Initial)),
        ("INTER", None),
        ("FINAL", Some(Final)),
        ("STEPD", None),
        ("RW09", Some(MissedPoint)),
        ("MISSN", Some(MissedHold)),
        ("MISSN", None),
    ];
    assert_eq!(planning.fixes(), named(&rows));
}

/// The final approach begins with a hold there, and the missed approach comes back to it.
#[test]
fn a_hold_leaves_what_its_point_is_for_to_the_row_of_that() {
    let planning = Planning::coded("RNAV X 09", 1);
    let rows = [
        ("ASIDE", Some(Initial)),
        ("FINAL", Some(Final)),
        ("FINAL", None),
        ("RW09", Some(MissedPoint)),
        ("FINAL", Some(MissedHold)),
        ("FINAL", None),
    ];
    assert_eq!(planning.fixes(), named(&rows));
}

/// Without a leg to its point before it a hold is the only row that can tell it.
#[test]
fn a_hold_behind_another_leg_tells_what_its_point_is_for() {
    let mut published = World::coded().procedures;
    published.retain(|it| it.head.title == "RNAV Y 09");
    for (_, legs) in published.iter_mut().flat_map(|it| &mut it.ways) {
        let there = |leg: &ProcedureLeg| leg.point.as_ref().is_some_and(|it| it.ident == "MISSN");
        let place = legs.iter().position(there);
        legs.remove(place.unwrap());
    }
    let planning = Planning::with_approach(published, 1);
    let rows = planning.fixes();
    let last = [("RW09", Some(MissedPoint)), ("MISSN", Some(MissedHold))];
    assert_eq!(rows[rows.len() - 2..], named(&last));
}

/// On that page a hold stands alone, so it tells it itself.
#[test]
fn the_leg_that_is_flown_tells_what_its_points_are_for() {
    let mut planning = Planning::coded("RNAV Y 09", 1);
    let legs = planning.flown().plan.legs.iter().enumerate();
    let places: Vec<_> = legs
        .filter(|(_, leg)| leg.role() != FixRole::Enroute && leg.ends_at().is_some())
        .map(|(place, _)| place)
        .collect();
    let mut shown = Vec::new();
    for place in places {
        planning.display(PlanCommand::ActivateLeg(place)).unwrap();
        planning.step();
        let leg = planning.bench.told.navigator.leg.unwrap();
        let next = leg.next.and_then(|next| next.fix);
        shown.push((leg.to.ident.as_str().to_owned(), [leg.to.fix, next]));
    }
    let named = |ident: &str, fixes| (ident.to_owned(), fixes);
    let expected = [
        named("INTER", [Some(Initial), None]),
        named("FINAL", [Some(Final), None]),
        named("RW09", [Some(MissedPoint), None]),
        named("MISSN", [Some(MissedHold); 2]),
        named("MISSN", [Some(MissedHold), None]),
    ];
    assert_eq!(shown, expected);

    // Straight there it is for the same, and a point outside the plan for nothing.
    let legs = planning.flown().plan.legs.iter();
    let mut ends = legs.filter_map(|leg| leg.ends_at().cloned());
    let known = ends.find(|point| point.ident == "FINAL").unwrap();
    let outside = planning.world.named("ALPHA", planning.at()).remove(0);
    for (point, fix) in [(known, Some(Final)), (outside, None)] {
        let ident = point.ident;
        planning
            .display(PlanCommand::DirectTo(point.into(), None))
            .unwrap();
        planning.step();
        let to = planning.bench.told.navigator.leg.unwrap().to;
        assert_eq!((to.ident.as_str(), to.fix), (ident.as_str(), fix));
    }
}
