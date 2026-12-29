//! The messages that the crew writes for itself (190-01004-03 Rev. P, sec. 14.8).

mod due;

use super::*;

/// Noon of the day of the tests, which the receiver tells, seconds.
const NOON_S: f64 = 20_812.5 * 86_400.0;

fn reminder(bench: &mut Bench, touch: ReminderTouch) -> Result<(), Refused> {
    bench.touch(Touch::Utility(UtilityTouch::Reminder(touch)))
}

fn when(bench: &mut Bench, touch: WhenTouch) -> Result<(), Refused> {
    bench.touch(Touch::Utility(UtilityTouch::When(touch)))
}

/// A unit on the page with the list.
fn listing() -> Bench {
    let mut bench = Bench::new();
    bench.inputs.satellites.clock = Seconds::new(NOON_S).ok();
    bench.wait(STEP_S);
    bench.touch(Touch::Home(HomeKey::Utilities)).unwrap();
    let key = UtilityTouch::Key(UtilityKey::ScheduledMessages);
    bench.touch(Touch::Utility(key)).unwrap();
    bench
}

fn page(bench: &Bench) -> RemindersView {
    match bench.page() {
        PageView::Utilities(UtilitiesView::Reminders(page)) => page,
        page => panic!("{page:?}"),
    }
}

fn list(bench: &Bench) -> ReminderList {
    match page(bench) {
        RemindersView::List(list) => list,
        page => panic!("{page:?}"),
    }
}

fn draft(bench: &Bench) -> DraftView {
    match page(bench) {
        RemindersView::Draft(draft) => draft,
        page => panic!("{page:?}"),
    }
}

/// The words and what is left of each line in view.
fn lines(bench: &Bench) -> Vec<[String; 2]> {
    let lines = list(bench).lines.into_iter().flatten();
    lines
        .map(|line| {
            let remaining = line.remaining.map(|left| left.to_string());
            [
                line.words.as_str().to_owned(),
                remaining.unwrap_or_default(),
            ]
        })
        .collect()
}

fn write_words(bench: &mut Bench, words: &str) {
    reminder(bench, ReminderTouch::Words).unwrap();
    for sign in words.chars() {
        bench.touch(Touch::Sign(sign)).unwrap();
    }
    bench.touch(Touch::Enter).unwrap();
}

fn choose(bench: &mut Bench, kind: ReminderKind) {
    reminder(bench, ReminderTouch::Kind).unwrap();
    reminder(bench, ReminderTouch::Choose(kind)).unwrap();
}

fn set_timer(bench: &mut Bench, digits: &[u8]) {
    reminder(bench, ReminderTouch::Timer).unwrap();
    bench.digits(digits);
    bench.touch(Touch::Enter).unwrap();
}

/// Writes a message and takes it into the list.
fn create(bench: &mut Bench, words: &str, kind: ReminderKind, digits: &[u8]) {
    reminder(bench, ReminderTouch::Create).unwrap();
    write_words(bench, words);
    choose(bench, kind);
    set_timer(bench, digits);
    bench.touch(Touch::Enter).unwrap();
}

/// The place of the message with these words.
fn place(bench: &Bench, words: &str) -> usize {
    let lines = list(bench).lines.into_iter().flatten();
    let mut found = lines.filter(|line| line.words.as_str() == words);
    found.next().unwrap().place
}

fn menu(bench: &mut Bench, words: &str, key: ReminderKey) -> Result<(), Refused> {
    let place = place(bench, words);
    reminder(bench, ReminderTouch::Open(place)).unwrap();
    reminder(bench, ReminderTouch::Key(key))
}

// Fig. 14-49 and 14-50
#[test]
fn a_new_message_begins_as_the_figure_has_it_and_enter_waits_for_words_and_a_time() {
    let mut bench = listing();
    assert!(list(&bench).can_create);
    assert!(lines(&bench).is_empty());
    reminder(&mut bench, ReminderTouch::Create).unwrap();
    let begun = draft(&bench);
    assert_eq!(begun.title(), "Create Scheduled Message");
    assert!(begun.words.is_empty());
    assert_eq!(begun.kind.as_str(), "One Time");
    assert_eq!(begun.time, ReminderTime::Timer(TimerTime::default()));
    assert_eq!(TimerTime::default().to_string(), "00:00:00");
    assert_eq!(bench.view().left.back, Some(BackKey::Cancel));
    assert_eq!(bench.view().right, Right::Enter);
    assert!(!begun.is_whole);
    assert_eq!(bench.touch(Touch::Enter), Err(Refused::KeyInhibited));
    write_words(&mut bench, "CHECK FUEL");
    assert!(!draft(&bench).is_whole);
    assert_eq!(bench.touch(Touch::Enter), Err(Refused::KeyInhibited));
    set_timer(&mut bench, &[0, 0, 0, 1, 0, 0]);
    assert!(draft(&bench).is_whole);
    bench.touch(Touch::Enter).unwrap();
    let kept = ["CHECK FUEL", "00:01:00"].map(ToOwned::to_owned);
    assert_eq!(lines(&bench), [kept]);
    // What was written before does not stand on the page for the next one.
    reminder(&mut bench, ReminderTouch::Create).unwrap();
    assert_eq!(draft(&bench), begun);
}

#[test]
fn a_timer_alone_is_no_message() {
    let mut bench = listing();
    reminder(&mut bench, ReminderTouch::Create).unwrap();
    set_timer(&mut bench, &[1, 0, 0]);
    assert!(!draft(&bench).is_whole);
    assert_eq!(bench.touch(Touch::Enter), Err(Refused::KeyInhibited));
}

#[test]
fn the_words_take_twenty_signs_of_the_keyboard_and_not_only_blanks() {
    let mut bench = listing();
    reminder(&mut bench, ReminderTouch::Create).unwrap();
    reminder(&mut bench, ReminderTouch::Words).unwrap();
    let RemindersView::Words(_, keys) = page(&bench) else {
        panic!("{:?}", page(&bench));
    };
    assert_eq!(bench.view().knobs.double, ["Text Entry", "Psh Enter"]);
    assert_eq!(bench.view().left.back, Some(BackKey::Back));
    bench.touch(Touch::Sign(' ')).unwrap();
    assert_eq!(bench.view().left.back, Some(BackKey::Cancel));
    assert_eq!(bench.touch(Touch::Enter), Err(Refused::KeyInhibited));
    bench.touch(Touch::Erase).unwrap();
    bench.touch(Touch::Sweep(1)).unwrap();
    let RemindersView::Words(entry, swept) = page(&bench) else {
        panic!("{:?}", page(&bench));
    };
    assert!(entry.text().is_empty());
    assert_ne!(swept, keys);
    for sign in "SWITCH FUEL TANKS 12".chars() {
        bench.touch(Touch::Sign(sign)).unwrap();
    }
    assert_eq!(bench.touch(Touch::Sign('3')), Err(Refused::ValueOutOfRange));
    assert_eq!(bench.touch(Touch::Digit(3)), Err(Refused::KeyInhibited));
    bench.touch(Touch::Enter).unwrap();
    assert_eq!(draft(&bench).words.as_str(), "SWITCH FUEL TANKS 12");
    // The keyboard opens with its first set again.
    reminder(&mut bench, ReminderTouch::Words).unwrap();
    assert!(matches!(page(&bench), RemindersView::Words(_, first) if first == keys));
}

#[test]
fn cancel_leaves_the_list_as_it_was() {
    let mut bench = listing();
    create(&mut bench, "OIL", ReminderKind::OneTime, &[1, 0, 0]);
    let before = lines(&bench);
    reminder(&mut bench, ReminderTouch::Create).unwrap();
    write_words(&mut bench, "TANKS");
    set_timer(&mut bench, &[2, 0, 0]);
    bench.touch(Touch::Back).unwrap();
    assert_eq!(lines(&bench), before);
    menu(&mut bench, "OIL", ReminderKey::Edit).unwrap();
    write_words(&mut bench, "TANKS");
    bench.touch(Touch::Back).unwrap();
    bench.touch(Touch::Back).unwrap();
    assert_eq!(lines(&bench), before);
}

#[test]
fn a_timer_has_minutes_and_seconds_below_sixty() {
    let mut bench = listing();
    reminder(&mut bench, ReminderTouch::Create).unwrap();
    for wrong in [[0, 0, 6, 0, 0, 0], [0, 0, 0, 0, 6, 0]] {
        reminder(&mut bench, ReminderTouch::Timer).unwrap();
        bench.digits(&wrong);
        assert_eq!(bench.touch(Touch::Enter), Err(Refused::ValueOutOfRange));
        bench.touch(Touch::Back).unwrap();
    }
    set_timer(&mut bench, &[1, 5, 9, 5, 9]);
    let ReminderTime::Timer(timer) = draft(&bench).time else {
        panic!("{:?}", draft(&bench).time);
    };
    assert_eq!(timer.to_string(), "01:59:59");
}

// 190-01004-03 Rev. P, sec. 14.8, and 190-02046-01 Rev. A, sec. 8.7
#[test]
fn an_event_has_a_day_and_a_time_that_begin_with_the_present_and_lie_ahead() {
    let mut bench = listing();
    reminder(&mut bench, ReminderTouch::Create).unwrap();
    write_words(&mut bench, "CLOSE FLIGHT PLAN");
    assert_eq!(
        when(&mut bench, WhenTouch::Date),
        Err(Refused::KeyInhibited)
    );
    choose(&mut bench, ReminderKind::Event);
    let moment = |bench: &Bench| match draft(bench).time {
        ReminderTime::Moment(moment) => {
            moment.map(|(day, time)| [day.to_string(), time.to_string()])
        }
        time => panic!("{time:?}"),
    };
    let of = |day: &str, time: &str| Some([day.to_owned(), time.to_owned()]);
    assert_eq!(moment(&bench), of("25-DEC-26", "12:00 UTC"));
    assert_eq!(
        reminder(&mut bench, ReminderTouch::Timer),
        Err(Refused::KeyInhibited)
    );
    assert!(!draft(&bench).is_whole);
    let set_time = |bench: &mut Bench, digits: &[u8]| {
        when(bench, WhenTouch::Time).unwrap();
        bench.digits(digits);
        bench.touch(Touch::Enter).unwrap();
    };
    set_time(&mut bench, &[1, 2, 0, 0]);
    assert!(!draft(&bench).is_whole);
    set_time(&mut bench, &[1, 1, 3, 0]);
    assert!(!draft(&bench).is_whole);
    when(&mut bench, WhenTouch::Date).unwrap();
    when(&mut bench, WhenTouch::Part(DatePart::Day)).unwrap();
    when(&mut bench, WhenTouch::Line(2)).unwrap();
    bench.touch(Touch::Enter).unwrap();
    assert_eq!(moment(&bench), of("26-DEC-26", "11:30 UTC"));
    assert!(draft(&bench).is_whole);
    bench.touch(Touch::Enter).unwrap();
    let kept = ["CLOSE FLIGHT PLAN", "23:30:00"].map(ToOwned::to_owned);
    assert_eq!(lines(&bench), [kept]);
}

#[test]
fn nothing_can_be_set_for_an_event_while_nobody_tells_the_time() {
    let mut bench = listing();
    bench.inputs.satellites.clock = None;
    bench.wait(STEP_S);
    reminder(&mut bench, ReminderTouch::Create).unwrap();
    write_words(&mut bench, "OIL");
    choose(&mut bench, ReminderKind::Event);
    assert_eq!(draft(&bench).time, ReminderTime::Moment(None));
    for touch in [WhenTouch::Date, WhenTouch::Time] {
        assert_eq!(when(&mut bench, touch), Err(Refused::KeyInhibited));
    }
    assert!(!draft(&bench).is_whole);
}

#[test]
fn ten_messages_fill_the_list_and_the_key_for_one_more_rests() {
    let mut bench = listing();
    for nth in 0..REMINDERS {
        assert!(list(&bench).can_create, "{nth}");
        create(
            &mut bench,
            &format!("NOTE {nth}"),
            ReminderKind::OneTime,
            &[1, 0, 0],
        );
    }
    assert!(!list(&bench).can_create);
    assert_eq!(
        reminder(&mut bench, ReminderTouch::Create),
        Err(Refused::KeyInhibited)
    );
    let words = |bench: &Bench| lines(bench).into_iter().map(|[words, _]| words);
    assert!(words(&bench).eq(["NOTE 0", "NOTE 1", "NOTE 2"]));
    let Right::Scroll(keys) = bench.view().right else {
        panic!("{:?}", bench.view().right);
    };
    assert_eq!([keys.up(), keys.down()], [false, true]);
    bench.touch(Touch::Drag(9)).unwrap();
    assert!(words(&bench).eq(["NOTE 7", "NOTE 8", "NOTE 9"]));
    // Its place is free again, and no other message moves into it.
    menu(&mut bench, "NOTE 8", ReminderKey::Delete).unwrap();
    assert!(matches!(page(&bench), RemindersView::Asks(words) if words.as_str() == "NOTE 8"));
    reminder(&mut bench, ReminderTouch::Accept).unwrap();
    assert_eq!(place(&bench, "NOTE 9"), 9);
    create(&mut bench, "NEW", ReminderKind::OneTime, &[1, 0, 0]);
    assert_eq!(place(&bench, "NEW"), 8);
}

// 190-02327-03 Rev. H, "Modifying Scheduled Messages"
#[test]
fn a_message_is_deleted_only_when_the_question_is_answered() {
    let mut bench = listing();
    create(&mut bench, "OIL", ReminderKind::OneTime, &[1, 0, 0]);
    let before = lines(&bench);
    menu(&mut bench, "OIL", ReminderKey::Delete).unwrap();
    bench.touch(Touch::Back).unwrap();
    assert!(matches!(page(&bench), RemindersView::Menu(_)));
    bench.touch(Touch::Back).unwrap();
    assert_eq!(lines(&bench), before);
    menu(&mut bench, "OIL", ReminderKey::Delete).unwrap();
    reminder(&mut bench, ReminderTouch::Accept).unwrap();
    assert!(lines(&bench).is_empty());
    assert_eq!(
        reminder(&mut bench, ReminderTouch::Open(0)),
        Err(Refused::KeyInhibited)
    );
}

// 190-02327-03 Rev. H, "Modifying Scheduled Messages"
#[test]
fn a_timer_is_begun_again_from_the_menu_and_an_event_has_none() {
    let mut bench = listing();
    create(&mut bench, "OIL", ReminderKind::Periodic, &[1, 0, 0]);
    bench.wait(20.0);
    assert_eq!(lines(&bench)[0][1], "00:00:40");
    menu(&mut bench, "OIL", ReminderKey::Reset).unwrap();
    assert_eq!(lines(&bench)[0][1], "00:01:00");
    let place = place(&bench, "OIL");
    reminder(&mut bench, ReminderTouch::Open(place)).unwrap();
    let RemindersView::Menu(options) = page(&bench) else {
        panic!("{:?}", page(&bench));
    };
    assert!(options.keys.iter().all(|(_, works)| *works));
    reminder(&mut bench, ReminderTouch::Key(ReminderKey::Edit)).unwrap();
    choose(&mut bench, ReminderKind::Event);
    when(&mut bench, WhenTouch::Time).unwrap();
    bench.digits(&[1, 3, 0, 0]);
    bench.touch(Touch::Enter).unwrap();
    bench.touch(Touch::Enter).unwrap();
    assert_eq!(
        menu(&mut bench, "OIL", ReminderKey::Reset),
        Err(Refused::KeyInhibited)
    );
    let RemindersView::Menu(options) = page(&bench) else {
        panic!("{:?}", page(&bench));
    };
    let works = options.keys.map(|(_, works)| works);
    assert_eq!(works, [true, false, true]);
}

#[test]
fn an_event_that_is_put_off_is_counted_to_its_new_moment() {
    let mut bench = listing();
    reminder(&mut bench, ReminderTouch::Create).unwrap();
    write_words(&mut bench, "OIL");
    choose(&mut bench, ReminderKind::Event);
    for (digits, left) in [([1, 3, 0, 0], "01:00:00"), ([1, 4, 3, 0], "02:30:00")] {
        when(&mut bench, WhenTouch::Time).unwrap();
        bench.digits(&digits);
        bench.touch(Touch::Enter).unwrap();
        bench.touch(Touch::Enter).unwrap();
        assert_eq!(lines(&bench)[0][1], left);
        menu(&mut bench, "OIL", ReminderKey::Edit).unwrap();
    }
}

#[test]
fn new_words_leave_the_timer_alone_and_a_new_timer_begins_it_again() {
    let mut bench = listing();
    create(&mut bench, "OIL", ReminderKind::OneTime, &[1, 0, 0]);
    bench.wait(20.0);
    menu(&mut bench, "OIL", ReminderKey::Edit).unwrap();
    assert_eq!(draft(&bench).title(), "Edit Scheduled Message");
    assert_eq!(draft(&bench).words.as_str(), "OIL");
    write_words(&mut bench, "TANKS");
    bench.wait(5.0);
    bench.touch(Touch::Enter).unwrap();
    let kept = |words: &str, left: &str| [[words.to_owned(), left.to_owned()]];
    assert_eq!(lines(&bench), kept("TANKS", "00:00:35"));
    menu(&mut bench, "TANKS", ReminderKey::Edit).unwrap();
    set_timer(&mut bench, &[2, 0, 0]);
    bench.touch(Touch::Enter).unwrap();
    assert_eq!(lines(&bench), kept("TANKS", "00:02:00"));
    bench.wait(20.0);
    menu(&mut bench, "TANKS", ReminderKey::Edit).unwrap();
    choose(&mut bench, ReminderKind::Periodic);
    bench.touch(Touch::Enter).unwrap();
    assert_eq!(lines(&bench), kept("TANKS", "00:02:00"));
}
