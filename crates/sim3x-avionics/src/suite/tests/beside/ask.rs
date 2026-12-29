//! What is asked of the external navigator, and what becomes of the answer.

use alloc::boxed::Box;

use super::*;
use crate::suite::fms::{
    Answer, NavigatorCommand, PlanEdit, PlanSource, Steering, StoredCommand, UserCommand,
    WidestScale,
};

fn plan(command: PlanCommand) -> Command {
    Command::Plan(command)
}

fn insert(ident: &str) -> PlanCommand {
    let place = Box::new(point(ident, PointKind::Fix, 270.0, 12.0));
    PlanCommand::Edit(PlanEdit::Insert(usize::MAX, place))
}

/// A waypoint of the pilot, `nm` west of the field.
fn stored_point(nm: f64) -> Box<crate::navdata::NavPoint> {
    Box::new(point("HOME", PointKind::User, 270.0, nm))
}

fn ask(flier: &mut Flier, command: Command, units: &mut StandIn) -> Result<(), Refusal> {
    flier.suite.command_with(command, &flier.world, units)
}

/// On a tour with a plan and a waypoint in memory. That point is in the navigator's plan too.
fn touring() -> Flier {
    let mut flier = Flier::touring();
    for command in [
        PlanCommand::Stored(StoredCommand::Save(None)),
        PlanCommand::User(UserCommand::Store(stored_point(9.0))),
        PlanCommand::Edit(PlanEdit::Insert(usize::MAX, stored_point(9.0))),
    ] {
        assert_eq!(flier.ask(plan(command)), Ok(()));
    }
    flier
}

fn waits(flier: &Flier) -> [bool; 2] {
    let fms = &flier.suite.fms;
    [fms.received.is_some(), fms.navigator.received.is_some()]
}

/// Commands one after the other while the navigator steers, and what each asks of it.
fn commands(flier: &Flier) -> Vec<(Command, &'static [&'static str])> {
    let inverted = || Box::new(flier.suite.fms.plan.inverted());
    let field = Box::new(point("KTST", PointKind::Airport, 0.0, 0.0));
    let widest = Command::Navigator(NavigatorCommand::Scale(WidestScale::Terminal));
    vec![
        (plan(insert("DELTA")), &["change"]),
        (plan(PlanCommand::ActivateLeg(1)), &["change"]),
        (plan(PlanCommand::Obs(Some(80.0))), &["change"]),
        (Command::Select(Select::TurnCourse(3)), &["change"]),
        (Command::Select(Select::Course(100.0)), &["change"]),
        (plan(PlanCommand::Obs(None)), &["change"]),
        (plan(PlanCommand::Suspend), &["change"]),
        (plan(PlanCommand::Resume), &["change"]),
        (plan(PlanCommand::DirectTo(field, None)), &["change"]),
        (plan(PlanCommand::CancelDirect), &["change"]),
        (plan(PlanCommand::Replace(inverted())), &["change"]),
        (plan(PlanCommand::Receive(inverted())), &["receive"]),
        (
            Command::Navigator(NavigatorCommand::ReadMessages),
            &["read messages"],
        ),
        (
            plan(PlanCommand::Answer(Answer::Activate)),
            &["fly received"],
        ),
        (plan(PlanCommand::Receive(inverted())), &["receive"]),
        (plan(PlanCommand::Answer(Answer::Store)), &["drop received"]),
        (plan(PlanCommand::Receive(inverted())), &["receive"]),
        (
            plan(PlanCommand::Answer(Answer::Ignore)),
            &["drop received"],
        ),
        (
            plan(PlanCommand::Stored(StoredCommand::Activate(0))),
            &["fly"],
        ),
        (widest, &["scale"]),
        (plan(PlanCommand::Clear), &["change"]),
    ]
}

#[test]
fn a_command_asks_for_what_the_navigator_has_to_do() {
    let mut flier = touring();
    let mut alone = flier.suite.clone();
    for (command, asked) in commands(&flier) {
        let mut units = StandIn::default();
        let before = flier.suite.fms.navigator.clone();
        assert_eq!(ask(&mut flier, command.clone(), &mut units), Ok(()));
        assert_eq!(units.asks, asked, "{command:?}");
        assert_ne!(flier.suite.fms.navigator, before, "{command:?} was done");
        // The suite's own navigator does the same.
        assert_eq!(alone.command(command.clone(), &flier.world), Ok(()));
        assert_eq!(alone, flier.suite, "{command:?}");
    }
}

#[test]
fn what_the_navigator_refuses_changes_nothing() {
    let mut flier = touring();
    for (command, asked) in commands(&flier) {
        let before = flier.suite.clone();
        let mut units = StandIn::navigator_answering(Some(Refusal::UnitFailed));
        let answer = ask(&mut flier, command.clone(), &mut units);
        assert_eq!(answer, Err(Refusal::UnitFailed), "{command:?}");
        assert_eq!(units.asks, asked, "it is not asked again");
        // Only a message that says why may be new.
        flier.suite.alerts = before.alerts.clone();
        assert_eq!(flier.suite, before, "{command:?}");
        assert_eq!(flier.ask(command), Ok(()));
    }
}

#[test]
fn what_concerns_the_display_alone_is_not_asked() {
    let mut flier = touring();
    let mut units = StandIn::default();
    let theirs = flier.suite.fms.navigator.flown.plan.clone();
    for command in [
        PlanCommand::Stored(StoredCommand::Save(Some("AGAIN".to_owned()))),
        PlanCommand::Stored(StoredCommand::Delete(1)),
        PlanCommand::User(UserCommand::Store(stored_point(4.0))),
        PlanCommand::Source(PlanSource::Internal),
        PlanCommand::Crossfill(false),
        insert("DELTA"),
        PlanCommand::Suspend,
        PlanCommand::Resume,
        PlanCommand::Stored(StoredCommand::Activate(0)),
        PlanCommand::Clear,
    ] {
        let done = ask(&mut flier, plan(command.clone()), &mut units);
        assert_eq!(done, Ok(()), "{command:?}");
        assert!(units.asks.is_empty(), "{command:?}: {:?}", units.asks);
    }
    assert_eq!(flier.suite.fms.navigator.flown.plan, theirs);
}

/// With the memory full the display refuses by itself, and the plan waits on.
#[test]
fn a_plan_that_cannot_be_stored_still_waits() {
    let mut flier = touring();
    let inverted = Box::new(flier.suite.fms.plan.inverted());
    flier.send(plan(PlanCommand::Receive(inverted)));
    while flier.suite.fms.stored.len() < crate::suite::fms::MAX_STORED {
        flier.send(plan(PlanCommand::Stored(StoredCommand::New)));
    }
    let mut units = StandIn::default();
    let store = plan(PlanCommand::Answer(Answer::Store));
    let answer = ask(&mut flier, store, &mut units);
    assert_eq!(answer, Err(Refusal::MemoryFull));
    assert!(units.asks.is_empty());
    assert_eq!(waits(&flier), [false, true]);
}

/// The display's own plan is flown and shared. While the navigator does not take it, it stays
/// behind, and it is asked again in the next step.
#[test]
fn a_plan_that_was_not_taken_is_offered_again() {
    let mut flier = touring();
    flier.send(plan(PlanCommand::Source(PlanSource::Internal)));
    let mut units = StandIn::navigator_answering(Some(Refusal::UnitFailed));
    let before = flier.suite.fms.navigator.flown.plan.clone();
    assert_eq!(ask(&mut flier, plan(insert("DELTA")), &mut units), Ok(()));
    // In the command, and once more as the plan is followed after it.
    assert!(!units.asks.is_empty() && units.asks.iter().all(|asked| *asked == "take"));
    assert_eq!(flier.suite.fms.navigator.flown.plan, before);
    let send = plan(PlanCommand::Send);
    let refused = Err(Refusal::UnitFailed);
    assert_eq!(ask(&mut flier, send, &mut units), refused);

    let sensed = flier.suite.sensed.clone();
    let mut units = StandIn::default();
    let suite = &mut flier.suite;
    suite.step_with(sensed.clone(), STEP_S, &flier.world, &mut units);
    assert_eq!(units.asks, ["take"]);
    assert_eq!(suite.fms.navigator.flown.plan, suite.fms.own.plan);
    suite.step_with(sensed, STEP_S, &flier.world, &mut units);
    assert_eq!(units.asks, ["take"], "it has it now");
}

/// The navigator comes back and the pilot has changed the plan in the meantime. Whether it has
/// taken that decides who steers, in the same step.
#[test]
fn who_steers_when_it_is_back_depends_on_its_answer() {
    for (refuses, steering) in [
        (None, Steering::External),
        (Some(Refusal::UnitFailed), Steering::Internal),
    ] {
        let mut flier = touring();
        flier.navigator = |sensed| sensed.navigator.link = NavigatorLink::Silent;
        flier.fly(1.0);
        assert_eq!(flier.suite.fms.steering, Steering::Reverted);
        flier.send(plan(insert("DELTA")));
        flier.navigator = |_| {};
        let mut units = StandIn::navigator_answering(refuses);
        for _ in 0..steps_in(7.0) {
            let mut suite = flier.suite.clone();
            flier.fly(STEP_S);
            let sensed = flier.suite.sensed.clone();
            suite.step_with(sensed, STEP_S, &flier.world, &mut units);
            flier.suite = suite;
            if !units.asks.is_empty() {
                break;
            }
        }
        assert_eq!(units.asks[..1], ["take"]);
        assert_eq!(flier.suite.fms.steering, steering);
    }
}

#[test]
fn a_plan_that_waits_is_never_lost_between_the_two() {
    for (refuses, waiting) in [
        (Some(Refusal::UnitFailed), [true, false]),
        (None, [false, true]),
    ] {
        let mut flier = touring();
        flier.send(plan(PlanCommand::Source(PlanSource::Internal)));
        let inverted = Box::new(flier.suite.fms.plan.inverted());
        flier.send(plan(PlanCommand::Receive(inverted)));
        assert_eq!(waits(&flier), [true, false]);
        let mut units = StandIn::navigator_answering(refuses);
        let theirs = plan(PlanCommand::Source(PlanSource::Navigator));
        assert_eq!(ask(&mut flier, theirs, &mut units), Ok(()));
        assert_eq!(units.asks, ["receive"]);
        assert_eq!(flier.suite.fms.steering, Steering::External);
        assert_eq!(waits(&flier), waiting);
    }
}

#[test]
fn a_stored_point_is_changed_whether_the_navigator_takes_it_or_not() {
    for refuses in [None, Some(Refusal::UnitFailed)] {
        let mut flier = touring();
        let mut units = StandIn::navigator_answering(refuses);
        let moved = stored_point(3.0);
        let change = UserCommand::Change("HOME".to_owned(), moved.clone());
        let change = plan(PlanCommand::User(change));
        assert_eq!(ask(&mut flier, change, &mut units), Ok(()));
        assert_eq!(units.asks, ["move point"]);
        let fms = &flier.suite.fms;
        assert_eq!(fms.user_points[0].at, moved.at);
        let mut legs = fms.navigator.flown.plan.legs.iter();
        let theirs = legs.find(|leg| leg.ident() == "HOME").unwrap();
        let has_moved = theirs.point().unwrap().at == moved.at;
        assert_eq!(has_moved, refuses.is_none());
    }
}

#[test]
fn it_looks_its_plan_up_when_the_databases_change_and_when_the_display_comes_on() {
    let mut flier = touring();
    let mut units = StandIn::default();
    flier.suite.look_up_plans_with(&flier.world, &mut units);
    assert_eq!(units.asks, ["look up"]);
    units.asks.clear();
    let restart = Command::RestartDisplay;
    assert_eq!(ask(&mut flier, restart, &mut units), Ok(()));
    let sensed = flier.suite.sensed.clone();
    for _ in 0..200 {
        let suite = &mut flier.suite;
        suite.step_with(sensed.clone(), 1.0, &flier.world, &mut units);
    }
    assert!(flier.suite.status.display.is_on());
    assert_eq!(units.asks, ["look up"]);
}
