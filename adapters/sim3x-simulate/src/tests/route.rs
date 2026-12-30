//! One route and one autopilot on the panel and the tablet.

use sim3x_avionics::command::Command;
use sim3x_avionics::suite::afcs::Lateral;
use sim3x_avionics::suite::fms::{NavigatorCommand, PlanEdit, PlanSource};

use super::*;

/// The names of the points of the plan that waits for an answer, at the display and at the
/// external navigator.
fn waiting(bench: &Bench) -> [String; 2] {
    let fms = &suite(bench).fms;
    [&fms.received, &fms.navigator.received].map(|plan| {
        let points = plan.iter().flat_map(|plan| plan.points());
        let names: Vec<&str> = points.map(|point| point.ident.as_str()).collect();
        names.join(" ")
    })
}

fn nothing_waits(bench: &Bench) -> bool {
    waiting(bench) == ["", ""]
}

fn answer_at_the_navigator(answer: Answer) -> Command {
    Command::Navigator(NavigatorCommand::Plan(PlanCommand::Answer(answer)))
}

/// The pilot has the plan of `unit` steer.
fn steer(bench: &mut Bench, unit: PlanSource) {
    let source = Command::Plan(PlanCommand::Source(unit));
    deck_mut(bench).command(source).unwrap();
}

#[test]
fn a_route_of_the_tablet_is_ignored_stored_or_flown_as_the_crew_says() {
    const ROUTE: [&str; 2] = ["KDOV", "KPHL"];
    for unit in [PlanSource::Internal, PlanSource::Navigator] {
        for (answer, stored, flown) in [
            (Answer::Ignore, 0, &[][..]),
            (Answer::Store, 1, &[]),
            (Answer::Activate, 0, &ROUTE),
        ] {
            let mut bench = n642sp(Options::default());
            fly(&mut bench, 1.0);
            steer(&mut bench, unit);
            bench.enter_on_tablet(&ROUTE);
            bench.attend();
            let asked = match unit {
                PlanSource::Internal => ["KDOV KPHL", ""],
                PlanSource::Navigator => ["", "KDOV KPHL"],
            };
            assert_eq!(waiting(&bench), asked);
            assert!(on_panel(&bench).is_empty(), "nothing is flown unasked");
            let answer = Command::Plan(PlanCommand::Answer(answer));
            deck_mut(&mut bench).command(answer.clone()).unwrap();
            // The tablet goes on showing its route, and does not send it again.
            bench.attend();
            bench.attend();
            assert!(nothing_waits(&bench), "{answer:?}");
            assert_eq!(bench.tablet_route(), ROUTE, "{answer:?}");
            let kept = suite(&bench).fms.stored.len();
            assert_eq!((kept, on_panel(&bench).len()), (stored, flown.len()));
            assert_eq!(on_panel(&bench), flown);
        }
    }
}

#[test]
fn a_change_of_the_route_on_one_reaches_the_other() {
    let mut bench = n642sp(Options::default());
    bench.enter_on_tablet(&["KDOV", "ENO", "KPHL"]);
    bench.attend();
    assert!(on_panel(&bench).is_empty(), "its crew is asked first");
    assert!(waiting(&bench).contains(&"KDOV ENO KPHL".to_owned()));
    accept(&mut bench);
    assert_eq!(on_panel(&bench), ["KDOV", "ENO", "KPHL"]);
    bench.attend();
    assert!(nothing_waits(&bench), "it is not offered again");

    let remove = Command::Plan(PlanCommand::Edit(PlanEdit::Remove(1)));
    deck_mut(&mut bench).command(remove).unwrap();
    bench.attend();
    assert_eq!(bench.tablet_route(), ["KDOV", "KPHL"]);
    bench.attend();
    assert_eq!(on_panel(&bench), ["KDOV", "KPHL"], "it does not come back");
    assert!(nothing_waits(&bench));

    let clear = Command::Plan(PlanCommand::Clear);
    deck_mut(&mut bench).command(clear).unwrap();
    bench.attend();
    assert!(bench.tablet_route().is_empty());
}

#[test]
fn a_route_waits_on_the_panel_until_the_tablet_takes_it_back() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 0.1);
    let offer = |bench: &mut Bench, route: &[&str]| {
        bench.enter_on_tablet(route);
        bench.attend();
    };
    offer(&mut bench, &["KDOV", "KPHL"]);
    accept(&mut bench);
    bench.attend();
    for back in [&["KDOV", "KPHL"][..], &[]] {
        offer(&mut bench, &["ENO", "KILG"]);
        assert!(!nothing_waits(&bench));
        assert_eq!(on_panel(&bench), ["KDOV", "KPHL"]);
        // To the route in use again, and to none.
        offer(&mut bench, back);
        assert!(nothing_waits(&bench), "{back:?}");
        assert_eq!(on_panel(&bench), ["KDOV", "KPHL"]);
    }
}

#[test]
fn a_route_is_taken_back_from_the_navigator_it_waits_at() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 1.0);
    steer(&mut bench, PlanSource::Navigator);
    bench.enter_on_tablet(&["KDOV", "KPHL"]);
    bench.attend();
    assert_eq!(waiting(&bench), ["", "KDOV KPHL"]);
    steer(&mut bench, PlanSource::Internal);
    bench.enter_on_tablet(&["ENO"]);
    bench.attend();
    assert_eq!(waiting(&bench), ["ENO", ""]);
    let nothing = answer_at_the_navigator(Answer::Activate);
    assert!(deck_mut(&mut bench).command(nothing).is_err());
}

#[test]
fn a_new_panel_gets_the_route_of_the_tablet() {
    let mut bench = n642sp(Options::default());
    bench.enter_on_tablet(&["KPHL"]);
    fly(&mut bench, 0.1);
    for livery in ["n172sp", "n642sp"] {
        bench.wear(livery).unwrap();
        fly(&mut bench, 0.1);
    }
    bench.attend();
    accept(&mut bench);
    assert_eq!(on_panel(&bench), ["KPHL"]);
    assert_eq!(bench.tablet_route(), ["KPHL"]);
}

#[test]
fn the_tablet_hands_its_autopilot_to_the_panels() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 1.0);
    bench.enter_on_tablet(&["ENO", "KPHL"]);
    bench.attend();
    accept(&mut bench);
    bench.engage_on_tablet();
    fly(&mut bench, 1.0);
    assert!(!bench.tablet_flies());
    let afcs = &suite(&bench).afcs;
    assert!(afcs.is_engaged());
    // It turns onto the first leg when it comes near it.
    assert!([afcs.lateral(), afcs.lateral_armed()].contains(&Some(Lateral::Gps)));
    assert_eq!(on_panel(&bench), ["ENO", "KPHL"]);
}
