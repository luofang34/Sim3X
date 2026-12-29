//! The page for a direct course (190-01004-03 Rev. P, sec. 5).

use super::*;

fn direct(bench: &Bench) -> DirectView {
    match page(bench) {
        PlanPageView::Direct(view) => view,
        page => panic!("{page:?}"),
    }
}

/// The identifier on the key with the waypoint, and the course that would be flown.
fn chosen(bench: &Bench) -> (Option<String>, Option<Angle>) {
    match direct(bench) {
        DirectView::Waypoint { chosen, course, .. } => {
            (chosen.map(|one| one.ident.as_str().to_owned()), course)
        }
        list @ DirectView::List(_) => panic!("{list:?}"),
    }
}

pub(super) fn magnetic(deg: f64) -> Angle {
    Angle {
        direction: Direction::new(deg).unwrap(),
        from: NavAngle::Magnetic,
    }
}

/// An aircraft that flies along a plan, where north by the compass is 11 degrees to the west, with
/// the page open.
fn opened(plan: Plan) -> Bench {
    let mut bench = Bench::new();
    bench.inputs.plan = Some(plan);
    bench.inputs.variation_deg = Some(-11.0);
    bench.wait(STEP_S);
    bench.press(Key::DirectTo).unwrap();
    bench
}

/// The same with KFRG on the page, seven miles away on a true bearing of 30 degrees.
fn with_waypoint() -> Bench {
    let mut bench = opened(plan(&["KA", "KB", "KC"], Some(1)));
    bench.direct(DirectTouch::Waypoint).unwrap();
    bench.look_up("KFRG", &[place("KFRG", "Republic")], None);
    bench.touch(Touch::Enter).unwrap();
    bench.find(&[place("KFRG", "Republic")], None);
    bench
}

impl Bench {
    fn direct(&mut self, touch: DirectTouch) -> Result<(), Refused> {
        self.plan(PlanTouch::Direct(touch))
    }
}

// Sec. 5.1.
#[test]
fn a_waypoint_is_entered_and_flown_to() {
    let mut bench = opened(plan(&["KA", "KB", "KC"], Some(1)));
    assert_eq!(chosen(&bench), (None, None));
    assert_eq!(bench.unit.search(), None);
    let view = bench.view();
    assert_eq!(view.right, Right::ActivateDirect(false));
    assert_eq!(view.left.key, Some(LeftKey::RemoveDirect { works: false }));
    assert_eq!(view.left.back, Some(BackKey::Cancel));
    for touch in [
        DirectTouch::Activate,
        DirectTouch::Course,
        DirectTouch::Hold,
        DirectTouch::Remove,
        DirectTouch::Line(0),
    ] {
        assert_eq!(bench.direct(touch), REFUSED, "{touch:?}");
    }

    bench = with_waypoint();
    let republic = place("KFRG", "Republic");
    assert_eq!(
        bench.unit.search(),
        Some(Search::Chosen(republic.waypoint)),
        "to say what it is"
    );
    let DirectView::Waypoint { place, bearing, .. } = direct(&bench) else {
        panic!("{:?}", direct(&bench));
    };
    assert_eq!((place, bearing), (Some(republic), Some(magnetic(41.0))));
    assert_eq!(chosen(&bench).1, Some(magnetic(41.0)), "straight there");
    assert_eq!(bench.view().right, Right::ActivateDirect(true));
    bench.direct(DirectTouch::Activate).unwrap();
    let asked = bench.unit.take_request();
    assert_eq!(asked, Some(PlanRequest::DirectTo(republic.waypoint, None)));
    assert_eq!(idents(&bench), ["KA", "KB", "KC"], "the plan is shown");
    bench.touch(Touch::Back).unwrap();
    assert!(bench.is_home());
}

// Sec. 5.1, steps 3 and 4, fig. 5-2.
#[test]
fn a_course_that_was_entered_is_counted_from_the_north_of_the_crew() {
    let republic = place("KFRG", "Republic").waypoint;
    for (digits, shown_deg, true_deg) in [
        ([0, 9, 0], 90.0, 79.0),
        ([0, 0, 5], 5.0, 354.0),
        ([3, 6, 0], 0.0, 349.0),
    ] {
        let mut bench = with_waypoint();
        bench.direct(DirectTouch::Course).unwrap();
        assert!(matches!(
            page(&bench),
            PlanPageView::Number(PlanNumber::Course, _)
        ));
        assert_eq!(bench.view().right, Right::Enter);
        bench.digits(&digits);
        bench.touch(Touch::Enter).unwrap();
        assert_eq!(
            chosen(&bench),
            (Some("KFRG".to_owned()), Some(magnetic(shown_deg)))
        );
        bench.press(Key::SmallKnob).unwrap();
        let course = Direction::new(true_deg).ok();
        assert_eq!(
            bench.unit.take_request(),
            Some(PlanRequest::DirectTo(republic, course)),
            "the knob activates it too"
        );
    }
    let mut bench = with_waypoint();
    bench.direct(DirectTouch::Course).unwrap();
    bench.digits(&[3, 6, 1]);
    assert_eq!(bench.touch(Touch::Enter), Err(Refused::ValueOutOfRange));
    bench.touch(Touch::Back).unwrap();
    assert_eq!(chosen(&bench).1, Some(magnetic(41.0)), "nothing is entered");
    // Nobody can count from a north that is not known.
    bench.inputs.variation_deg = None;
    bench.wait(STEP_S);
    assert_eq!(chosen(&bench).1, None);
    assert_eq!(bench.direct(DirectTouch::Course), REFUSED);
    bench.direct(DirectTouch::Activate).unwrap();
}

// Sec. 5.2.
#[test]
fn a_waypoint_of_the_plan_is_chosen_and_no_hold() {
    let mut with_hold = plan(&["KA", "KB", "HOLD", "KC"], Some(1));
    if let Some(row) = &mut with_hold.rows[2] {
        (row.kind, row.waypoint) = (RowKind::Hold, None);
    }
    let mut bench = opened(with_hold);
    bench.direct(DirectTouch::Tab(DirectTab::Plan)).unwrap();
    assert_eq!(bench.unit.search(), None);
    let lines = |bench: &Bench| match direct(bench) {
        DirectView::List(DirectList::Plan(lines)) => lines
            .into_iter()
            .flatten()
            .map(|line| (line.ident.as_str().to_owned(), line.works))
            .collect::<Vec<_>>(),
        view => panic!("{view:?}"),
    };
    let named = |ident: &str, works| (ident.to_owned(), works);
    let in_view = [named("KA", true), named("KB", true), named("HOLD", false)];
    assert_eq!(lines(&bench), in_view);
    assert_eq!(bench.direct(DirectTouch::Line(2)), REFUSED);
    assert_eq!(bench.direct(DirectTouch::Activate), REFUSED);
    bench.touch(Touch::Down).unwrap();
    assert_eq!(lines(&bench)[2], named("KC", true));
    assert_eq!(bench.direct(DirectTouch::Line(3)), REFUSED);
    bench.direct(DirectTouch::Line(2)).unwrap();
    assert_eq!(chosen(&bench).0, Some("KC".to_owned()));
    assert_eq!(bench.unit.take_request(), None);
}

/// The unit is told only a part of a long plan: that round the rows in view.
#[test]
fn the_list_of_the_plan_asks_for_the_rows_it_shows() {
    let mut long = plan(&["KA"; PLAN_ROWS], Some(1));
    long.count = 60;
    let mut bench = opened(long);
    bench.direct(DirectTouch::Tab(DirectTab::Plan)).unwrap();
    assert_eq!(bench.unit.plan_from(), 0);
    bench.touch(Touch::Drag(30)).unwrap();
    let from = bench.unit.plan_from();
    assert!((20..=30).contains(&from), "{from}");
}

// Sec. 5.3, fig. 5-6 and 5-7.
#[test]
fn one_of_the_nearest_airports_is_chosen() {
    let mut bench = opened(plan(&[], None));
    let wanted = NearestAirports {
        length_ft: 2_000,
        ..bench.unit.memory().settings.nearest
    };
    bench.unit.memory.settings.nearest = wanted;
    bench.direct(DirectTouch::Tab(DirectTab::Nearest)).unwrap();
    assert_eq!(bench.unit.search(), Some(Search::NearestAirports(wanted)));
    assert_eq!(bench.direct(DirectTouch::Line(0)), REFUSED);
    let around: Vec<_> = (0..FOUND)
        .map(|nth| place(&format!("K{nth}"), "Field"))
        .collect();
    bench.find(&around, None);
    let first = |bench: &Bench| match direct(bench) {
        DirectView::List(DirectList::Nearest([first, ..])) => first.unwrap(),
        view => panic!("{view:?}"),
    };
    assert_eq!(first(&bench), NearestLine::from(around[0]));
    bench.touch(Touch::Drag(99)).unwrap();
    let last = around[FOUND - LINES_IN_VIEW];
    assert_eq!(first(&bench), NearestLine::from(last));
    assert_eq!(bench.touch(Touch::Down), REFUSED);
    bench.direct(DirectTouch::Line(2)).unwrap();
    assert_eq!(chosen(&bench).0, Some(format!("K{}", FOUND - 1)));
}

// Sec. 5.4, fig. 5-8.
#[test]
fn the_direct_course_that_is_flown_stands_on_the_page_and_is_removed() {
    let mut away = plan(&["KA", "KB", "KC"], None);
    away.direct = Some(place("KX", "Aside").waypoint);
    let mut there = plan(&["KA", "KB", "KC"], Some(2));
    if let Some(active) = &mut there.active {
        active.is_direct = true;
    }
    for (flown, ident) in [(away, "KX"), (there, "KC")] {
        let mut bench = opened(flown);
        assert_eq!(chosen(&bench).0, Some(ident.to_owned()));
        let key = LeftKey::RemoveDirect { works: true };
        assert_eq!(bench.view().left.key, Some(key));
        bench.direct(DirectTouch::Remove).unwrap();
        assert_eq!(bench.unit.take_request(), Some(PlanRequest::LeaveDirect));
        assert_eq!(list(&bench).ends, [text("KA"), text("KC")]);
    }
}

// Fig. 5-3: the knob leads to another waypoint.
#[test]
fn a_turn_of_a_knob_opens_the_keypad_and_the_key_leads_back() {
    let mut bench = with_waypoint();
    let words = bench.view().knobs.double;
    assert_eq!(words, ["Edit Wpt", "Psh Activate"]);
    bench.turn(Knob::Large, 1).unwrap();
    assert_eq!(keypad(&bench).entry.text(), Text::EMPTY);
    // Whatever stands on the page is left, and nothing lies under it but what did before.
    bench.press(Key::DirectTo).unwrap();
    assert_eq!(chosen(&bench).0, None);
    bench.touch(Touch::Back).unwrap();
    assert!(bench.is_home());
}

// Sec. 5.8 is not built.
#[test]
fn a_hold_at_the_waypoint_is_not_available() {
    let mut bench = with_waypoint();
    assert_eq!(bench.direct(DirectTouch::Hold), REFUSED);
    assert_eq!(bench.view().notice, Some(Notice::NotAvailable));
    assert_eq!(chosen(&bench).0, Some("KFRG".to_owned()));
}
