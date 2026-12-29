//! What is asked over whatever page there is (190-01004-03 Rev. P, sec. 6.6 and 6.7).

use super::*;

// Sec. 6.6, fig. 6-21: over whatever page there is, and before anything else on the screen.
#[test]
fn at_the_missed_approach_point_the_crew_is_asked() {
    for (key, request) in [
        (WindowKey::Remain, ProcedureRequest::RemainSuspended),
        (WindowKey::Missed, ProcedureRequest::Fly(FlyKey::Missed)),
    ] {
        let mut told = nothing_loaded();
        told.offers_missed = true;
        let mut bench = opened(told);
        assert_eq!(bench.view().window, None);
        assert_eq!(bench.touch(Touch::Window(key)), REFUSED);
        told.asks_missed = true;
        bench.inputs.procedures = Some(told);
        bench.wait(STEP_S);
        assert_eq!(bench.view().window, Some(WindowView::Missed));
        assert_eq!(bench.touch(Touch::Window(WindowKey::SkipHold)), REFUSED);
        let page = bench.view().page;
        assert_eq!(bench.touch(Touch::Back), REFUSED);
        assert_eq!(bench.touch(Touch::Messages), REFUSED);
        assert_eq!(bench.view().page, page);
        // The radio does not wait for the answer.
        bench.touch(Touch::ActiveWindow).unwrap();
        bench.touch(Touch::Window(key)).unwrap();
        assert_eq!(bench.requested(), Some(request));
        told.asks_missed = false;
        bench.inputs.procedures = Some(told);
        bench.wait(STEP_S);
        assert_eq!(bench.view().window, None);
        bench.touch(Touch::Back).unwrap();
    }
}

/// The small knob does not enter what stands under the window.
#[test]
fn no_knob_reaches_beneath_the_window() {
    let mut told = nothing_loaded();
    let mut bench = opened(told);
    bench.touch(Touch::StandbyWindow).unwrap();
    bench.touch(Touch::Digit(2)).unwrap();
    let page = bench.view().page;
    told.asks_missed = true;
    bench.inputs.procedures = Some(told);
    bench.wait(STEP_S);
    bench.unit.act(Action::Down(Key::SmallKnob)).ok();
    bench.unit.act(Action::Up(Key::SmallKnob)).ok();
    assert_eq!(bench.view().page, page);
}

/// Sec. 6.7. The question comes once the plan has been told, and only of an approach that the
/// crew has activated here.
#[test]
fn as_an_approach_is_activated_the_crew_is_asked_about_its_hold() {
    let with_hold = Procedures {
        offers_approach: true,
        offers_vectors: true,
        hold: Some(text("DRYAD")),
        ..nothing_loaded()
    };
    let activated = |key: FlyKey| {
        let mut bench = opened(with_hold);
        assert_eq!(bench.view().window, None);
        bench.do_it(ProcedureTouch::Fly(key));
        assert_eq!(bench.view().window, None);
        assert_eq!(bench.requested(), Some(ProcedureRequest::Fly(key)));
        bench.wait(STEP_S);
        bench
    };
    assert_eq!(activated(FlyKey::Vectors).view().window, None);
    for (key, request) in [
        (WindowKey::FlyHold, None),
        (WindowKey::SkipHold, Some(ProcedureRequest::SkipHold)),
    ] {
        let mut bench = activated(FlyKey::Approach);
        assert_eq!(bench.view().window, Some(WindowView::Hold(text("DRYAD"))));
        assert_eq!(bench.touch(Touch::Back), REFUSED);
        assert_eq!(bench.touch(Touch::Window(WindowKey::Missed)), REFUSED);
        bench.touch(Touch::Window(key)).unwrap();
        assert_eq!(bench.view().window, None);
        assert_eq!(bench.requested(), request);
        bench.wait(STEP_S);
        assert_eq!(bench.view().window, None);
    }
}

/// The same is asked of one that is loaded and activated with one key (fig. 6-15).
#[test]
fn a_hold_is_asked_about_too_as_an_approach_is_loaded_and_activated() {
    let with_hold = Procedures {
        hold: Some(text("DRYAD")),
        ..nothing_loaded()
    };
    for (key, asks) in [
        (SelectionKey::Load, None),
        (
            SelectionKey::LoadAndActivate,
            Some(WindowView::Hold(text("DRYAD"))),
        ),
    ] {
        let mut bench = selecting();
        bench.select(SelectionKey::Procedure);
        bench.do_it(ProcedureTouch::Choose(0));
        bench.select(SelectionKey::Transition);
        bench.do_it(ProcedureTouch::Choose(1));
        bench.select(key);
        assert!(bench.requested().is_some());
        bench.inputs.procedures = Some(with_hold);
        bench.wait(STEP_S);
        assert_eq!(bench.view().window, asks, "{key:?}");
    }
}

#[test]
fn nothing_is_asked_about_a_hold_that_another_brings_later() {
    let without = Procedures {
        offers_approach: true,
        ..nothing_loaded()
    };
    let with_hold = Procedures {
        hold: Some(text("DRYAD")),
        ..without
    };
    for is_refused in [false, true] {
        let mut bench = opened(without);
        bench.do_it(ProcedureTouch::Fly(FlyKey::Approach));
        assert!(bench.requested().is_some());
        if is_refused {
            bench.unit.refuse_request();
        } else {
            bench.wait(STEP_S);
        }
        bench.inputs.procedures = Some(with_hold);
        bench.wait(STEP_S);
        assert_eq!(bench.view().window, None, "{is_refused}");
    }
}
