use super::*;

fn open_logs() -> Bench {
    let mut bench = Bench::new();
    bench.touch(Touch::Home(HomeKey::Utilities)).unwrap();
    while bench.touch(Touch::Down).is_ok() {}
    bench
        .touch(Touch::Utility(UtilityTouch::Key(UtilityKey::Logs)))
        .unwrap();
    bench
}

fn entry(from: &str, to: &str, distance_nm: f64, duration_s: f64, is_active: bool) -> LogEntry {
    LogEntry {
        from: Text::new(from).unwrap(),
        to: Text::new(to).unwrap(),
        distance_nm,
        duration_s,
        is_active,
    }
}

// 190-01004-03 Rev. P, sec. 14
#[test]
fn utilities_logs_opens_and_shows_empty_or_paged_flights() {
    let mut bench = open_logs();
    assert_eq!(bench.unit.asks_logs(), Some(LogsAsk { from: 0 }));
    let PageView::Utilities(UtilitiesView::Logs(empty)) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    assert_eq!((empty.total, empty.entries), (0, [None; LOGS_IN_VIEW]));

    let first = [
        Some(entry("KDOV", "", 12.5, 900.0, true)),
        Some(entry("KILG", "KDOV", 42.0, 2_100.0, false)),
        Some(entry("KPHL", "KILG", 28.0, 1_500.0, false)),
    ];
    bench.inputs.page = Some(PageAnswer::Logs(LogsAnswer {
        total: 4,
        from: 0,
        entries: first,
    }));
    bench.wait(STEP_S);
    let PageView::Utilities(UtilitiesView::Logs(view)) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    assert_eq!((view.total, view.entries), (4, first));
    assert_eq!((view.scroll.first, view.scroll.rows), (0, 4));

    bench.touch(Touch::Down).unwrap();
    assert_eq!(bench.unit.asks_logs(), Some(LogsAsk { from: 1 }));
    let tail = [
        Some(entry("KILG", "KDOV", 42.0, 2_100.0, false)),
        Some(entry("KPHL", "KILG", 28.0, 1_500.0, false)),
        Some(entry("KTTN", "KPHL", 31.0, 1_800.0, false)),
    ];
    bench.inputs.page = Some(PageAnswer::Logs(LogsAnswer {
        total: 4,
        from: 1,
        entries: tail,
    }));
    bench.wait(STEP_S);
    let PageView::Utilities(UtilitiesView::Logs(paged)) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    assert_eq!(paged.entries, tail);
    assert_eq!((paged.scroll.first, paged.scroll.rows), (1, 4));
    bench.touch(Touch::Back).unwrap();
    assert!(matches!(
        bench.page(),
        PageView::Utilities(UtilitiesView::Menu(_))
    ));
}
