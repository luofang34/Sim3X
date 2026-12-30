//! The picture of a procedure before it is loaded (190-01004-03 Rev. P, sec. 6.2 to 6.4).

use super::super::plan::preview::picture;
use super::*;

/// The approach R01 by way of DRYAD.
const WAY: usize = 1;

/// The page of an approach with everything chosen.
fn chosen() -> Bench {
    let mut bench = opened(nothing_loaded());
    choose(&mut bench);
    bench
}

/// Chooses it, from the page with the procedures of the plan.
fn choose(bench: &mut Bench) {
    bench.do_it(ProcedureTouch::Kind(ProcedureKind::Approach));
    bench.select(SelectionKey::Procedure);
    bench.do_it(ProcedureTouch::Choose(0));
    bench.select(SelectionKey::Transition);
    bench.do_it(ProcedureTouch::Choose(WAY));
}

fn way() -> ProcedureWay {
    ProcedureWay {
        airport: text("KTWF"),
        key: text("R01"),
        transition: Some(text("DRYAD")),
        runway: None,
    }
}

/// What the picture shows, told as one over nine points.
fn looked_at(bench: &mut Bench) -> PreviewView {
    bench.select(SelectionKey::Preview);
    let asked = bench.unit.preview();
    bench.inputs.page = asked.map(|asked| PageAnswer::Preview(picture(asked, 9, 10.0)));
    bench.wait(STEP_S);
    match bench.view().page {
        PageView::Planning(PlanPageView::Preview(page)) => page,
        page => panic!("{page:?}"),
    }
}

/// Fig. 6-20.
#[test]
fn an_approach_is_looked_at_and_activated_from_its_picture() {
    let mut bench = chosen();
    let put_together = selection(&bench);
    let page = looked_at(&mut bench);
    let asked = PreviewAsked {
        of: PreviewOf::Procedure(way()),
        range: None,
        from: 0,
    };
    assert_eq!(bench.unit.preview(), Some(asked));
    assert_eq!(page.of, asked.of);
    assert_eq!(page.procedure, Some(put_together), "its title");
    assert_eq!(page.lines.iter().flatten().count(), 8);
    let key = SelectionKey::LoadAndActivate;
    assert_eq!(
        bench.view().right,
        Right::LoadProcedure(ProcedureKind::Approach, key)
    );
    assert_eq!(bench.view().left.back, Some(BackKey::Back));

    // The way back leads to what was chosen.
    bench.touch(Touch::Back).unwrap();
    assert_eq!(selection(&bench), put_together);

    looked_at(&mut bench);
    for touch in [
        ProcedureTouch::Selection(SelectionKey::Load),
        ProcedureTouch::Selection(SelectionKey::Airport),
        ProcedureTouch::Accept,
    ] {
        assert_eq!(bench.of_procedures(touch), REFUSED, "{touch:?}");
    }
    let closer = Touch::Plan(PlanTouch::Preview(PreviewTouch::In));
    assert_eq!(bench.touch(closer), REFUSED);
    bench.select(key);
    let load = ProcedureRequest::Load {
        way: way(),
        activates: true,
    };
    assert_eq!(bench.requested(), Some(load));
    let page = bench.view().page;
    assert!(matches!(page, PageView::Planning(PlanPageView::List(_))));
    bench.touch(Touch::Back).unwrap();
    assert!(matches!(bench.view().page, PageView::Home(_)));
}

#[test]
fn its_picture_stays_while_another_request_waits() {
    let mut bench = chosen();
    bench.select(SelectionKey::Load);
    bench.touch(Touch::Back).unwrap();
    bench.touch(Touch::Home(HomeKey::Procedures)).unwrap();
    choose(&mut bench);
    let page = looked_at(&mut bench);
    let key = SelectionKey::LoadAndActivate;
    let touch = ProcedureTouch::Selection(key);
    assert_eq!(bench.of_procedures(touch), REFUSED);
    let shown = PageView::Planning(PlanPageView::Preview(page));
    assert_eq!(bench.view().page, shown);
    let load = |activates| {
        let way = way();
        Some(ProcedureRequest::Load { way, activates })
    };
    assert_eq!(bench.requested(), load(false), "the first is not lost");
    bench.select(key);
    assert_eq!(bench.requested(), load(true));
}

/// Fig. 6-6 and 6-13.
#[test]
fn a_departure_and_an_arrival_are_loaded_from_their_picture() {
    for kind in [ProcedureKind::Departure, ProcedureKind::Arrival] {
        let mut bench = opened(nothing_loaded());
        bench.do_it(ProcedureTouch::Kind(kind));
        if kind == ProcedureKind::Arrival {
            bench.select(SelectionKey::Procedure);
        }
        bench.do_it(ProcedureTouch::Choose(0));
        if kind == ProcedureKind::Arrival {
            let too_early = ProcedureTouch::Selection(SelectionKey::Preview);
            assert_eq!(bench.of_procedures(too_early), REFUSED);
            bench.select(SelectionKey::Transition);
            bench.do_it(ProcedureTouch::Choose(1));
        }
        looked_at(&mut bench);
        let key = SelectionKey::Load;
        assert_eq!(bench.view().right, Right::LoadProcedure(kind, key));
        bench.select(key);
        let Some(ProcedureRequest::Load { activates, .. }) = bench.requested() else {
            panic!("nothing is loaded");
        };
        assert!(!activates, "{kind:?}");
    }
}
