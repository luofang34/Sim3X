//! Departures and arrivals (190-01004-03 Rev. P, sec. 6.2 and 6.3).

use super::*;

fn route(kind: ProcedureKind, name: &str) -> Procedure {
    Procedure {
        key: text(name),
        kind,
        name: text(name),
        level: None,
        channel: None,
        transition: None,
        runway: None,
    }
}

/// A departure with nothing to choose.
fn plain() -> Procedure {
    Procedure {
        transition: Some(Transition::None),
        runway: Some(ForRunway::All),
        ..route(ProcedureKind::Departure, "PLAIN1")
    }
}

/// An arrival that is the same for all runways.
fn for_all() -> Procedure {
    Procedure {
        runway: Some(ForRunway::All),
        ..route(ProcedureKind::Arrival, "MOTIF3")
    }
}

/// Departures at KBOI, and an arrival at KTWF.
pub(super) fn of(airport: Text<8>, kind: ProcedureKind) -> Vec<ProcedureRow> {
    let routes = match (airport.as_str(), kind) {
        ("KBOI", ProcedureKind::Departure) => vec![plain(), route(kind, "SNAKO1")],
        ("KTWF", ProcedureKind::Arrival) => vec![for_all()],
        _ => Vec::new(),
    };
    routes.into_iter().map(ProcedureRow::Procedure).collect()
}

/// The page with the procedures, with `kind` touched.
fn chosen_at(kind: ProcedureKind) -> Bench {
    let mut bench = opened(nothing_loaded());
    bench.do_it(ProcedureTouch::Kind(kind));
    bench
}

fn list(bench: &Bench) -> ProcedureList {
    match shown(bench) {
        ProceduresView::List(view) => view.list,
        page => panic!("{page:?}"),
    }
}

/// Sec. 6.2: the lists follow one another, and the page shows what came of it.
#[test]
fn a_departure_is_put_together_list_by_list() {
    let mut bench = chosen_at(ProcedureKind::Departure);
    assert_eq!(rows(&bench).0, ["PLAIN1", "SNAKO1"]);
    bench.do_it(ProcedureTouch::Choose(1));
    let (airport, key) = (text("KBOI"), text("SNAKO1"));
    assert_eq!(list(&bench), ProcedureList::Transitions { airport, key });
    bench.do_it(ProcedureTouch::Choose(1));
    assert_eq!(list(&bench), ProcedureList::Runways { airport, key });
    assert_eq!(rows(&bench).0, ["RW07", "RW25"]);
    bench.do_it(ProcedureTouch::Choose(1));

    let view = selection(&bench);
    assert_eq!(view.transition, Some(Transition::Fix(text("DRYAD"))));
    assert_eq!(view.runway, Some(ForRunway::One(text("RW25"))));
    let whole = [
        SelectionKey::Airport,
        SelectionKey::Procedure,
        SelectionKey::Transition,
        SelectionKey::Runway,
        SelectionKey::Preview,
        SelectionKey::Load,
    ];
    assert_eq!(keys(&bench), whole);
    for other in [SelectionKey::Channel, SelectionKey::LoadAndActivate] {
        let touch = ProcedureTouch::Selection(other);
        assert_eq!(bench.of_procedures(touch), REFUSED);
    }
    bench.select(SelectionKey::Load);
    let load = ProcedureRequest::Load {
        way: ProcedureWay {
            airport,
            key,
            transition: Some(text("DRYAD")),
            runway: Some(text("RW25")),
        },
        activates: false,
    };
    assert_eq!(bench.requested(), Some(load));
    assert!(matches!(bench.view().page, PageView::Planning(_)));
}

/// One of them is changed without the others.
#[test]
fn a_list_that_is_left_leads_back_to_the_page() {
    let mut bench = chosen_at(ProcedureKind::Departure);
    bench.do_it(ProcedureTouch::Choose(1));
    bench.do_it(ProcedureTouch::Choose(1));
    bench.touch(Touch::Back).unwrap();
    let view = selection(&bench);
    assert_eq!(view.transition, Some(Transition::Fix(text("DRYAD"))));
    assert_eq!(view.runway, None);
    let touch = ProcedureTouch::Selection(SelectionKey::Load);
    assert_eq!(bench.of_procedures(touch), REFUSED);
    bench.select(SelectionKey::Runway);
    bench.do_it(ProcedureTouch::Choose(0));
    bench.select(SelectionKey::Transition);
    bench.do_it(ProcedureTouch::Choose(2));
    let view = selection(&bench);
    assert_eq!(view.transition, Some(Transition::Fix(text("HAZZL"))));
    assert_eq!(view.runway, Some(ForRunway::One(text("RW07"))));
}

#[test]
fn nobody_is_asked_where_there_is_no_choice() {
    let mut bench = chosen_at(ProcedureKind::Departure);
    bench.do_it(ProcedureTouch::Choose(0));
    let view = selection(&bench);
    assert_eq!(view.chosen, Some(plain()));
    bench.select(SelectionKey::Load);
    let Some(ProcedureRequest::Load { way, .. }) = bench.requested() else {
        panic!("nothing is loaded");
    };
    assert_eq!((way.transition, way.runway), (None, None));
}

/// Sec. 6.3: the page comes first, and each key of it leads to its list.
#[test]
fn an_arrival_is_put_together_on_its_page() {
    let mut bench = chosen_at(ProcedureKind::Arrival);
    let first = [SelectionKey::Airport, SelectionKey::Procedure];
    assert_eq!(keys(&bench), first);
    bench.select(SelectionKey::Procedure);
    bench.do_it(ProcedureTouch::Choose(0));
    let view = selection(&bench);
    assert_eq!((view.transition, view.runway), (None, Some(ForRunway::All)));
    let touch = ProcedureTouch::Selection(SelectionKey::Load);
    assert_eq!(bench.of_procedures(touch), REFUSED);
    bench.select(SelectionKey::Transition);
    bench.do_it(ProcedureTouch::Choose(1));
    bench.select(SelectionKey::Load);
    let load = ProcedureRequest::Load {
        way: ProcedureWay {
            airport: text("KTWF"),
            key: text("MOTIF3"),
            transition: Some(text("DRYAD")),
            runway: None,
        },
        activates: false,
    };
    assert_eq!(bench.requested(), Some(load));
}
