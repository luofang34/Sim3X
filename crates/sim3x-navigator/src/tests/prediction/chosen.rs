//! The day and the time that the crew chooses (fig. 14-18 and 14-19).

use super::*;

fn day(bench: &Bench) -> DateView {
    match bench.page() {
        PageView::Utilities(UtilitiesView::Date(page)) => page,
        page => panic!("{page:?}"),
    }
}

fn time(bench: &Bench) -> TimeView {
    match bench.page() {
        PageView::Utilities(UtilitiesView::Time(page)) => page,
        page => panic!("{page:?}"),
    }
}

/// The values of the three keys.
fn values(bench: &Bench) -> [String; 3] {
    let page = day(bench);
    DatePart::ALL.map(|part| page.value(part).to_string())
}

/// The list over the page, with a star at the one that is chosen.
fn list(bench: &Bench) -> [String; LINES_IN_VIEW] {
    day(bench).list.unwrap().lines.map(|line| {
        line.map_or_else(String::new, |(value, is_chosen)| {
            format!("{value}{}", if is_chosen { "*" } else { "" })
        })
    })
}

/// Takes the value that is so many steps after the first in the list.
fn pick(bench: &mut Bench, part: DatePart, nth: usize) {
    when(bench, WhenTouch::Part(part)).unwrap();
    while bench.touch(Touch::Up).is_ok() {}
    let last = nth.saturating_sub(LINES_IN_VIEW - 1);
    for _ in 0..last {
        bench.touch(Touch::Down).unwrap();
    }
    when(bench, WhenTouch::Line(nth - last)).unwrap();
}

fn on_date(utc: [u32; 3]) -> Bench {
    let mut bench = arriving();
    let days = Day::from_date(utc).unwrap().since(Day::new(0));
    tell_time(&mut bench, Some(f64::from(days) * 86_400.0 + 43_200.0));
    when(&mut bench, WhenTouch::Date).unwrap();
    bench
}

/// A unit that writes the time so, so many minutes ahead of Greenwich.
fn written(format: TimeFormat, offset_min: i16) -> Bench {
    let mut memory = memory();
    memory.settings.time_format = format;
    memory.settings.offset_min = offset_min;
    let mut bench = Bench::of(memory, setup());
    tell_time(&mut bench, Some(NOON_S));
    bench.touch(Touch::Home(HomeKey::Utilities)).unwrap();
    work(&mut bench, UtilityTouch::Key(UtilityKey::Prediction)).unwrap();
    bench
}

fn type_time(bench: &mut Bench, figures: &[u8]) -> Result<(), Refused> {
    when(bench, WhenTouch::Time).unwrap();
    bench.digits(figures);
    bench.touch(Touch::Enter)
}

#[test]
fn each_part_of_the_day_has_a_list_round_the_one_that_is_chosen() {
    let mut bench = arriving();
    when(&mut bench, WhenTouch::Date).unwrap();
    assert_eq!(day(&bench).of.names()[0], "Arrival Date");
    assert_eq!(values(&bench), ["25", "December", "2026"]);
    when(&mut bench, WhenTouch::Part(DatePart::Year)).unwrap();
    assert_eq!(list(&bench), ["2025", "2026*", "2027"]);
    assert_eq!(bench.touch(Touch::Up), REFUSED);
    assert_eq!(when(&mut bench, WhenTouch::Line(3)), REFUSED, "out of view");
    for _ in 0..9 {
        bench.touch(Touch::Down).unwrap();
    }
    assert_eq!(bench.touch(Touch::Down), REFUSED);
    assert_eq!(list(&bench), ["2034", "2035", "2036"]);
    // Only the list can be touched while it is open.
    let part = WhenTouch::Part(DatePart::Day);
    assert_eq!(when(&mut bench, part), REFUSED);
    assert_eq!(when(&mut bench, WhenTouch::Line(3)), REFUSED);
    when(&mut bench, WhenTouch::Line(0)).unwrap();
    assert_eq!(values(&bench), ["25", "December", "2034"]);
    assert_eq!(when(&mut bench, WhenTouch::Line(0)), REFUSED);
    when(&mut bench, WhenTouch::Part(DatePart::Month)).unwrap();
    assert_eq!(list(&bench), ["October", "November", "December*"]);
    bench.touch(Touch::Back).unwrap();
    when(&mut bench, WhenTouch::Part(DatePart::Day)).unwrap();
    assert_eq!(list(&bench), ["24", "25*", "26"]);
    // One step back closes the list, the next leaves the page and all that was chosen on it.
    bench.touch(Touch::Back).unwrap();
    assert_eq!(values(&bench), ["25", "December", "2034"]);
    bench.touch(Touch::Back).unwrap();
    assert_eq!(arrival(&bench), ["25-DEC-26", "12:00 UTC"]);
}

#[test]
fn a_month_ends_with_its_last_day() {
    for (from, month, expected) in [
        ([2027, 1, 31], 1, ["28", "February", "2027"]),
        ([2028, 1, 31], 1, ["29", "February", "2028"]),
        ([2027, 1, 31], 3, ["30", "April", "2027"]),
        ([2027, 1, 31], 6, ["31", "July", "2027"]),
    ] {
        let mut bench = on_date(from);
        pick(&mut bench, DatePart::Month, month);
        assert_eq!(values(&bench), expected);
        when(&mut bench, WhenTouch::Part(DatePart::Day)).unwrap();
        while bench.touch(Touch::Down).is_ok() {}
        assert!(list(&bench)[2].starts_with(expected[0]), "{expected:?}");
    }
    let mut bench = on_date([2028, 2, 29]);
    pick(&mut bench, DatePart::Year, 2);
    assert_eq!(values(&bench), ["28", "February", "2029"]);
}

#[test]
fn the_calendar_goes_both_ways() {
    let mut last: Option<[u32; 3]> = None;
    for count in 0..60_000 {
        let day = Day::new(count);
        assert_eq!(Day::from_date(day.date()), Some(day));
        let [year, month, of_month] = day.date();
        assert!(of_month <= Day::last_of([year, month]));
        // No month is longer than the last day of it that comes.
        if let Some([year, month, of_month]) = last.filter(|_| of_month == 1) {
            assert_eq!(Day::last_of([year, month]), of_month);
        }
        assert!(last < Some(day.date()));
        last = Some(day.date());
    }
    for none in [
        [2026, 0, 1],
        [2026, 13, 1],
        [2026, 1, 0],
        [2026, 2, 29],
        [2100, 2, 29],
        [1969, 12, 31],
        [0, 1, 1],
    ] {
        assert_eq!(Day::from_date(none), None, "{none:?}");
    }
    assert!(Day::from_date([2000, 2, 29]).is_some());
}

#[test]
fn the_day_and_the_time_are_chosen_one_after_the_other() {
    let mut bench = arriving();
    when(&mut bench, WhenTouch::Date).unwrap();
    pick(&mut bench, DatePart::Day, 27);
    bench.touch(Touch::Enter).unwrap();
    assert_eq!(arrival(&bench), ["28-DEC-26", "12:00 UTC"]);
    type_time(&mut bench, &[1, 6, 3, 8]).unwrap();
    assert_eq!(arrival(&bench), ["28-DEC-26", "16:38 UTC"]);
    // What is chosen stays while the present goes on, and while no satellite is received.
    tell_time(&mut bench, Some(NOON_S + 3_600.0));
    assert_eq!(arrival(&bench), ["28-DEC-26", "16:38 UTC"]);
    bench.inputs.satellites = Satellites::NONE;
    bench.wait(STEP_S);
    assert_eq!(arrival(&bench), ["28-DEC-26", "16:38 UTC"]);
    when(&mut bench, WhenTouch::Date).unwrap();
    assert_eq!(values(&bench), ["28", "December", "2026"]);
}

#[test]
fn there_is_nothing_to_choose_before_the_time_is_known() {
    let mut bench = arriving();
    tell_time(&mut bench, None);
    let shown = page(&bench);
    assert_eq!((shown.date, shown.time.is_some()), (None, false));
    assert_eq!(when(&mut bench, WhenTouch::Date), REFUSED);
    assert_eq!(when(&mut bench, WhenTouch::Time), REFUSED);
    choose_place(&mut bench);
    assert!(!page(&bench).can_compute);
    assert_eq!(predict(&mut bench, PredictionTouch::Compute), REFUSED);
}

#[test]
fn a_time_that_no_clock_says_is_refused() {
    for wrong in [[2, 4, 0, 0], [1, 2, 6, 0], [9, 9, 9, 9]] {
        let mut bench = arriving();
        let refused = type_time(&mut bench, &wrong);
        assert_eq!(refused, Err(Refused::ValueOutOfRange), "{wrong:?}");
        bench.touch(Touch::Back).unwrap();
        assert_eq!(arrival(&bench)[1], "12:00 UTC");
    }
    let mut bench = arriving();
    type_time(&mut bench, &[2, 3, 5, 9]).unwrap();
    assert_eq!(arrival(&bench), ["25-DEC-26", "23:59 UTC"]);
    for wrong in [[0, 0, 1, 5], [1, 3, 0, 0]] {
        let mut bench = written(TimeFormat::Local12, 0);
        let refused = type_time(&mut bench, &wrong);
        assert_eq!(refused, Err(Refused::ValueOutOfRange), "{wrong:?}");
    }
}

#[test]
fn a_local_time_is_a_moment_all_over_the_world() {
    let mut bench = written(TimeFormat::Local24, -300);
    choose_place(&mut bench);
    assert_eq!(arrival(&bench), ["25-DEC-26", "07:00 LCL"]);
    type_time(&mut bench, &[2, 2, 3, 0]).unwrap();
    assert_eq!(arrival(&bench), ["25-DEC-26", "22:30 LCL"]);
    predict(&mut bench, PredictionTouch::Compute).unwrap();
    let asked = bench.unit.asks_sky().unwrap().utc.get();
    // Half past three of the next day at Greenwich, less a quarter of an hour.
    assert_eq!(asked - NOON_S, (15.5 - 0.25) * 3_600.0);
}

/// Fig. 14-18 for the keypad; the key for the half of the day is assumed.
#[test]
fn a_clock_of_twelve_hours_has_a_key_for_the_half_of_the_day() {
    let mut bench = written(TimeFormat::Local24, 0);
    when(&mut bench, WhenTouch::Time).unwrap();
    let shown = time(&bench);
    assert_eq!((shown.is_after_noon, shown.zone), (None, "LCL"));
    assert_eq!(shown.entry.value(), Some(1_200.0));
    assert_eq!(bench.touch(Touch::OtherSide), REFUSED);
    let mut bench = written(TimeFormat::Local12, 0);
    assert_eq!(arrival(&bench)[1], "12:00 PM");
    when(&mut bench, WhenTouch::Time).unwrap();
    assert_eq!(time(&bench).of.names()[1], "Arrival Time");
    assert_eq!(
        (time(&bench).is_after_noon, time(&bench).zone),
        (Some(true), "PM")
    );
    bench.touch(Touch::OtherSide).unwrap();
    assert_eq!(
        (time(&bench).is_after_noon, time(&bench).zone),
        (Some(false), "AM")
    );
    bench.touch(Touch::Enter).unwrap();
    assert_eq!(arrival(&bench), ["25-DEC-26", "12:00 AM"]);
    type_time(&mut bench, &[1, 1, 5]).unwrap();
    assert_eq!(arrival(&bench)[1], "1:15 AM");
    when(&mut bench, WhenTouch::Time).unwrap();
    bench.touch(Touch::OtherSide).unwrap();
    bench.touch(Touch::Enter).unwrap();
    assert_eq!(arrival(&bench), ["25-DEC-26", "1:15 PM"]);
}

#[test]
fn on_the_keypad_of_the_time_no_radio_is_tuned() {
    let mut bench = arriving();
    when(&mut bench, WhenTouch::Time).unwrap();
    bench.has_knobs_for_a_number();
}
