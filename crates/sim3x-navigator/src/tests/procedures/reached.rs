//! The ways to these pages from the flight plan and from what is known of an airport
//! (190-01004-03 Rev. P, sec. 4.2.1.6 and 7.2.3).

use super::*;

/// With the options of the point at `row` of a plan from KBOI to KTWF.
fn options_at(row: usize) -> Bench {
    let mut bench = opened(nothing_loaded());
    bench.touch(Touch::Back).unwrap();
    bench.touch(Touch::Home(HomeKey::FlightPlan)).unwrap();
    bench.touch(Touch::Plan(PlanTouch::Point(row))).unwrap();
    bench
}

fn at_point(bench: &mut Bench, key: WaypointKey) {
    bench.touch(Touch::Plan(PlanTouch::Waypoint(key))).unwrap();
    bench.look_up_procedures();
}

/// The list of all that the airport at `row` has.
fn listed_at(row: usize) -> Bench {
    let mut bench = options_at(row);
    at_point(&mut bench, WaypointKey::Info);
    let procedures = InfoTouch::Airport(AirportKey::Procedures);
    bench.touch(Touch::Info(procedures)).unwrap();
    bench.look_up_procedures();
    bench
}

#[test]
fn the_options_of_an_airport_lead_to_its_procedures() {
    let mut bench = options_at(0);
    at_point(&mut bench, WaypointKey::LoadProcedure);
    assert!(matches!(shown(&bench), ProceduresView::Overview(_)));
    bench.do_it(ProcedureTouch::Kind(ProcedureKind::Approach));
    assert_eq!(selection(&bench).airport, Some(text("KBOI")));
    // It leads back to where the crew came from.
    for _ in 0..3 {
        bench.touch(Touch::Back).unwrap();
    }
    assert!(matches!(bench.view().page, PageView::Planning(_)));
}

#[test]
fn one_that_is_loaded_from_there_leads_to_the_plan() {
    let mut bench = options_at(1);
    at_point(&mut bench, WaypointKey::LoadProcedure);
    bench.do_it(ProcedureTouch::Kind(ProcedureKind::Approach));
    bench.select(SelectionKey::Procedure);
    bench.do_it(ProcedureTouch::Choose(0));
    bench.select(SelectionKey::Load);
    let page = bench.view().page;
    assert!(
        matches!(page, PageView::Planning(PlanPageView::List(_))),
        "{page:?}"
    );
    bench.touch(Touch::Back).unwrap();
    assert!(matches!(bench.view().page, PageView::Home(_)));
}

/// What is in the plan of another airport stays out of the way.
#[test]
fn the_options_of_what_is_loaded_are_those_of_its_airport() {
    for (row, is_loaded) in [(0, false), (1, true)] {
        let mut bench = options_at(row);
        bench.inputs.procedures = Some(Procedures {
            loaded: [None, None, Some(loaded("RNAV 26"))],
            ..nothing_loaded()
        });
        at_point(&mut bench, WaypointKey::LoadProcedure);
        bench.do_it(ProcedureTouch::Kind(ProcedureKind::Approach));
        let is_options = matches!(shown(&bench), ProceduresView::Options(_));
        assert_eq!(is_options, is_loaded, "{row}");
    }
}

#[test]
fn a_procedure_is_chosen_among_all_that_an_airport_has() {
    let mut bench = listed_at(1);
    assert_eq!(rows(&bench).0, ["RNAV 01", "RNAV 02", "MOTIF3"]);
    bench.do_it(ProcedureTouch::Choose(1));
    let view = selection(&bench);
    assert_eq!(view.airport, Some(text("KTWF")));
    assert_eq!(view.chosen, Some(approach(2)));
    assert_eq!(view.transition, Some(Transition::Vectors));
    bench.touch(Touch::Back).unwrap();
    bench.look_up_procedures();
    assert_eq!(rows(&bench).0.len(), 3);

    bench.do_it(ProcedureTouch::Choose(2));
    assert_eq!(selection(&bench).kind, ProcedureKind::Arrival);
    bench.select(SelectionKey::Transition);
    bench.do_it(ProcedureTouch::Choose(1));
    bench.select(SelectionKey::Load);
    assert!(matches!(
        bench.requested(),
        Some(ProcedureRequest::Load { .. })
    ));
    assert!(matches!(bench.view().page, PageView::Planning(_)));
}

/// A departure goes on with its lists there too.
#[test]
fn a_departure_from_that_list_is_put_together_as_ever() {
    let mut bench = listed_at(0);
    bench.touch(Touch::Down).unwrap();
    bench.look_up_procedures();
    assert_eq!(rows(&bench).0, ["RNAV 02", "PLAIN1", "SNAKO1"]);
    bench.do_it(ProcedureTouch::Choose(2));
    for _ in 0..2 {
        bench.do_it(ProcedureTouch::Choose(0));
    }
    let view = selection(&bench);
    assert_eq!(view.transition, Some(Transition::Vectors));
    assert_eq!(view.runway, Some(ForRunway::One(text("RW07"))));
}
