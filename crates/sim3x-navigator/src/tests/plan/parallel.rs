//! A course beside the plan (190-01004-03 Rev. P, sec. 4.3.5).

use super::*;

fn parallel(bench: &Bench) -> ParallelView {
    match page(bench) {
        PlanPageView::Parallel(view) => view,
        page => panic!("{page:?}"),
    }
}

const fn track(side: Hand, miles: u8) -> ParallelTrack {
    ParallelTrack { side, miles }
}

/// The page, over a plan along which such a course can be flown.
fn opened() -> Bench {
    let mut bench = planning(plan(&["KA", "KB", "KC"], Some(1)));
    bench.plan(PlanTouch::Menu).unwrap();
    bench.plan(PlanTouch::Key(PlanKey::ParallelTrack)).unwrap();
    bench.told(Beside::Possible);
    bench
}

impl Bench {
    fn told(&mut self, beside: Beside) {
        self.inputs.plan.as_mut().unwrap().beside = beside;
        self.wait(STEP_S);
    }

    fn parallel(&mut self, touch: ParallelTouch) -> Result<(), Refused> {
        self.plan(PlanTouch::Parallel(touch))
    }

    fn enter_miles(&mut self, digits: &[u8]) -> Result<(), Refused> {
        self.parallel(ParallelTouch::Miles).unwrap();
        self.digits(digits);
        self.touch(Touch::Enter)
    }
}

// Fig. 4-51, steps 1 to 4.
#[test]
fn it_is_flown_on_the_side_and_as_far_away_as_the_crew_sets() {
    let mut bench = opened();
    assert_eq!(parallel(&bench).track, track(Hand::Right, 2));
    assert_eq!(bench.view().left.back, Some(BackKey::Cancel));
    bench.parallel(ParallelTouch::Side).unwrap();
    assert_eq!(parallel(&bench).track, track(Hand::Left, 2));
    bench.enter_miles(&[1, 5]).unwrap();
    assert_eq!(parallel(&bench).track, track(Hand::Left, 15));
    // Whoever has the plan is told of it, for he alone knows whether it can be flown.
    assert_eq!(bench.unit.parallel_track(), Some(track(Hand::Left, 15)));
    assert_eq!(bench.view().right, Right::ActivateParallel(true));
    bench.parallel(ParallelTouch::Activate).unwrap();
    let asked = Some(PlanRequest::Parallel(Some(track(Hand::Left, 15))));
    assert_eq!(bench.unit.take_request(), asked);
    assert_eq!(idents(&bench), ["KA", "KB", "KC"]);
    assert_eq!(bench.unit.parallel_track(), None);
}

#[test]
fn it_lies_one_to_99_miles_beside_the_plan() {
    for (digits, wanted) in [
        (&[0][..], Err(Refused::ValueOutOfRange)),
        (&[1], Ok(())),
        (&[9, 9], Ok(())),
    ] {
        assert_eq!(opened().enter_miles(digits), wanted, "{digits:?}");
    }
    let mut bench = opened();
    bench.enter_miles(&[1, 0]).unwrap();
    bench.parallel(ParallelTouch::Miles).unwrap();
    bench.digits(&[1, 0]);
    assert_eq!(bench.touch(Touch::Digit(0)), Err(Refused::ValueOutOfRange));
}

// The note says so of legs and distances along which none can be flown.
#[test]
fn one_that_cannot_be_flown_says_so_and_is_not_activated() {
    let mut bench = opened();
    let state = |bench: &Bench| parallel(bench).state();
    assert_eq!(state(&bench), "Parallel track inactive");
    bench.told(Beside::Impossible);
    assert_eq!(state(&bench), "Parallel track not supported");
    assert_eq!(bench.view().right, Right::ActivateParallel(false));
    assert_eq!(bench.parallel(ParallelTouch::Activate), REFUSED);
    assert_eq!(bench.unit.take_request(), None);
}

// Step 5.
#[test]
fn the_menu_ends_it() {
    let mut bench = planning(plan(&["KA", "KB", "KC"], Some(1)));
    bench.plan(PlanTouch::Menu).unwrap();
    let words = |bench: &Bench| match page(bench) {
        PlanPageView::Menu(menu) => menu.words(PlanKey::ParallelTrack),
        page => panic!("{page:?}"),
    };
    assert_eq!(words(&bench), "Parallel Track");
    bench.told(Beside::Flown(None));
    assert_eq!(words(&bench), "Deactivate PTK");
    let key = PlanTouch::Key(PlanKey::ParallelTrack);
    bench.plan(key).unwrap();
    assert_eq!(bench.unit.take_request(), Some(PlanRequest::Parallel(None)));
    assert_eq!(idents(&bench), ["KA", "KB", "KC"]);

    // There is nothing to fly beside.
    let mut bench = planning(plan(&["KA"], None));
    bench.plan(PlanTouch::Menu).unwrap();
    assert_eq!(bench.plan(key), REFUSED);
}

/// Its end, 42 seconds ahead.
fn ending(limit: Option<ParallelLimit>) -> Beside {
    Beside::Flown(Some(ParallelEnd {
        left: Seconds::new(42.0).unwrap(),
        limit,
    }))
}

#[test]
fn a_message_tells_how_long_it_goes_on() {
    let mut bench = planning(plan(&["KA", "KB", "KC"], Some(1)));
    bench.told(Beside::Flown(None));
    assert_eq!(bench.messages(), []);
    bench.told(ending(None));
    assert_eq!(bench.messages(), [Message::ParallelEnds]);
    bench.touch(Touch::Messages).unwrap();
    let PageView::Messages(page) = bench.view().page else {
        panic!("{:?}", bench.view().page);
    };
    assert_eq!(page.parallel_ends.map(Seconds::get), Some(42.0));
    bench.touch(Touch::Back).unwrap();
    bench.told(Beside::Impossible);
    assert_eq!(bench.messages(), []);
}

// The three messages of sec. 17. That they come with the seconds that are left is assumed.
#[test]
fn a_message_tells_why_it_does_not_go_on() {
    let mut bench = planning(plan(&["KA", "KB", "KC"], Some(1)));
    for (limit, why, words) in [
        (ParallelLimit::Leg, Message::ParallelLeg, "type of leg"),
        (ParallelLimit::Turn, Message::ParallelTurn, "120 degrees"),
        (
            ParallelLimit::Approach,
            Message::ParallelApproach,
            "an approach",
        ),
    ] {
        bench.told(ending(Some(limit)));
        assert_eq!(bench.messages(), [Message::ParallelEnds, why]);
        assert_eq!(why.title("").to_string(), "PARALLEL TRACK");
        assert!(why.text("").to_string().contains(words), "{why:?}");
        bench.told(Beside::Impossible);
        assert_eq!(bench.messages(), []);
    }
}
