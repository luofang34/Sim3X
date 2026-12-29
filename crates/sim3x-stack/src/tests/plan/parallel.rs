//! A course beside the plan (190-01004-03 Rev. P, sec. 4.3.5).

use sim3x_navigator::{Hand, ParallelTouch, ParallelView};

use super::*;

impl Planning {
    fn open_parallel(&mut self) {
        self.plan(PlanTouch::Menu);
        self.plan(PlanTouch::Key(PlanKey::ParallelTrack));
    }

    fn parallel(&self) -> ParallelView {
        match self.page() {
            PageView::Planning(PlanPageView::Parallel(page)) => page,
            page => panic!("{page:?}"),
        }
    }

    fn enter_miles(&mut self, digits: &[u8]) {
        self.plan(PlanTouch::Parallel(ParallelTouch::Miles));
        for digit in digits {
            self.touch(Touch::Digit(*digit));
        }
        self.touch(Touch::Enter);
    }

    fn beside(&self) -> Vec<bool> {
        self.lines().iter().map(|line| line.is_beside).collect()
    }
}

/// Along two legs that go nearly straight on, on the first of them.
fn along() -> Planning {
    let mut planning = Planning::with(&["ALPHA", "BRAVO", "CHARL"]);
    planning.display(PlanCommand::ActivateLeg(1)).unwrap();
    planning.step();
    planning
}

/// The needle of the display goes by it, and both ends of the leg are marked (fig. 4-52).
#[test]
fn the_aircraft_flies_beside_the_plan_that_both_screens_show() {
    for (side, right) in [(Hand::Right, 1.0), (Hand::Left, -1.0)] {
        let mut planning = along();
        let before = planning.flown().guidance.unwrap().across_nm.unwrap();
        assert_eq!(planning.beside(), [false; 3]);
        planning.open_parallel();
        if side == Hand::Left {
            planning.plan(PlanTouch::Parallel(ParallelTouch::Side));
        }
        planning.enter_miles(&[3]);
        assert_eq!(planning.parallel().state(), "Parallel track inactive");
        planning.plan(PlanTouch::Parallel(ParallelTouch::Activate));
        let flown = planning.flown().parallel().unwrap();
        assert_eq!((flown.side.sign(), flown.nm), (right, 3.0));
        let across = planning.flown().guidance.unwrap().across_nm.unwrap();
        assert!((across - before + 3.0 * right).abs() < 0.05, "{across}");
        assert_eq!(planning.beside()[..2], [true; 2]);

        planning.open_parallel();
        assert_eq!(planning.flown().parallel(), None);
        assert_eq!(planning.beside(), [false; 3]);
    }
}

/// The page knows it before anybody tries.
#[test]
fn it_tells_when_the_plan_has_no_leg_for_it() {
    let mut planning = along();
    let point = planning.world.named("CHARL", planning.at()).remove(0);
    planning
        .display(PlanCommand::DirectTo(point.into(), None))
        .unwrap();
    planning.open_parallel();
    assert_eq!(planning.parallel().state(), "Parallel track not supported");
    planning.display(PlanCommand::ActivateLeg(1)).unwrap();
    planning.step();
    planning.step();
    assert_eq!(planning.parallel().state(), "Parallel track inactive");
}
