//! The timer for whatever the crew wants to time (190-01004-03 Rev. P, sec. 14.2).

use super::*;

/// How long the preset of a new unit is, seconds (fig. 14-11).
const PRESET_S: f64 = 1_800.0;

fn utility(bench: &mut Bench, touch: UtilityTouch) -> Result<(), Refused> {
    bench.touch(Touch::Utility(touch))
}

fn work(bench: &mut Bench, touch: UtilityTouch) {
    utility(bench, touch).unwrap();
}

/// A unit on the page with the timers.
fn timing() -> Bench {
    let mut bench = Bench::new();
    open(&mut bench);
    bench
}

fn open(bench: &mut Bench) {
    bench.press(Key::Home).unwrap();
    bench.touch(Touch::Home(HomeKey::Utilities)).unwrap();
    work(bench, UtilityTouch::Key(UtilityKey::Timers));
}

fn page(bench: &Bench) -> TimersView {
    match bench.page() {
        PageView::Utilities(UtilitiesView::Timers(page)) => page,
        other => panic!("{other:?}"),
    }
}

fn time(bench: &Bench) -> String {
    page(bench).time.to_string()
}

/// Has the timer count down from so many hours, minutes and seconds.
fn count_down(bench: &mut Bench, from: [u8; 6]) {
    if page(bench).direction == TimerDirection::Up {
        work(bench, UtilityTouch::Direction);
    }
    work(bench, UtilityTouch::Preset);
    bench.digits(&from);
    bench.touch(Touch::Enter).unwrap();
    work(bench, UtilityTouch::Return);
}

// Fig. 14-1
#[test]
fn the_page_of_the_utilities_has_three_keys_in_a_row_and_the_last_in_the_middle() {
    let mut bench = Bench::new();
    bench.touch(Touch::Home(HomeKey::Utilities)).unwrap();
    let names = |bench: &Bench| match bench.page() {
        PageView::Utilities(UtilitiesView::Menu(rows)) => {
            rows.map(|row| row.map(|key| key.map_or("", UtilityKey::as_str)))
        }
        other => panic!("{other:?}"),
    };
    let rows = [
        ["VCALC", "Trip Planning", "Fuel Planning"],
        ["DALT / TAS / Winds", "RAIM Prediction", "Flight Timers"],
        ["Scheduled Messages", "Checklists", "Logs"],
        ["", "Clean Screen", ""],
    ];
    for first in 0..3 {
        assert_eq!(names(&bench), rows[first..first + 2]);
        let goes_on = bench.touch(Touch::Down).is_ok();
        assert_eq!(goes_on, first < 2);
    }
    bench.touch(Touch::Back).unwrap();
    assert!(bench.is_home());
}

#[test]
fn a_utility_that_is_not_built_says_so() {
    let mut bench = Bench::new();
    bench.touch(Touch::Home(HomeKey::Utilities)).unwrap();
    let before = bench.page();
    let keys = UtilityKey::ROWS.into_iter().flatten().flatten();
    let built = [
        UtilityKey::VerticalPlan,
        UtilityKey::Timers,
        UtilityKey::AirData,
        UtilityKey::FuelPlan,
        UtilityKey::Prediction,
        UtilityKey::TripPlan,
        UtilityKey::ScheduledMessages,
        UtilityKey::Checklists,
        UtilityKey::Logs,
        UtilityKey::CleanScreen,
    ];
    for key in keys.filter(|key| !built.contains(key)) {
        let refused = utility(&mut bench, UtilityTouch::Key(key));
        assert_eq!(refused, Err(Refused::KeyInhibited), "{key:?}");
        assert_eq!(bench.view().notice, Some(Notice::NotAvailable), "{key:?}");
        assert_eq!(bench.page(), before, "{key:?}");
    }
}

// Fig. 14-11
#[test]
fn a_new_unit_counts_up_from_nothing_until_it_is_stopped() {
    let mut bench = timing();
    let before = page(&bench);
    assert_eq!(before.direction.as_str(), "Up");
    assert_eq!(before.preset.to_string(), "00:30:00");
    assert_eq!(before.words(), ["Start", "Reset Timer"]);
    bench.wait(5.0);
    assert_eq!(time(&bench), "00:00:00", "nobody has started it");
    work(&mut bench, UtilityTouch::Run);
    bench.wait(17.75);
    assert_eq!(time(&bench), "00:00:17");
    assert_eq!(page(&bench).words(), ["Stop", "Reset Timer"]);
    work(&mut bench, UtilityTouch::Run);
    bench.wait(60.0);
    assert_eq!(time(&bench), "00:00:17");
    work(&mut bench, UtilityTouch::Run);
    bench.wait(3_600.0);
    assert_eq!(time(&bench), "01:00:17");
}

#[test]
fn reset_leads_back_to_nothing_and_a_timer_that_runs_goes_on() {
    let mut bench = timing();
    work(&mut bench, UtilityTouch::Run);
    bench.wait(75.0);
    work(&mut bench, UtilityTouch::Return);
    assert_eq!(time(&bench), "00:00:00");
    bench.wait(2.0);
    assert_eq!(time(&bench), "00:00:02");
    work(&mut bench, UtilityTouch::Run);
    work(&mut bench, UtilityTouch::Return);
    bench.wait(2.0);
    assert_eq!(time(&bench), "00:00:00");
}

#[test]
fn counting_down_it_begins_at_the_preset_and_its_key_leads_back_there() {
    let mut bench = timing();
    work(&mut bench, UtilityTouch::Direction);
    let before = page(&bench);
    assert_eq!(before.direction.as_str(), "Down");
    assert_eq!(before.words(), ["Start", "Preset Timer"]);
    assert_eq!(time(&bench), "00:30:00");
    work(&mut bench, UtilityTouch::Run);
    bench.wait(0.25);
    assert_eq!(time(&bench), "00:30:00", "this second is not over");
    bench.wait(59.75);
    assert_eq!(time(&bench), "00:29:00");
    work(&mut bench, UtilityTouch::Return);
    assert_eq!(time(&bench), "00:30:00");
    bench.wait(1.0);
    assert_eq!(time(&bench), "00:29:59");
}

#[test]
fn the_other_way_begins_where_the_timer_stands() {
    let mut bench = timing();
    work(&mut bench, UtilityTouch::Run);
    bench.wait(17.75);
    work(&mut bench, UtilityTouch::Direction);
    assert_eq!(time(&bench), "00:00:17");
    bench.wait(7.0);
    assert_eq!(time(&bench), "00:00:10");
    work(&mut bench, UtilityTouch::Direction);
    bench.wait(2.0);
    assert_eq!(time(&bench), "00:00:12");
}

#[test]
fn the_preset_is_typed_with_hours_minutes_and_seconds() {
    let mut bench = timing();
    work(&mut bench, UtilityTouch::Direction);
    work(&mut bench, UtilityTouch::Preset);
    let view = bench.view();
    assert_eq!(view.right, Right::Enter);
    assert_eq!(view.left.back, Some(BackKey::Back));
    assert_eq!(view.knobs.double, ["Num Entry", "Psh Enter"]);
    let PageView::Utilities(UtilitiesView::Preset(entry)) = view.page else {
        panic!("{:?}", view.page);
    };
    assert_eq!(entry.value(), Some(3_000.0), "its figures in a row");
    bench.digits(&[1, 2, 0, 5, 1, 0]);
    let too_many = bench.touch(Touch::Digit(0));
    assert_eq!(too_many, Err(Refused::ValueOutOfRange));
    assert_eq!(bench.view().left.back, Some(BackKey::Cancel));
    bench.press(Key::SmallKnob).unwrap();
    assert_eq!(page(&bench).preset.to_string(), "12:05:10");
    // It has not been started, so it stands at its beginning.
    assert_eq!(time(&bench), "12:05:10");
    for wrong in [&[6, 0][..], &[6, 0, 0, 0], &[9, 9, 9, 9]] {
        work(&mut bench, UtilityTouch::Preset);
        bench.digits(wrong);
        let refused = bench.touch(Touch::Enter);
        assert_eq!(refused, Err(Refused::ValueOutOfRange), "{wrong:?}");
        bench.touch(Touch::Back).unwrap();
    }
    work(&mut bench, UtilityTouch::Preset);
    bench.touch(Touch::Erase).unwrap();
    assert_eq!(bench.touch(Touch::Enter), Err(Refused::KeyInhibited));
    bench.touch(Touch::Back).unwrap();
    assert_eq!(page(&bench).preset.to_string(), "12:05:10");
}

#[test]
fn a_new_preset_does_not_move_a_timer_that_is_under_way() {
    let mut bench = timing();
    count_down(&mut bench, [0, 0, 0, 0, 2, 0]);
    work(&mut bench, UtilityTouch::Run);
    bench.wait(5.0);
    work(&mut bench, UtilityTouch::Preset);
    bench.digits(&[1, 0, 0]);
    bench.touch(Touch::Enter).unwrap();
    assert_eq!(time(&bench), "00:00:15");
    work(&mut bench, UtilityTouch::Return);
    assert_eq!(time(&bench), "00:01:00");
}

// Sec. 17
#[test]
fn a_timer_that_has_run_down_stops_at_nothing_and_a_message_tells_it() {
    let mut bench = timing();
    count_down(&mut bench, [0, 0, 0, 0, 0, 5]);
    work(&mut bench, UtilityTouch::Run);
    bench.press(Key::Home).unwrap();
    bench.wait(4.75);
    assert!(!bench.unit.has_unread_message());
    bench.wait(0.25);
    assert!(bench.unit.has_unread_message());
    assert_eq!(bench.messages(), [Message::TimerExpired]);
    assert_eq!(Message::TimerExpired.title("NAV").to_string(), "TIMER");
    bench.wait(30.0);
    assert_eq!(bench.messages(), [Message::TimerExpired]);
    open(&mut bench);
    assert_eq!(time(&bench), "00:00:00");
    // There is nothing left to count.
    assert!(!page(&bench).can_run);
    let refused = utility(&mut bench, UtilityTouch::Run);
    assert_eq!(refused, Err(Refused::KeyInhibited));
    work(&mut bench, UtilityTouch::Return);
    assert_eq!(bench.messages(), []);
    assert_eq!(time(&bench), "00:00:05");
    assert!(page(&bench).can_run);
}

#[test]
fn the_message_goes_too_when_the_timer_is_to_count_up() {
    let mut bench = timing();
    count_down(&mut bench, [0, 0, 0, 0, 0, 1]);
    work(&mut bench, UtilityTouch::Run);
    bench.wait(1.0);
    assert_eq!(bench.messages(), [Message::TimerExpired]);
    work(&mut bench, UtilityTouch::Direction);
    assert_eq!(bench.messages(), []);
    work(&mut bench, UtilityTouch::Run);
    bench.wait(1.0);
    assert_eq!(time(&bench), "00:00:01");
}

#[test]
fn one_that_is_turned_round_at_nothing_has_not_counted_down() {
    let mut bench = timing();
    work(&mut bench, UtilityTouch::Run);
    bench.wait(0.5);
    work(&mut bench, UtilityTouch::Direction);
    bench.wait(1.0);
    assert_eq!(bench.messages(), []);
    let page = page(&bench);
    assert_eq!((page.is_running, page.can_run), (false, false));
    assert_eq!(time(&bench), "00:00:00");
}

#[test]
fn one_that_counts_up_never_runs_out() {
    let mut bench = timing();
    work(&mut bench, UtilityTouch::Run);
    bench.wait(PRESET_S + 1.0);
    assert_eq!(bench.messages(), []);
    assert_eq!(time(&bench), "00:30:01");
}

#[test]
fn a_supply_that_goes_takes_the_count_and_leaves_what_was_set() {
    let mut bench = timing();
    count_down(&mut bench, [0, 1, 0, 0, 0, 0]);
    work(&mut bench, UtilityTouch::Run);
    bench.wait(10.0);
    bench.lose_supply();
    bench.touch(Touch::Anywhere).unwrap();
    bench.touch(Touch::Continue).unwrap();
    bench.touch(Touch::Continue).unwrap();
    open(&mut bench);
    let after = page(&bench);
    assert_eq!(after.direction, TimerDirection::Down);
    assert_eq!(after.preset.to_string(), "01:00:00");
    bench.wait(10.0);
    assert_eq!(time(&bench), "01:00:00");
}

// Table 1-1 and table 1-3
#[test]
fn a_field_shows_the_timer_and_another_leads_to_the_utilities() {
    let mut memory = memory();
    memory.settings.field = Field::Data(FieldData::GenericTimer);
    let mut bench = Bench::of(memory, setup());
    let shown = |bench: &Bench| match bench.view().field.unwrap().value {
        Some(FieldValue::Timer(time)) => time.to_string(),
        other => panic!("{other:?}"),
    };
    assert_eq!(shown(&bench), "00:00:00");
    open(&mut bench);
    work(&mut bench, UtilityTouch::Run);
    bench.press(Key::Home).unwrap();
    bench.wait(61.0);
    assert_eq!(shown(&bench), "00:01:01");
    memory.settings.field = Field::Page(FieldPage::Utilities);
    let mut bench = Bench::of(memory, setup());
    bench.touch(Touch::Field).unwrap();
    let is_there =
        |bench: &Bench| matches!(bench.page(), PageView::Utilities(UtilitiesView::Menu(_)));
    assert!(is_there(&bench));
    bench.touch(Touch::Back).unwrap();
    assert!(bench.is_home());
}

// Table 1-2
#[test]
fn a_key_that_is_chosen_for_a_field_starts_the_timer_and_stops_it() {
    let mut memory = memory();
    memory.settings.field = Field::Function(FieldFunction::Timer);
    let mut bench = Bench::of(memory, setup());
    let counted = |bench: &Bench| {
        let mut copy = *bench;
        open(&mut copy);
        time(&copy)
    };
    bench.wait(5.0);
    assert_eq!(counted(&bench), "00:00:00");
    bench.touch(Touch::Field).unwrap();
    assert!(bench.is_home(), "it leads nowhere");
    bench.wait(17.0);
    bench.touch(Touch::Field).unwrap();
    bench.wait(5.0);
    assert_eq!(counted(&bench), "00:00:17");
}
