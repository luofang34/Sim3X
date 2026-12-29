//! The timer of the trip and the time of departure (190-01004-03 Rev. P, sec. 14.2).

use sim3x_lines::GroundSpeed;

use super::*;

/// 16:07 of a day, seconds.
const BEGIN_S: f64 = 20_812.0 * 86_400.0 + 58_020.0;

fn work(bench: &mut Bench, touch: UtilityTouch) {
    bench.touch(Touch::Utility(touch)).unwrap();
}

fn trip(bench: &mut Bench, touch: TripTouch) {
    work(bench, UtilityTouch::Trip(touch));
}

fn open(bench: &mut Bench) {
    bench.press(Key::Home).unwrap();
    bench.touch(Touch::Home(HomeKey::Utilities)).unwrap();
    work(bench, UtilityTouch::Key(UtilityKey::Timers));
    work(bench, UtilityTouch::OtherTimers);
}

/// Goes on for so many seconds at so many knots. The clock goes with it if there is one.
fn go_on(bench: &mut Bench, knots: f64, for_s: f64) {
    let mut left_s = for_s;
    while left_s > 0.0 {
        let report = bench.inputs.satellites.report.as_mut().unwrap();
        report.ground_speed = GroundSpeed::new(knots).ok();
        report.utc = report
            .utc
            .and_then(|utc| Seconds::new(utc.get() + STEP_S).ok());
        bench.wait(STEP_S);
        left_s -= STEP_S;
    }
}

fn tell_time(bench: &mut Bench, utc_s: f64) {
    let report = bench.inputs.satellites.report.as_mut().unwrap();
    report.utc = Seconds::new(utc_s).ok();
}

/// A unit that has just started on the ground and stands on this page.
fn started(setup: Setup) -> Bench {
    let mut memory = memory();
    memory.settings.time_format = TimeFormat::Utc;
    let mut bench = Bench {
        unit: Navigator::remembered(memory, setup),
        inputs: healthy(),
    };
    tell_time(&mut bench, BEGIN_S);
    go_on(&mut bench, 0.0, STEP_S);
    open(&mut bench);
    bench
}

fn page(bench: &Bench) -> TripView {
    match bench.page() {
        PageView::Utilities(UtilitiesView::Trip(page)) => page,
        other => panic!("{other:?}"),
    }
}

fn time(bench: &Bench) -> String {
    page(bench).time.to_string()
}

fn departure(bench: &Bench) -> Option<String> {
    page(bench).departure.map(|time| time.to_string())
}

// Fig. 14-11 and 14-12
#[test]
fn a_key_leads_from_the_one_timer_to_the_others_and_back() {
    let mut bench = started(setup());
    assert_eq!(bench.view().right, Right::GenericTimer);
    let before = page(&bench);
    let starts = [before.timer_start, before.departure_start];
    assert_eq!(starts.map(TimerStart::as_str), ["In Air", "Power On"]);
    let foreign = bench.touch(Touch::Utility(UtilityTouch::Direction));
    assert_eq!(foreign, Err(Refused::KeyInhibited));
    work(&mut bench, UtilityTouch::OtherTimers);
    assert_eq!(bench.view().right, Right::TripTimers);
    let foreign = bench.touch(Touch::Utility(UtilityTouch::Trip(TripTouch::ResetTimer)));
    assert_eq!(foreign, Err(Refused::KeyInhibited));
    work(&mut bench, UtilityTouch::OtherTimers);
    assert_eq!(page(&bench), before);
    bench.touch(Touch::Back).unwrap();
    let is_menu = matches!(bench.page(), PageView::Utilities(UtilitiesView::Menu(_)));
    assert!(is_menu);
}

#[test]
fn the_trip_is_timed_in_the_air_or_with_the_power_on() {
    let mut bench = started(setup());
    go_on(&mut bench, 30.0, 60.0);
    assert_eq!(time(&bench), "00:00:00", "not faster than the threshold");
    go_on(&mut bench, 31.0, 75.0);
    assert_eq!(time(&bench), "00:01:15");
    // A flight after another adds to it.
    go_on(&mut bench, 5.0, 60.0);
    assert_eq!(time(&bench), "00:01:15");
    go_on(&mut bench, 90.0, 5.0);
    assert_eq!(time(&bench), "00:01:20");
    trip(&mut bench, TripTouch::ResetTimer);
    assert_eq!(time(&bench), "00:00:00");
    go_on(&mut bench, 90.0, 2.0);
    assert_eq!(time(&bench), "00:00:02", "it goes on from there");
    trip(&mut bench, TripTouch::TimerStart);
    assert_eq!(page(&bench).timer_start, TimerStart::PowerOn);
    go_on(&mut bench, 0.0, 10.0);
    assert_eq!(time(&bench), "00:00:12");
    trip(&mut bench, TripTouch::TimerStart);
    go_on(&mut bench, 0.0, 10.0);
    assert_eq!(time(&bench), "00:00:12");
}

#[test]
fn how_fast_an_aircraft_is_in_the_air_is_set_by_the_installer() {
    let mut bench = started(Setup {
        in_air_kt: 50.0,
        ..setup()
    });
    go_on(&mut bench, 45.0, 10.0);
    assert_eq!(time(&bench), "00:00:00");
    go_on(&mut bench, 55.0, 10.0);
    assert_eq!(time(&bench), "00:00:10");
}

#[test]
fn an_aircraft_whose_speed_is_lost_stays_in_the_air() {
    let mut bench = started(setup());
    go_on(&mut bench, 90.0, 10.0);
    bench.inputs.satellites.report = None;
    bench.wait(10.0);
    assert_eq!(time(&bench), "00:00:20");
}

#[test]
fn the_departure_is_the_first_start_until_the_crew_sets_it() {
    let mut bench = started(setup());
    go_on(&mut bench, 0.0, 180.0);
    assert_eq!(departure(&bench).as_deref(), Some("16:07 UTC"), "the power");
    trip(&mut bench, TripTouch::DepartureStart);
    assert_eq!(page(&bench).departure_start, TimerStart::InAir);
    assert_eq!(departure(&bench), None, "it has not flown");
    go_on(&mut bench, 60.0, 120.0);
    assert_eq!(departure(&bench).as_deref(), Some("16:10 UTC"));
    go_on(&mut bench, 0.0, 60.0);
    go_on(&mut bench, 60.0, 60.0);
    assert_eq!(departure(&bench).as_deref(), Some("16:10 UTC"));
    trip(&mut bench, TripTouch::ResetTime);
    assert_eq!(departure(&bench).as_deref(), Some("16:14 UTC"));
    go_on(&mut bench, 60.0, 600.0);
    assert_eq!(departure(&bench).as_deref(), Some("16:14 UTC"));
    trip(&mut bench, TripTouch::DepartureStart);
    assert_eq!(departure(&bench).as_deref(), Some("16:07 UTC"));
}

#[test]
fn a_departure_before_the_time_is_known_is_told_afterwards() {
    let mut bench = started(setup());
    let report = bench.inputs.satellites.report.as_mut().unwrap();
    report.utc = None;
    bench.lose_supply();
    bench.touch(Touch::Anywhere).unwrap();
    bench.touch(Touch::Continue).unwrap();
    bench.touch(Touch::Continue).unwrap();
    open(&mut bench);
    go_on(&mut bench, 0.0, 240.0);
    assert_eq!(departure(&bench), None);
    tell_time(&mut bench, BEGIN_S + 270.0);
    go_on(&mut bench, 0.0, STEP_S);
    assert_eq!(departure(&bench).as_deref(), Some("16:07 UTC"));
    // It stays when the satellites are lost.
    bench.inputs.satellites.report = None;
    bench.wait(600.0);
    assert_eq!(departure(&bench).as_deref(), Some("16:07 UTC"));
}

#[test]
fn a_supply_that_goes_takes_the_count_and_leaves_what_starts_it() {
    let mut bench = started(setup());
    trip(&mut bench, TripTouch::TimerStart);
    trip(&mut bench, TripTouch::DepartureStart);
    go_on(&mut bench, 60.0, 600.0);
    bench.inputs.satellites.report = Some(report());
    bench.lose_supply();
    bench.touch(Touch::Anywhere).unwrap();
    bench.touch(Touch::Continue).unwrap();
    bench.touch(Touch::Continue).unwrap();
    open(&mut bench);
    let after = page(&bench);
    assert_eq!(after.timer_start, TimerStart::PowerOn);
    assert_eq!(after.departure_start, TimerStart::InAir);
    assert_eq!(after.departure, None);
    assert!(["00:00:00", "00:00:01"].contains(&time(&bench).as_str()));
}

// Table 1-1
#[test]
fn a_field_shows_the_timer_of_the_trip() {
    let mut memory = memory();
    memory.settings.field = Field::Data(FieldData::TripTimer);
    memory.trip.timer = TimerStart::PowerOn;
    let mut bench = Bench::of(memory, setup());
    bench.wait(61.0);
    let shown = bench.view().field.unwrap().value;
    assert!(matches!(shown, Some(FieldValue::Timer(time)) if time.to_string() == "00:01:01"));
}
