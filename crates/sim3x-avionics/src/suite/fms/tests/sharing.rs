//! What passes between the two flight plans, and from outside into them.

use super::steering::{at_navigator, plan, silent};
use super::{eastbound, idents};
use crate::demo::{Flier, point};
use crate::navdata::PointKind;
use crate::refusal::{PlanRefusal, Refusal};
use crate::suite::fms::PlanSource::{Internal as Own, Navigator as Theirs};
use crate::suite::fms::{
    Answer, FlightPlan, Navigation, NavigatorCommand, NavigatorMessage, PlanCommand, PlanEdit,
    PlanLeg, StoredCommand,
};
use alloc::borrow::ToOwned;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

fn insert(ident: &str, course: f64, nm: f64) -> PlanCommand {
    let point = point(ident, PointKind::Fix, course, nm);
    PlanCommand::Edit(PlanEdit::Insert(usize::MAX, Box::new(point)))
}

fn names(flown: &Navigation) -> Vec<String> {
    let points = flown.plan.legs.iter();
    points.map(|p| p.ident().to_owned()).collect()
}

fn theirs(flier: &Flier) -> Vec<String> {
    names(&flier.suite.fms.navigator.flown)
}

/// The eastbound plan, flown by the display itself.
fn alone() -> Flier {
    let mut flier = eastbound();
    flier.send(plan(PlanCommand::Source(Own)));
    flier
}

fn incoming() -> PlanCommand {
    let flier = eastbound();
    let mut plan = flier.suite.fms.plan.inverted();
    plan.name = Some("HOME".to_owned());
    PlanCommand::Receive(Box::new(plan))
}

#[test]
fn a_changed_plan_of_the_display_is_shared() {
    let mut flier = alone();
    flier.send(plan(insert("DELTA", 270.0, 10.0)));
    assert_eq!(theirs(&flier), ["ALPHA", "BRAVO", "CHARL", "DELTA"]);
    // The navigator goes on along its own leg.
    let active = |flier: &Flier| flier.suite.fms.navigator.flown.active_index();
    assert_eq!(active(&flier), Some(1));
    flier.send(plan(PlanCommand::Edit(PlanEdit::Remove(0))));
    assert_eq!((theirs(&flier).len(), active(&flier)), (3, Some(0)));
}

#[test]
fn a_leg_a_direct_to_and_a_single_point_are_not_shared() {
    let mut flier = alone();
    let before = flier.suite.fms.navigator.flown.clone();
    let field = Box::new(point("KTST", PointKind::Airport, 0.0, 0.0));
    for command in [
        PlanCommand::ActivateLeg(2),
        PlanCommand::DirectTo(field, None),
        PlanCommand::Obs(Some(90.0)),
        PlanCommand::Clear,
        insert("DELTA", 270.0, 10.0),
    ] {
        assert_eq!(flier.ask(plan(command.clone())), Ok(()));
        let flown = &flier.suite.fms.navigator.flown;
        assert_eq!((&flown.plan, &flown.leg), (&before.plan, &before.leg));
    }
    // With its second point it is a plan.
    flier.send(plan(insert("ECHO", 270.0, 5.0)));
    assert_eq!(theirs(&flier), ["DELTA", "ECHO"]);
}

#[test]
fn nothing_is_shared_while_the_switch_is_off_and_all_of_it_once_it_is_on() {
    let mut flier = alone();
    flier.send(plan(PlanCommand::Crossfill(false)));
    flier.send(plan(insert("DELTA", 270.0, 10.0)));
    assert_eq!(theirs(&flier), ["ALPHA", "BRAVO", "CHARL"]);
    flier.send(plan(PlanCommand::Crossfill(true)));
    assert_eq!(theirs(&flier), ["ALPHA", "BRAVO", "CHARL", "DELTA"]);
}

/// Navigator's guide, "GTN-G3X Touch Crossfilling": both have to have it on.
#[test]
fn a_navigator_that_takes_no_plans_keeps_its_own_until_it_does() {
    let mut flier = alone();
    flier.suite.fms.navigator.takes_plans = false;
    assert!(!flier.suite.fms.offers_plan(), "it has the same one");
    flier.send(plan(insert("DELTA", 270.0, 10.0)));
    flier.fly(6.0);
    assert_eq!(theirs(&flier), ["ALPHA", "BRAVO", "CHARL"]);
    assert!(flier.suite.fms.offers_plan());
    let declined = Err(Refusal::Plan(PlanRefusal::NavigatorDeclines));
    assert_eq!(flier.ask(plan(PlanCommand::Send)), declined);
    assert_eq!(theirs(&flier).len(), 3);
    flier.navigator = silent;
    flier.fly(0.1);
    assert!(!flier.suite.fms.offers_plan(), "nothing reaches it");
    flier.navigator = |_| {};
    flier.fly(6.0);
    flier.suite.fms.navigator.takes_plans = true;
    flier.fly(0.1);
    assert_eq!(theirs(&flier), ["ALPHA", "BRAVO", "CHARL", "DELTA"]);
    assert!(!flier.suite.fms.offers_plan());
    assert_eq!(flier.ask(plan(PlanCommand::Send)), Ok(()));
}

#[test]
fn a_change_made_while_the_line_is_broken_is_shared_once_it_is_whole() {
    let mut flier = alone();
    flier.navigator = silent;
    flier.fly(0.1);
    flier.send(plan(insert("DELTA", 270.0, 10.0)));
    assert_eq!(theirs(&flier).len(), 3);
    flier.navigator = |_| {};
    flier.fly(6.0);
    assert_eq!(theirs(&flier).len(), 4);
}

#[test]
fn what_the_navigator_plans_is_its_own() {
    let mut flier = alone();
    flier.send(at_navigator(PlanCommand::Edit(PlanEdit::Remove(2))));
    assert_eq!(theirs(&flier), ["ALPHA", "BRAVO"]);
    assert_eq!(idents(&flier), ["ALPHA", "BRAVO", "CHARL"]);
}

#[test]
fn a_plan_is_sent_when_the_pilot_says_so() {
    let mut flier = alone();
    flier.send(plan(PlanCommand::Crossfill(false)));
    flier.send(plan(PlanCommand::Edit(PlanEdit::Invert)));
    assert_eq!(theirs(&flier), ["ALPHA", "BRAVO", "CHARL"]);
    assert_eq!(flier.ask(plan(PlanCommand::Send)), Ok(()));
    assert_eq!(theirs(&flier), ["CHARL", "BRAVO", "ALPHA"]);
    flier.navigator = silent;
    flier.fly(0.1);
    let lost = Err(Refusal::Plan(PlanRefusal::NavigatorLost));
    assert_eq!(flier.ask(plan(PlanCommand::Send)), lost);
    flier.send(plan(PlanCommand::Clear));
    let empty = Err(Refusal::NoSuchPlan);
    assert_eq!(flier.ask(plan(PlanCommand::Send)), empty);
}

#[test]
fn a_plan_that_comes_in_waits_for_every_answer() {
    let table = [
        (Answer::Ignore, 0, ["ALPHA", "BRAVO", "CHARL"]),
        (Answer::Store, 1, ["ALPHA", "BRAVO", "CHARL"]),
        (Answer::Activate, 0, ["CHARL", "BRAVO", "ALPHA"]),
    ];
    for source in [Own, Theirs] {
        for (answer, stored, flown) in table {
            let mut flier = eastbound();
            flier.send(plan(PlanCommand::Source(source)));
            assert_eq!(flier.ask(plan(incoming())), Ok(()));
            let fms = &flier.suite.fms;
            let waits = [fms.received.is_some(), fms.navigator.received.is_some()];
            assert_eq!(waits, [source == Own, source == Theirs]);
            assert_eq!(idents(&flier), ["ALPHA", "BRAVO", "CHARL"], "nothing yet");
            // What waits at the navigator is told there, and answered there.
            assert_eq!(fms.navigator.unread, source == Theirs);
            let answered = PlanCommand::Answer(answer);
            let asks = match source {
                Own => plan(answered),
                Theirs => at_navigator(answered),
            };
            assert_eq!(flier.ask(asks.clone()), Ok(()));
            assert_eq!(idents(&flier), flown, "{source:?} {answer:?}");
            let fms = &flier.suite.fms;
            assert_eq!(fms.stored.len(), stored);
            assert!(fms.received.is_none() && fms.navigator.received.is_none());
            assert_eq!(flier.ask(asks), Err(Refusal::NoSuchPlan));
        }
    }
}

#[test]
fn a_plan_that_cannot_be_stored_goes_on_waiting() {
    let mut flier = alone();
    for _ in 0..crate::suite::fms::MAX_STORED {
        flier.send(plan(PlanCommand::Stored(StoredCommand::New)));
    }
    flier.send(plan(incoming()));
    let store = plan(PlanCommand::Answer(Answer::Store));
    assert_eq!(flier.ask(store), Err(Refusal::MemoryFull));
    assert!(flier.suite.fms.received.is_some());
}

#[test]
fn a_plan_that_waits_goes_with_the_lead_to_the_navigator() {
    let mut flier = alone();
    flier.send(plan(incoming()));
    flier.send(plan(PlanCommand::Source(Theirs)));
    let fms = &flier.suite.fms;
    assert!(fms.received.is_none() && fms.navigator.received.is_some());
}

#[test]
fn a_plan_that_is_too_long_comes_in_cut_and_the_pilot_is_told() {
    let mut flier = alone();
    let p = flier.suite.fms.plan.legs[0].clone();
    let of = |count: usize| {
        let legs = alloc::vec![p.clone(); count];
        FlightPlan {
            legs,
            ..FlightPlan::default()
        }
    };
    let receive = |points: FlightPlan| plan(PlanCommand::Receive(Box::new(points)));
    let told = |flier: &Flier| {
        let mut messages = flier.suite.alerts.messages.iter();
        messages.any(|message| message.text == "Route Truncated")
    };
    let waiting = |flier: &Flier| {
        let received = flier.suite.fms.received.as_ref();
        received.map(|plan| (plan.legs.len(), plan.procedures.len()))
    };
    flier.ask(receive(of(300))).unwrap();
    assert_eq!((waiting(&flier), told(&flier)), (Some((300, 0)), false));
    // An approach of which only a part has room is no approach.
    let mut long = of(299);
    let load = PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: "R09".to_owned(),
        transition: None,
        activate: false,
    };
    let mut with_approach = eastbound();
    with_approach.send(plan(load));
    let flown = &with_approach.suite.fms.plan;
    long.procedures = flown.procedures.clone();
    long.legs.extend(
        flown
            .legs
            .iter()
            .filter(|p| p.role() != Default::default())
            .cloned(),
    );
    assert!(long.is_too_long() && !long.procedures.is_empty());
    flier.ask(receive(long)).unwrap();
    // The 299 waypoints before it are left.
    assert_eq!((waiting(&flier), told(&flier)), (Some((299, 0)), true));
    flier.ask(receive(of(301))).unwrap();
    assert_eq!(waiting(&flier), Some((300, 0)));
}

#[test]
fn a_plan_off_the_earth_does_not_come_in() {
    let mut flier = alone();
    let mut plan_off = flier.suite.fms.plan.clone();
    let nowhere = point("NOWHERE", PointKind::Fix, 0.0, f64::NAN);
    plan_off.legs[0] = PlanLeg::to(nowhere);
    let receive = plan(PlanCommand::Receive(Box::new(plan_off)));
    assert_eq!(flier.ask(receive), Err(Refusal::ValueOutOfRange));
    assert!(flier.suite.fms.received.is_none());
}

#[test]
fn a_message_of_the_navigator_is_unread_until_it_is_read() {
    let mut flier = eastbound();
    assert!(!flier.suite.fms.navigator.unread);
    flier.send(plan(incoming()));
    flier.fly(1.0);
    let navigator = &flier.suite.fms.navigator;
    assert_eq!(navigator.messages, [NavigatorMessage::PlanReceived]);
    assert!(navigator.unread);
    let read = crate::command::Command::Navigator(NavigatorCommand::ReadMessages);
    flier.send(read);
    flier.fly(1.0);
    let navigator = &flier.suite.fms.navigator;
    assert!(!navigator.unread && !navigator.messages.is_empty());
    // Another one is new again.
    flier.navigator = |sensed| sensed.navigator.fix = None;
    flier.fly(1.0);
    assert!(flier.suite.fms.navigator.unread);
    // What the unit reports of itself counts too, while it is heard.
    flier.navigator = |sensed| sensed.navigator.message = true;
    flier.send(at_navigator(PlanCommand::Answer(Answer::Ignore)));
    flier.fly(1.0);
    assert!(flier.suite.fms.navigator.unread);
    flier.navigator = silent;
    flier.fly(1.0);
    assert!(!flier.suite.fms.navigator.unread);
}
