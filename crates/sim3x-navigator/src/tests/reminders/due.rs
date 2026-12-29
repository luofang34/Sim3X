//! A message whose time has come, in the list with those of the unit.

use super::*;

/// The first line of the list that is open.
fn first(bench: &Bench) -> Option<MessageLine> {
    match bench.page() {
        PageView::Messages(list) => list.lines[0],
        page => panic!("{page:?}"),
    }
}

fn written(words: &str) -> MessageLine {
    MessageLine::Crew(Text::new(words).unwrap())
}

/// The crew opens the list and leaves it.
fn read(bench: &mut Bench) {
    bench.touch(Touch::Messages).unwrap();
    bench.touch(Touch::Messages).unwrap();
}

/// Power goes for `off_s`, and comes back.
fn without_power(bench: &mut Bench, off_s: f64) {
    bench.inputs.is_fed = false;
    bench.wait(off_s);
    let clock = bench.inputs.satellites.clock.unwrap();
    bench.inputs.satellites.clock = Seconds::new(clock.get() + off_s).ok();
    bench.inputs.is_fed = true;
    bench.wait(STEP_S);
}

/// The crew agrees to the start pages and opens the list of its messages.
fn start(bench: &mut Bench) {
    for touch in [Touch::Anywhere, Touch::Continue, Touch::Continue] {
        bench.touch(touch).unwrap();
    }
    bench.touch(Touch::Home(HomeKey::Utilities)).unwrap();
    let key = UtilityTouch::Key(UtilityKey::ScheduledMessages);
    bench.touch(Touch::Utility(key)).unwrap();
}

// 190-01004-03 Rev. P, sec. 14.8
#[test]
fn a_message_for_once_is_told_when_its_timer_has_run_out_and_after_each_start() {
    let mut bench = listing();
    create(&mut bench, "CHECK FUEL", ReminderKind::OneTime, &[1, 0]);
    bench.wait(9.0);
    assert!(!bench.unit.has_unread_message());
    assert_eq!(bench.listed(), []);
    bench.wait(1.5);
    assert!(bench.unit.has_unread_message());
    assert_eq!(bench.listed(), [written("CHECK FUEL")]);
    bench.touch(Touch::Messages).unwrap();
    assert!(!bench.unit.has_unread_message());
    bench.wait(5.0);
    assert_eq!(first(&bench), Some(written("CHECK FUEL")));
    bench.touch(Touch::Messages).unwrap();
    assert_eq!(bench.listed(), [], "it was read and left");
    bench.wait(60.0);
    assert_eq!(bench.listed(), []);
    for _ in 0..2 {
        without_power(&mut bench, 5.0);
        start(&mut bench);
        assert!(bench.unit.has_unread_message());
        assert_eq!(bench.listed(), [written("CHECK FUEL")]);
        read(&mut bench);
        assert!(!bench.unit.has_unread_message());
    }
    menu(&mut bench, "CHECK FUEL", ReminderKey::Delete).unwrap();
    reminder(&mut bench, ReminderTouch::Accept).unwrap();
    without_power(&mut bench, 5.0);
    start(&mut bench);
    assert_eq!(bench.listed(), []);
}

// The same section
#[test]
fn a_periodic_message_is_told_each_time_that_its_timer_has_run_out() {
    let mut bench = listing();
    create(&mut bench, "OIL", ReminderKind::Periodic, &[1, 0]);
    for _ in 0..3 {
        bench.wait(7.0);
        assert!(!bench.unit.has_unread_message());
        bench.wait(3.0);
        assert_eq!(bench.listed(), [written("OIL")]);
        read(&mut bench);
        assert_eq!(bench.listed(), []);
    }
}

#[test]
fn one_that_comes_while_the_list_is_open_is_read_there() {
    let mut bench = listing();
    create(&mut bench, "OIL", ReminderKind::OneTime, &[1, 0]);
    bench.touch(Touch::Messages).unwrap();
    assert_eq!(first(&bench), None);
    bench.wait(11.0);
    assert_eq!(first(&bench), Some(written("OIL")));
    assert!(!bench.unit.has_unread_message());
    bench.press(Key::Home).unwrap();
    bench.wait(STEP_S);
    assert_eq!(bench.listed(), [], "it was read and left");
}

// 190-02046-01 Rev. A, sec. 8.7
#[test]
fn without_power_a_timer_rests_and_an_event_of_that_time_is_told_afterwards() {
    let mut bench = listing();
    create(&mut bench, "OIL", ReminderKind::OneTime, &[1, 0, 0]);
    reminder(&mut bench, ReminderTouch::Create).unwrap();
    write_words(&mut bench, "CLOSE FLIGHT PLAN");
    choose(&mut bench, ReminderKind::Event);
    when(&mut bench, WhenTouch::Time).unwrap();
    bench.digits(&[1, 3, 0, 0]);
    bench.touch(Touch::Enter).unwrap();
    bench.touch(Touch::Enter).unwrap();
    bench.wait(20.0);
    without_power(&mut bench, 1800.0);
    assert!(!bench.unit.has_unread_message());
    start(&mut bench);
    let oil = lines(&bench);
    let oil = oil.iter().find(|[words, _]| words == "OIL").unwrap();
    assert!(["00:00:38", "00:00:39", "00:00:40"].contains(&oil[1].as_str()));
    assert_eq!(bench.listed(), []);
    without_power(&mut bench, 1800.0);
    assert!(bench.unit.has_unread_message());
    start(&mut bench);
    assert_eq!(bench.listed(), [written("CLOSE FLIGHT PLAN")]);
    read(&mut bench);
    without_power(&mut bench, 5.0);
    start(&mut bench);
    assert_eq!(bench.listed(), [], "an event is told once");
}

/// What waits to be read in the place of a message is never another one.
#[test]
fn a_message_that_is_deleted_or_changed_before_it_was_read_is_told_no_more() {
    let mut bench = listing();
    create(&mut bench, "OIL", ReminderKind::OneTime, &[1, 0]);
    bench.wait(11.0);
    let first = place(&bench, "OIL");
    menu(&mut bench, "OIL", ReminderKey::Delete).unwrap();
    reminder(&mut bench, ReminderTouch::Accept).unwrap();
    assert!(!bench.unit.has_unread_message());
    create(&mut bench, "TANKS", ReminderKind::OneTime, &[1, 0]);
    assert_eq!(place(&bench, "TANKS"), first);
    assert!(!bench.unit.has_unread_message());
    assert_eq!(bench.listed(), []);
    bench.wait(11.0);
    assert_eq!(bench.listed(), [written("TANKS")]);
    // Other words are still the same message, and another timer is a new wait.
    menu(&mut bench, "TANKS", ReminderKey::Edit).unwrap();
    write_words(&mut bench, "LEFT TANK");
    bench.touch(Touch::Enter).unwrap();
    assert!(bench.unit.has_unread_message());
    assert_eq!(bench.listed(), [written("LEFT TANK")]);
    menu(&mut bench, "LEFT TANK", ReminderKey::Edit).unwrap();
    set_timer(&mut bench, &[3, 0]);
    bench.touch(Touch::Enter).unwrap();
    assert!(!bench.unit.has_unread_message());
    assert_eq!(bench.listed(), []);
    bench.wait(31.0);
    assert_eq!(bench.listed(), [written("LEFT TANK")]);
    menu(&mut bench, "LEFT TANK", ReminderKey::Reset).unwrap();
    assert_eq!(bench.listed(), []);
}

/// Those of the crew stand with those of the unit, the newest first.
#[test]
fn all_of_them_and_those_of_the_unit_have_room_in_one_list() {
    let mut bench = listing();
    for nth in 0..REMINDERS {
        create(
            &mut bench,
            &format!("NOTE {nth}"),
            ReminderKind::OneTime,
            &[1, 0, 0],
        );
    }
    bench.inputs.faults.fan = true;
    bench.wait(70.0);
    bench.inputs.faults.hot = true;
    bench.wait(STEP_S);
    let list = bench.listed();
    assert_eq!(list.len(), REMINDERS + 2);
    assert_eq!(list[0], MessageLine::Unit(Message::Hot));
    assert_eq!(list[REMINDERS + 1], MessageLine::Unit(Message::Fan));
    // The list of the crew's own ones begins with those that are due.
    menu(&mut bench, "NOTE 0", ReminderKey::Reset).unwrap();
    assert_eq!(bench.listed().len(), REMINDERS + 1);
    assert_eq!(lines(&bench)[0][0], "NOTE 1");
}

#[test]
fn the_unit_keeps_them_and_has_told_what_was_read_before_it_was_known() {
    let mut bench = listing();
    create(&mut bench, "OIL", ReminderKind::OneTime, &[1, 0]);
    create(&mut bench, "TANKS", ReminderKind::Periodic, &[1, 0, 0]);
    bench.wait(11.0);
    read(&mut bench);
    let again = Bench::of(bench.unit.memory(), setup());
    bench.wait(STEP_S);
    assert_eq!(again.unit.memory().reminders, bench.unit.memory().reminders);
    // It has been working all along, and was not switched on.
    assert_eq!(again.listed(), []);
}
