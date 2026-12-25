use sim3x_avionics::navdata::Holds;

use super::{
    cycle_of, date, good_for, noon_of, of_cycle, of_issue, of_no_date, unix_noon, unix_time,
};

#[test]
fn a_cycle_knows_its_dates() {
    let edition = of_cycle("Procedures", "2611");
    assert_eq!(edition.coverage, "Procedures");
    assert_eq!(edition.cycle, "2611");
    assert_eq!(edition.effective, "29-OCT-2026");
    assert_eq!(edition.expires, "26-NOV-2026");
    let ends = unix_noon([2026, 11, 26]).unwrap() as f64;
    assert!(!edition.expired(ends - 86_400.0) && edition.expired(ends + 86_400.0));
}

#[test]
fn every_cycle_of_forty_years_is_found_by_its_code() {
    use flightbag_core::AiracCycle;
    use flightdeck_map::airac::airac_code_at_unix;
    for index in 0..520 {
        let cycle = AiracCycle::from_index(index);
        let code = airac_code_at_unix(cycle.effective_unix_seconds().0);
        assert_eq!(
            cycle_of(&code).map(AiracCycle::index),
            Some(index),
            "{code}"
        );
    }
}

#[test]
fn a_code_that_is_no_cycle_has_no_dates() {
    for code in ["", "26", "2699", "abcd", "二六"] {
        assert_eq!(cycle_of(code), None, "{code}");
        assert_eq!(of_cycle("Waypoints", code).effective, "");
    }
}

#[test]
fn a_day_is_found_in_any_month() {
    for day in [[1970, 1, 1], [2024, 2, 29], [2026, 11, 26], [2059, 12, 31]] {
        let noon = unix_noon(day).expect("a real day");
        assert_eq!(noon % 86_400, 43_200);
        let written = date(noon);
        assert!(written.starts_with(&format!("{:02}-", day[2])), "{written}");
        assert!(written.ends_with(&day[0].to_string()), "{written}");
    }
    assert_eq!(unix_noon([2026, 2, 30]), None);
}

#[test]
fn a_time_is_read_to_its_second_or_not_at_all() {
    assert_eq!(unix_time("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(unix_time("2026-12-24T09:01:00Z"), Some(1_798_102_860));
    assert_eq!(unix_time("2024-02-29T23:59:59Z"), Some(1_709_251_199));
    for text in [
        "",
        "2026-12-24",
        "2026-12-24T09:01:00",
        "2026-12-24T09:01Z",
        "2026-12-24T09:01:00+01:00Z",
        "2026-12-24T24:00:00Z",
        "2026-02-30T09:01:00Z",
        "2026-12-24-01T09:01:00Z",
    ] {
        assert_eq!(unix_time(text), None, "{text}");
    }
}

#[test]
fn what_is_issued_for_each_cycle_is_good_to_the_end_of_it() {
    for (day, beside, cycle, expires) in [
        // Made the day before the cycle its manifest names.
        ("12/23/26", Some("2613"), "2613", "21-JAN-2027"),
        ("12/23/26", None, "2612", "24-DEC-2026"),
        ("12/24/26", Some("2613"), "2613", "21-JAN-2027"),
        ("12/24/26", None, "2613", "21-JAN-2027"),
        // Left behind beside the manifest of a newer set.
        ("11/26/26", Some("2613"), "2612", "24-DEC-2026"),
        ("12/23/23", Some("2613"), "2312", "28-DEC-2023"),
        // Newer than the manifest.
        ("01/25/27", Some("2613"), "2701", "18-FEB-2027"),
        ("12/23/26", Some("no cycle"), "2612", "24-DEC-2026"),
    ] {
        let edition = of_issue("Areas", day, beside);
        let told = (edition.cycle.as_str(), edition.expires.as_str());
        assert_eq!(told, (cycle, expires), "{day} beside {beside:?}");
        assert_eq!(edition.effective_utc_s, noon_of(day));
        let ends = edition.expires_utc_s.unwrap() as f64;
        assert!(!edition.expired(ends - 1.0) && edition.expired(ends));
        assert!(!edition.is_undated());
    }
}

#[test]
fn what_says_no_day_is_of_the_cycle_of_its_manifest_or_undated() {
    assert_eq!(
        of_issue("Areas", "", Some("2613")),
        of_cycle("Areas", "2613")
    );
    for beside in [None, Some("no cycle")] {
        let edition = of_issue("Areas", "a heading", beside);
        assert_eq!(
            (edition.cycle.as_str(), edition.effective.as_str()),
            ("", "")
        );
        assert!(edition.is_undated());
    }
    assert!(of_cycle("Waypoints", "").is_undated());
    let ground = of_no_date("Terrain").holding(Holds::Terrain);
    assert!(!ground.is_undated(), "the ground stays where it is");
}

#[test]
fn a_file_that_the_next_replaces_expires_with_its_last_day() {
    let edition = good_for("Obstacles", "11/26/26", 56);
    assert_eq!(edition.effective, "26-NOV-2026");
    assert_eq!(edition.expires, "21-JAN-2027");
    let last = unix_noon([2027, 1, 21]).unwrap() as f64;
    assert!(!edition.expired(last - 86_400.0) && edition.expired(last));
    assert!(good_for("Obstacles", "a heading", 56).is_undated());
}
