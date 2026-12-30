//! The picture of a procedure before it is in the plan (190-01004-03 Rev. P, sec. 6.4 and
//! fig. 6-20).

use sim3x_avionics::navdata::EmptyNavDb;
use sim3x_navigator::{ApproachFix, Preview, PreviewRow};

use super::*;

/// The approach with a way in from a hold, one from a procedure turn, and one round an arc.
fn with_ways_in() -> Planning {
    let mut planning = Planning::to_the_field();
    let coded = World::coded().procedures.into_iter();
    planning.world.procedures = coded.filter(|it| it.head.title == "RNAV Y 09").collect();
    planning
}

/// The picture of it by way of this transition.
fn looked_at(planning: &mut Planning, transition: &str) -> Preview {
    planning.procedure(ProcedureTouch::Kind(ProcedureKind::Approach));
    planning.select(SelectionKey::Procedure);
    let names = planning.named_in_list();
    let line = names.iter().position(|name| name == "RNAV Y 09").unwrap();
    planning.procedure(ProcedureTouch::Choose(line));
    planning.select(SelectionKey::Transition);
    let line = |planning: &Planning| {
        let names = planning.named_in_list();
        names.iter().position(|name| name == transition)
    };
    if line(planning).is_none() {
        planning.touch(Touch::Down);
    }
    let line = line(planning).unwrap();
    planning.procedure(ProcedureTouch::Choose(line));
    planning.select(SelectionKey::Preview);
    planning.bench.told.navigator.preview.unwrap()
}

fn rows(preview: &Preview) -> Vec<PreviewRow> {
    preview.rows.into_iter().flatten().collect()
}

/// The points on the map, by whether they are on a way that was not chosen.
fn marks(preview: &Preview, is_aside: bool) -> Vec<String> {
    let marks = preview.map.marks.iter().flatten();
    let marks = marks.filter(|mark| mark.is_aside == is_aside);
    marks
        .map(|mark| mark.point.ident.as_str().to_owned())
        .collect()
}

#[test]
fn the_points_of_an_approach_are_listed_with_what_they_are_for() {
    let mut planning = with_ways_in();
    // Those from vectors, a hold, a procedure turn and the arc.
    let preview = looked_at(&mut planning, "NORTH");
    let listed: Vec<_> = rows(&preview)
        .iter()
        .map(|row| (row.ident.as_str().to_owned(), row.fix, row.is_arc))
        .collect();
    let row = |ident: &str, fix, is_arc| (ident.to_owned(), fix, is_arc);
    use ApproachFix::{Final, Initial, MissedHold, MissedPoint};
    let first = [
        row("NORTH", Some(Initial), false),
        row("INTER", None, true),
        row("FINAL", Some(Final), false),
        row("STEPD", None, false),
        row("RW09", Some(MissedPoint), false),
        row("600FT", None, false),
    ];
    assert_eq!(listed[..6], first);
    let last = rows(&preview);
    let [turn, missed, hold] = &last[6..] else {
        panic!("{listed:?}");
    };
    assert!(turn.course.is_some_and(|course| course.is_all));
    assert_eq!(missed.fix, Some(MissedHold));
    assert_eq!((hold.kind, hold.fix), (RowKind::Hold, None));
    assert_eq!(preview.count, 9);
    // Nobody flies it, and it is in no plan yet.
    assert!(last.iter().all(|row| !row.is_active));
    assert_eq!(preview.map.aircraft, None);
    assert_eq!(planning.flown().plan.legs.len(), 2);
}

/// Where the climb ends depends on how fast the aircraft is and how it climbs, so the line tells.
#[test]
fn the_altitude_to_which_a_leg_climbs_stands_where_its_line_ends() {
    let mut planning = with_ways_in();
    let preview = looked_at(&mut planning, "NORTH");
    let place = |ident: &str| {
        let mut marks = preview.map.marks.iter().flatten();
        let mark = marks.find(|mark| mark.point.ident.as_str() == ident);
        mark.unwrap_or_else(|| panic!("no {ident}")).at
    };
    let (runway, climbed) = (place("RW09"), place("600FT"));
    // It climbs straight ahead, to the east.
    assert!(climbed[0] > runway[0], "{runway:?} {climbed:?}");
    assert!((climbed[1] - runway[1]).abs() < 0.05);
    let mut corners = preview.map.corners.iter().flatten();
    let near = |at: [f32; 2]| (at[0] - climbed[0]).hypot(at[1] - climbed[1]) < 0.05;
    assert!(corners.any(|corner| near(corner.at)));
    // The turn behind it has no end that can be told.
    assert_eq!(marks(&preview, false).len(), 7);
}

/// Every way in is drawn to where it meets the one that was chosen.
#[test]
fn the_ways_that_were_not_chosen_are_drawn_beside_it() {
    let mut planning = with_ways_in();
    let preview = looked_at(&mut planning, "Vectors");
    assert_eq!(marks(&preview, true), ["NORTH"]);
    let on_the_way = marks(&preview, false);
    assert!(on_the_way.contains(&"INTER".to_owned()), "{on_the_way:?}");
    let corners: Vec<_> = preview.map.corners.iter().flatten().collect();
    let begins = corners.iter().position(|corner| corner.is_aside).unwrap();
    assert!(begins > 0, "what was chosen is drawn first");
    let (chosen, aside) = corners.split_at(begins);
    assert!(aside.iter().all(|corner| corner.is_aside));
    assert!(aside.len() > 3, "round an arc: {aside:?}");
    let mark = |ident: &str| {
        let mut marks = preview.map.marks.iter().flatten();
        let mark = marks.find(|mark| mark.point.ident.as_str() == ident);
        mark.unwrap().at
    };
    let is_at = |ident: &str, at: [f32; 2]| {
        let to = mark(ident);
        (at[0] - to[0]).hypot(at[1] - to[1]) < 0.1
    };
    let last = aside.last().unwrap().at;
    assert!(is_at("INTER", last), "{last:?} {:?}", mark("INTER"));
    assert!(chosen.iter().any(|corner| is_at("INTER", corner.at)));

    let mut planning = with_ways_in();
    let preview = looked_at(&mut planning, "NORTH");
    assert_eq!(marks(&preview, true), [""; 0], "the others begin on it");
    let corners = preview.map.corners.iter().flatten();
    assert_eq!(corners.filter(|corner| corner.is_aside).count(), 0);
}

/// A way that was not chosen to an arrival is one for another flight.
#[test]
fn an_arrival_is_drawn_by_itself() {
    let mut planning = Planning::to_the_field();
    let mut arrival = coded(Kind::Arrival, "COMES2", &["COAST", "NEAR"]);
    let other = coded(Kind::Arrival, "COMES2", &["OTHER", "NEAR"]);
    let ways = other.ways.into_iter();
    let ways = ways.map(|(_, legs)| (Some("OTHER".to_owned()), legs));
    arrival.ways.extend(ways);
    arrival.head.transitions.push("OTHER".to_owned());
    planning.world.procedures = std::vec![arrival];
    planning.procedure(ProcedureTouch::Kind(ProcedureKind::Arrival));
    planning.select(SelectionKey::Procedure);
    planning.procedure(ProcedureTouch::Choose(0));
    planning.select(SelectionKey::Transition);
    assert_eq!(planning.named_in_list(), ["COAST", "OTHER"]);
    planning.procedure(ProcedureTouch::Choose(0));
    planning.select(SelectionKey::Preview);
    let preview = planning.bench.told.navigator.preview.unwrap();
    assert_eq!(marks(&preview, false), ["COAST", "NEAR"]);
    assert_eq!(marks(&preview, true), [""; 0]);
}

/// The databases are asked once, and the picture stays as long as the page.
#[test]
fn the_picture_of_a_procedure_is_put_together_once() {
    let mut planning = with_ways_in();
    let shown = looked_at(&mut planning, "Vectors");
    let (stack, suite) = (&planning.bench.stack, &planning.bench.suite);
    let again = planning.stations.preview(stack, suite, &EmptyNavDb);
    assert_eq!(again, Some(shown));
}

/// The key beside the picture does what that of the page does.
#[test]
fn an_approach_is_flown_from_its_picture() {
    let mut planning = with_ways_in();
    looked_at(&mut planning, "NORTH");
    planning.select(SelectionKey::LoadAndActivate);
    assert_eq!(planning.flies_to(), "NORTH");
    let loaded = planning.flown().plan.procedure(Kind::Approach).unwrap();
    assert_eq!(loaded.transition.as_deref(), Some("NORTH"));
}

/// Fig. 4-82.
#[test]
fn a_procedure_in_the_plan_has_a_row_before_its_points() {
    let mut planning = Planning::to_the_field();
    planning.choose_approach(Some(1));
    planning.select(SelectionKey::Load);
    planning.plan(PlanTouch::Menu);
    planning.plan(PlanTouch::Key(PlanKey::Preview));
    let preview = planning.bench.told.navigator.preview.unwrap();
    let rows = rows(&preview);
    let idents: Vec<_> = rows.iter().map(|row| row.ident.as_str()).collect();
    let approach = ["", "ALPHA", "INTER", "FINAL", "RW09", "MISSD"];
    assert_eq!(idents[..2], ["BRAVO", "KTST"]);
    assert_eq!(idents[2..], approach);
    assert_eq!(rows[2].kind, RowKind::Procedure(ProcedureKind::Approach));
    assert_eq!(preview.count, 8);
    let [departure, arrival, approach] = preview.procedures;
    assert_eq!((departure, arrival), (None, None));
    assert_eq!(approach.unwrap().name.as_str(), "RNAV 09");
    // It is no point on the map.
    assert_eq!(preview.map.marks.iter().flatten().count(), 7);
}
