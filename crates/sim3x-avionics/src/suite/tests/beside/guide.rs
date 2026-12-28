//! What is heard of the external navigator, and what the display makes of it.

use super::*;
use crate::suite::fms::{Health, NavigatorCommand, Steering};

fn step(flier: &mut Flier, sensed: Sensed, units: &mut StandIn) {
    flier.suite.step_with(sensed, STEP_S, &flier.world, units);
}

#[test]
fn it_is_asked_in_each_step_and_after_a_command_that_steers() {
    let mut flier = Flier::touring();
    let sensed = flier.suite.sensed.clone();
    let mut units = StandIn::default();
    for steps in 1..=20 {
        // What kept the display from a descent is told one step later.
        let no_descent = flier.suite.vnav.limit;
        step(&mut flier, sensed.clone(), &mut units);
        assert_eq!(units.guided.len(), steps);
        let altitude_ft = flier.suite.flight.altitude_ft;
        assert!(altitude_ft.is_some());
        let told = (NavigatorLink::Working, altitude_ft, no_descent);
        assert_eq!(units.guided.last(), Some(&told));
    }
    units.guided.clear();
    let own = Command::Plan(PlanCommand::Suspend);
    let theirs = Command::Navigator(NavigatorCommand::Plan(PlanCommand::Resume));
    for (command, times) in [
        (own, 1),
        (theirs, 1),
        (Command::Radio(RadioCommand::Ident), 0),
    ] {
        let suite = &mut flier.suite;
        let done = suite.command_with(command.clone(), &flier.world, &mut units);
        assert_eq!(done, Ok(()), "{command:?}");
        assert_eq!(units.guided.len(), times, "{command:?}");
        units.guided.clear();
    }
}

#[test]
fn what_it_says_is_shown_after_the_same_step_and_the_same_command() {
    let mut flier = Flier::touring();
    let sensed = flier.suite.sensed.clone();
    let mut units = StandIn {
        guides: Guides::Nowhere,
        ..StandIn::default()
    };
    assert!(flier.suite.nav.cdi.right.is_some());
    step(&mut flier, sensed.clone(), &mut units);
    assert_eq!(flier.suite.fms.guidance, None);
    assert_eq!(flier.suite.nav.cdi.right, None);
    units.guides = Guides::AsBuiltIn;
    step(&mut flier, sensed, &mut units);
    assert!(flier.suite.nav.cdi.right.is_some());
    units.guides = Guides::Nowhere;
    let suspend = Command::Plan(PlanCommand::Suspend);
    let suite = &mut flier.suite;
    let done = suite.command_with(suspend, &flier.world, &mut units);
    assert_eq!(done, Ok(()));
    assert_eq!(flier.suite.nav.cdi.right, None);
}

/// The plan stays as it was heard last. Whether the navigator can be followed the display sees
/// from the line and the position, whoever speaks for it.
#[test]
fn one_that_is_not_heard_leaves_its_plan_and_the_display_judges_the_line() {
    let mut flier = Flier::touring();
    let mut sensed = flier.suite.sensed.clone();
    let last = flier.suite.fms.navigator.clone();
    let mut units = StandIn {
        guides: Guides::Unheard,
        ..StandIn::default()
    };
    for (link, health, steering) in [
        (NavigatorLink::Working, Health::Working, Steering::External),
        (NavigatorLink::Silent, Health::Lost, Steering::Reverted),
    ] {
        sensed.navigator.link = link;
        step(&mut flier, sensed.clone(), &mut units);
        let fms = &flier.suite.fms;
        assert_eq!((fms.navigator.link, fms.navigator.health), (link, health));
        assert_eq!(fms.steering, steering);
        assert_eq!(fms.navigator.flown, last.flown);
        assert_eq!(fms.navigator.messages, last.messages);
    }
}

/// It has to know that its power was gone: it then goes on where the aircraft is.
#[test]
fn it_is_told_apart_whether_it_had_power_before() {
    struct Power(Vec<bool>);
    impl Beside for Power {
        fn listen(&mut self, heard: &mut RadioView<'_>, sensed: &Sensed, dt_s: f64) {
            BuiltIn.listen(heard, sensed, dt_s);
        }
        fn tune(&mut self, _: &mut RadioView<'_>, _: RadioRequest) -> Result<(), Refused> {
            Err(Refused::UnitSilent)
        }
        fn guide(&mut self, heard: &mut NavigatorView<'_>, _: &Navigator, _: Told<'_>) {
            self.0.push(heard.was_on);
        }
        fn ask(
            &mut self,
            _: &mut NavigatorView<'_>,
            _: PlanRequest<'_>,
            _: Here,
        ) -> Result<(), Refusal> {
            Err(Refusal::UnitSilent)
        }
        fn look_up(&mut self, _: &mut NavigatorView<'_>, _: &dyn NavDb) -> bool {
            false
        }
    }
    let mut flier = Flier::touring();
    let mut sensed = flier.suite.sensed.clone();
    let mut units = Power(Vec::new());
    for link in [
        NavigatorLink::Working,
        NavigatorLink::Silent,
        NavigatorLink::Silent,
        NavigatorLink::Working,
        NavigatorLink::Working,
    ] {
        sensed.navigator.link = link;
        let suite = &mut flier.suite;
        suite.step_with(sensed.clone(), STEP_S, &flier.world, &mut units);
    }
    assert_eq!(units.0, [true, true, false, false, true]);
}
