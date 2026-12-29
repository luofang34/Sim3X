//! How far a descent has come, and what the crew is told of it.

use super::*;

/// Of the two messages about the descent those that are in the list.
fn told(bench: &Bench) -> Vec<Message> {
    let messages = bench.messages().into_iter();
    let own = [Message::DescentNear, Message::TargetAltitude];
    messages.filter(|message| own.contains(message)).collect()
}

// Sec. 14.1.7 and 16
#[test]
fn a_crew_that_wants_it_is_told_before_the_descent_and_at_its_end() {
    let mut bench = planning(target());
    move_to(&mut bench, 5_000.0, before_top(50.0));
    assert_eq!(page(&bench).status, DescentStatus::Near);
    assert_eq!(told(&bench), [], "nobody has asked for it");
    of_menu(&mut bench, DescentTouch::Messages);
    let menu = |bench: &Bench| match bench.page() {
        PageView::Utilities(UtilitiesView::Descent(DescentView::Menu(is_on))) => is_on,
        page => panic!("{page:?}"),
    };
    assert!(menu(&bench));
    bench.touch(Touch::Back).unwrap();
    assert_eq!(told(&bench), [Message::DescentNear]);
    move_to(&mut bench, 5_000.0, before_top(-1.0));
    assert_eq!(told(&bench), [], "it has begun");
    move_to(&mut bench, 1_880.0 + 201.0, 5.0);
    assert_eq!(told(&bench), []);
    move_to(&mut bench, 1_880.0 + 200.0, 5.0);
    assert_eq!(told(&bench), [Message::TargetAltitude]);
    assert_eq!(page(&bench).status, DescentStatus::Arrived);
    of_menu(&mut bench, DescentTouch::Messages);
    assert!(!menu(&bench));
    assert_eq!(told(&bench), []);
}

/// What the wind does to the time until then is no reason to tell the crew again.
#[test]
fn it_goes_from_one_phase_to_the_next_and_not_to_and_fro() {
    let mut bench = planning(target());
    let mut at = |altitude_ft, ahead_nm| {
        move_to(&mut bench, altitude_ft, ahead_nm);
        match page(&bench).status {
            DescentStatus::Ahead(_) => DescentStatus::Ahead(Seconds::ZERO),
            status => status,
        }
    };
    use DescentStatus::{Arrived, Begun, Near, Unknown};
    let far = ahead(0.0);
    for (seconds, status) in [
        (61.0, far),
        (60.0, Near),
        (62.0, Near),
        (119.0, Near),
        (121.0, far),
        (59.0, Near),
        (0.0, Begun),
        (3.0, Begun),
        (59.0, Begun),
        (121.0, far),
        (-20.0, Begun),
    ] {
        assert_eq!(at(5_000.0, before_top(seconds)), status, "{seconds} s");
    }
    for (above_ft, status) in [
        (200.0, Arrived),
        (399.0, Arrived),
        (401.0, Begun),
        (150.0, Arrived),
        (-199.0, Arrived),
        (-201.0, Unknown),
        // It climbs through that altitude and flies on there.
        (150.0, Unknown),
        (201.0, Near),
    ] {
        let status_there = at(1_880.0 + above_ft, 4.0 + 2.0);
        assert_eq!(status_there, status, "{above_ft} feet above");
    }
}

/// A plan that is changed so that another descent begins is told of anew.
#[test]
fn another_descent_is_told_of_again() {
    let with_messages = |bench: &mut Bench| {
        of_menu(bench, DescentTouch::Messages);
        bench.touch(Touch::Back).unwrap();
    };
    let ways: [&dyn Fn(&mut Bench); 3] = [
        // 200 feet lower there are 400 to go.
        &|bench| enter(bench, DescentNumber::Altitude, "800").unwrap(),
        &|bench| {
            work(bench, DescentTouch::Target).unwrap();
            work(bench, DescentTouch::Line(1)).unwrap();
        },
        &|bench| {
            of_menu(bench, DescentTouch::Restore);
            with_messages(bench);
        },
    ];
    for (nth, begin_another) in ways.into_iter().enumerate() {
        let mut bench = planning(target());
        with_messages(&mut bench);
        move_to(&mut bench, 2_080.0, 6.0);
        move_to(&mut bench, 5_000.0, 6.0);
        move_to(&mut bench, 2_080.0, 6.0);
        assert_eq!(told(&bench), [Message::TargetAltitude]);
        begin_another(&mut bench);
        bench.wait(STEP_S);
        assert_eq!(told(&bench), [], "{nth}");
    }
}
