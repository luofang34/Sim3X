//! Airways in the plan (190-01004-03 Rev. P, sec. 4.2.2).

use super::*;

/// The way from KA over the fixes FB and FC of the airway V1 to KD, with the leg to the point at
/// `active` flown. The row of the airway stands before its points, or without them.
fn over_v1(how: AirwayRows, active: usize) -> Plan {
    let mut plan = plan(&["KA", "FB", "FC", "KD"], Some(active));
    let mut legs: Vec<PlanRow> = plan.rows.into_iter().flatten().collect();
    for leg in &mut legs[1..3] {
        leg.is_under_head = true;
        leg.kind = RowKind::Waypoint(WaypointKind::Intersection);
    }
    let airway = PlanRow {
        place: 1,
        ident: text("FC"),
        name: text("V1"),
        kind: RowKind::Airway { legs: 2 },
        fix: None,
        course: None,
        waypoint: legs[0].waypoint,
        is_under_head: false,
        track: None,
        distance: None,
        total: None,
        is_beside: false,
    };
    let lines = match how {
        AirwayRows::Unmarked => legs,
        AirwayRows::Whole => vec![legs[0], airway, legs[1], legs[2], legs[3]],
        AirwayRows::Collapsed => vec![legs[0], airway, legs[3]],
    };
    let is_it = |row: &PlanRow| row.place == active && !matches!(row.kind, RowKind::Airway { .. });
    if let Some(active) = &mut plan.active {
        active.line = lines.iter().position(is_it).unwrap_or(1);
    }
    plan.lines = lines.len();
    let mut lines = lines.into_iter();
    plan.rows = std::array::from_fn(|_| lines.next());
    plan
}

/// A row for each of `names`: airways, or points at which one is left.
fn answer(bench: &mut Bench, names: &[&str]) {
    bench.inputs.page = bench.unit.airway_list().map(|(list, from)| {
        let mut rows = names.iter().skip(from).map(|name| match list {
            AirwayList::Over(_) => AirwayRow::Airway(text(name)),
            AirwayList::Exits(..) => AirwayRow::Exit(place(name, "")),
        });
        PageAnswer::Airways(Airways {
            list,
            count: names.len(),
            from,
            rows: std::array::from_fn(|_| rows.next()),
        })
    });
    bench.wait(STEP_S);
}

/// The options of UBG, a range on the way from KA to KC.
fn options() -> Bench {
    let mut plan = plan(&["KA", "UBG", "KC"], Some(1));
    let vor = Waypoint {
        kind: WaypointKind::Vor,
        ..place("UBG", "").waypoint
    };
    if let Some(row) = &mut plan.rows[1] {
        row.kind = RowKind::Waypoint(vor.kind);
        row.waypoint = Some(vor);
    }
    let mut bench = planning(plan);
    bench.plan(PlanTouch::Point(1)).unwrap();
    assert_eq!(bench.unit.airway_list(), Some((AirwayList::Over(vor), 0)));
    bench
}

fn airway(bench: &Bench) -> AirwayView {
    match page(bench) {
        PlanPageView::Airway(page) => page,
        page => panic!("{page:?}"),
    }
}

/// The title of the list that is shown, and its rows.
fn listed(bench: &Bench) -> (&'static str, Vec<String>) {
    let PlanPageView::AirwayList(list) = page(bench) else {
        panic!("{:?}", page(bench));
    };
    let name = |row: AirwayRow| match row {
        AirwayRow::Airway(name) => name.as_str().to_owned(),
        AirwayRow::Exit(place) => place.waypoint.ident.as_str().to_owned(),
    };
    let rows = list.lines.into_iter().flatten().map(name);
    (list.title(), rows.collect())
}

fn list_of(title: &'static str, rows: &[&str]) -> (&'static str, Vec<String>) {
    (title, rows.iter().map(|&row| row.to_owned()).collect())
}

fn loads(at: AirwayAt, airway: &str, exit: &str) -> Option<PlanRequest> {
    Some(PlanRequest::LoadAirway(at, text(airway), text(exit)))
}

const LOAD: AirwayTouch = AirwayTouch::Load;
const AIRWAY: AirwayTouch = AirwayTouch::Choose(AirwayChoice::Airway);
const EXIT: AirwayTouch = AirwayTouch::Choose(AirwayChoice::Exit);

impl Bench {
    fn airway(&mut self, touch: AirwayTouch) -> Result<(), Refused> {
        self.plan(PlanTouch::Airway(touch))
    }
}

// Fig. 4-22 to 4-25.
#[test]
fn an_airway_is_chosen_and_then_where_it_is_left() {
    let mut bench = options();
    // Nobody knows yet whether an airway leads there.
    assert_eq!(bench.of_point(WaypointKey::LoadAirway), REFUSED);
    answer(&mut bench, &["V165", "V182", "V287", "V448"]);
    bench.of_point(WaypointKey::LoadAirway).unwrap();
    let airways = list_of("Select Airway", &["V165", "V182", "V287"]);
    assert_eq!(listed(&bench), airways);
    assert_eq!(bench.view().left.back, Some(BackKey::Back));
    bench.airway(AirwayTouch::Row(0)).unwrap();
    // What was asked before is no answer to this.
    assert_eq!(listed(&bench), list_of("Select Exit", &[]));
    assert_eq!(bench.airway(AirwayTouch::Row(0)), REFUSED);
    answer(&mut bench, &["OCN", "OLM", "PITER"]);
    assert_eq!(
        listed(&bench),
        list_of("Select Exit", &["OCN", "OLM", "PITER"])
    );
    bench.airway(AirwayTouch::Row(1)).unwrap();
    let shown = AirwayView {
        entry: text("UBG"),
        airway: Some(text("V165")),
        exit: Some(text("OLM")),
    };
    assert_eq!(airway(&bench), shown);
    assert_eq!(bench.view().left.back, Some(BackKey::Cancel));
    assert_eq!(bench.unit.take_request(), None, "before it is loaded");
    bench.airway(LOAD).unwrap();
    let behind = AirwayAt::Behind(point(1, "UBG"));
    assert_eq!(bench.unit.take_request(), loads(behind, "V165", "OLM"));
    assert_eq!(idents(&bench), ["KA", "UBG", "KC"]);
}

#[test]
fn without_an_airway_over_the_waypoint_none_is_loaded() {
    let mut bench = options();
    answer(&mut bench, &[]);
    assert_eq!(bench.of_point(WaypointKey::LoadAirway), REFUSED);
    // Airways do not lead over airports, which nobody asks about then.
    bench.touch(Touch::Back).unwrap();
    bench.plan(PlanTouch::Point(0)).unwrap();
    assert_eq!(bench.unit.airway_list(), None);
}

#[test]
fn nothing_is_loaded_before_all_is_chosen() {
    let mut bench = options();
    answer(&mut bench, &["V165", "V182"]);
    bench.of_point(WaypointKey::LoadAirway).unwrap();
    bench.touch(Touch::Back).unwrap();
    let shown = airway(&bench);
    assert_eq!([shown.airway.is_some(), shown.exit.is_some()], [false; 2]);
    for touch in [LOAD, EXIT] {
        assert_eq!(bench.airway(touch), REFUSED);
    }
    bench.airway(AIRWAY).unwrap();
    answer(&mut bench, &["V165", "V182"]);
    bench.airway(AirwayTouch::Row(1)).unwrap();
    bench.touch(Touch::Back).unwrap();
    assert_eq!(airway(&bench).airway, Some(text("V182")));
    assert_eq!(bench.airway(LOAD), REFUSED);
    bench.airway(EXIT).unwrap();
    answer(&mut bench, &["LAPEL"]);
    bench.airway(AirwayTouch::Row(0)).unwrap();
    // The other airway is not left where the first was, but the same one is.
    bench.airway(AIRWAY).unwrap();
    answer(&mut bench, &["V165", "V182"]);
    bench.airway(AirwayTouch::Row(1)).unwrap();
    assert_eq!(airway(&bench).exit, Some(text("LAPEL")));
    bench.airway(AIRWAY).unwrap();
    answer(&mut bench, &["V165", "V182"]);
    bench.airway(AirwayTouch::Row(0)).unwrap();
    bench.touch(Touch::Back).unwrap();
    assert_eq!(airway(&bench).exit, None);
    bench.touch(Touch::Back).unwrap();
    assert!(matches!(page(&bench), PlanPageView::Options(_)));
    assert_eq!(bench.unit.take_request(), None);
}

#[test]
fn a_long_list_is_told_round_what_is_in_view() {
    let names: Vec<String> = (0..40).map(|nth| format!("P{nth}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut bench = options();
    answer(&mut bench, &names);
    bench.of_point(WaypointKey::LoadAirway).unwrap();
    assert_eq!(bench.touch(Touch::Up), REFUSED);
    for _ in 0..20 {
        bench.touch(Touch::Down).unwrap();
        answer(&mut bench, &names);
    }
    assert_eq!(listed(&bench).1, ["P20", "P21", "P22"]);
    let (_, from) = bench.unit.airway_list().unwrap();
    assert!(from < 20 && from + AIRWAY_ROWS > 23, "{from}");
    bench.touch(Touch::Drag(100)).unwrap();
    answer(&mut bench, &names);
    assert_eq!(listed(&bench).1, ["P37", "P38", "P39"]);
    assert_eq!(bench.touch(Touch::Down), REFUSED);
    assert_eq!(bench.airway(AirwayTouch::Row(3)), REFUSED);
    bench.airway(AirwayTouch::Row(2)).unwrap();
    let Some((AirwayList::Exits(name, _), 0)) = bench.unit.airway_list() else {
        panic!("{:?}", bench.unit.airway_list());
    };
    assert_eq!(name.as_str(), "P39");
}

// Fig. 4-27.
#[test]
fn an_airway_stands_before_its_points_in_the_list() {
    let mut bench = planning(over_v1(AirwayRows::Whole, 1));
    assert_eq!(bench.unit.airway_rows(), AirwayRows::Whole);
    // The leg that is flown leads to its first point, from the one over its row.
    assert_eq!(idents(&bench), ["V1.FC", "FB", "FC"]);
    assert_eq!(marks(&bench), [None, Some(LegMark::To), None]);
    bench.touch(Touch::Up).unwrap();
    assert_eq!(idents(&bench), ["KA", "V1.FC", "FB"]);
    assert_eq!(
        marks(&bench),
        [Some(LegMark::From), None, Some(LegMark::To)]
    );
    let branches = |bench: &Bench| {
        list(bench).lines.map(|line| match line {
            Some(PlanLine::Point(line)) => line.branch,
            _ => None,
        })
    };
    // FC, to which it goes on, is no longer in view.
    assert_eq!(branches(&bench), [None, None, Some(Branch::GoesOn)]);
    for _ in 0..3 {
        bench.touch(Touch::Down).unwrap();
    }
    assert_eq!(idents(&bench), ["FC", "KD", "Add Waypoint"]);
    assert_eq!(branches(&bench), [Some(Branch::Ends), None, None]);
    // A row is a point by its place in the plan and not in the list.
    bench.plan(PlanTouch::Point(1)).unwrap();
    bench.of_point(WaypointKey::Activate).unwrap();
    let asked = question(&bench);
    assert_eq!(asked.question, PlanQuestion::Activate(point(3, "KD")));
    assert_eq!(asked.from, Some(text("FC")));
}

// Fig. 4-28.
#[test]
fn only_the_airways_are_shown_and_then_their_points_again() {
    let mut bench = planning(over_v1(AirwayRows::Whole, 2));
    bench.touch(Touch::Drag(-9)).unwrap();
    bench.plan(PlanTouch::Point(1)).unwrap();
    let is_collapsed = |bench: &Bench| match page(bench) {
        PlanPageView::AirwayOptions(options) => options.is_collapsed,
        page => panic!("{page:?}"),
    };
    assert!(!is_collapsed(&bench));
    let collapse = AirwayTouch::Option(AirwayKey::Collapse);
    bench.airway(collapse).unwrap();
    assert!(is_collapsed(&bench));
    assert_eq!(bench.unit.airway_rows(), AirwayRows::Collapsed);
    bench.inputs.plan = Some(over_v1(AirwayRows::Collapsed, 2));
    bench.touch(Touch::Back).unwrap();
    bench.wait(STEP_S);
    assert_eq!(idents(&bench), ["KA", "V1.FC", "KD"]);
    assert_eq!(marks(&bench), [None, Some(LegMark::To), None]);
    // Behind it the leg begins where it is left.
    bench.inputs.plan = Some(over_v1(AirwayRows::Collapsed, 3));
    bench.wait(STEP_S);
    assert_eq!(
        marks(&bench),
        [None, Some(LegMark::From), Some(LegMark::To)]
    );
    bench.plan(PlanTouch::Point(2)).unwrap();
    bench.of_point(WaypointKey::Activate).unwrap();
    assert_eq!(question(&bench).from, Some(text("FC")));
    bench.touch(Touch::Back).unwrap();
    bench.plan(PlanTouch::Point(1)).unwrap();
    bench.airway(collapse).unwrap();
    assert_eq!(bench.unit.airway_rows(), AirwayRows::Whole);
}

/// The options of V1 in the plan.
fn of_v1() -> Bench {
    let mut bench = planning(over_v1(AirwayRows::Whole, 1));
    bench.plan(PlanTouch::Point(0)).unwrap();
    bench
}

#[test]
fn an_airway_is_taken_out_after_a_question() {
    let mut bench = of_v1();
    // Another stands before it.
    if let Some(plan) = &mut bench.inputs.plan {
        let mut other = plan.rows[1].unwrap();
        (other.place, other.name) = (0, text("V9"));
        plan.rows[..PLAN_ROWS].rotate_right(1);
        plan.rows[0] = Some(other);
        plan.lines += 1;
        if let Some(active) = &mut plan.active {
            active.line += 1;
        }
    }
    bench.wait(0.1);
    bench
        .airway(AirwayTouch::Option(AirwayKey::Remove))
        .unwrap();
    let removes = PlanQuestion::RemoveAirway(point(1, "FC"));
    assert_eq!(question(&bench).question, removes);
    assert_eq!(question(&bench).words(), "Remove Airway?");
    assert_eq!(question(&bench).airway, Some(text("V1")));
    bench.plan(PlanTouch::Accept).unwrap();
    let request = PlanRequest::RemoveAirway(point(1, "FC"));
    assert_eq!(bench.unit.take_request(), Some(request));
}

#[test]
fn another_airway_takes_its_place() {
    let select = AirwayTouch::Option(AirwayKey::Select);
    let mut bench = of_v1();
    assert_eq!(
        bench.airway(select),
        REFUSED,
        "before the databases tell one"
    );
    answer(&mut bench, &["V1", "V2"]);
    bench.airway(select).unwrap();
    assert_eq!(listed(&bench), list_of("Select Airway", &["V1", "V2"]));
    bench.airway(AirwayTouch::Row(0)).unwrap();
    let shown = AirwayView {
        entry: text("KA"),
        airway: Some(text("V1")),
        exit: Some(text("FC")),
    };
    assert_eq!(airway(&bench), shown);
    bench.airway(EXIT).unwrap();
    answer(&mut bench, &["FB", "FC"]);
    bench.airway(AirwayTouch::Row(0)).unwrap();
    bench.airway(LOAD).unwrap();
    let instead = AirwayAt::Instead(point(1, "FC"));
    assert_eq!(bench.unit.take_request(), loads(instead, "V1", "FB"));
}

/// Without the point where it was joined nobody can join another there.
#[test]
fn an_airway_that_begins_the_plan_has_none_in_its_place() {
    let mut plan = over_v1(AirwayRows::Whole, 1);
    if let Some(row) = &mut plan.rows[1] {
        row.waypoint = None;
    }
    let mut bench = planning(plan);
    bench.plan(PlanTouch::Point(0)).unwrap();
    assert_eq!(bench.unit.airway_list(), None);
    let select = AirwayTouch::Option(AirwayKey::Select);
    assert_eq!(bench.airway(select), REFUSED);
}

// Sec. 5.2.
#[test]
fn the_page_for_a_direct_course_has_the_points_only() {
    let mut bench = planning(over_v1(AirwayRows::Whole, 1));
    bench.press(Key::DirectTo).unwrap();
    bench
        .plan(PlanTouch::Direct(DirectTouch::Tab(DirectTab::Plan)))
        .unwrap();
    assert_eq!(bench.unit.airway_rows(), AirwayRows::Unmarked);
    // Until the unit is told so the row of the airway is no point.
    let line = |nth| PlanTouch::Direct(DirectTouch::Line(nth));
    let PlanPageView::Direct(DirectView::List(DirectList::Plan(lines))) = page(&bench) else {
        panic!("{:?}", page(&bench));
    };
    assert_eq!(lines[0], None);
    assert_eq!(bench.plan(line(0)), REFUSED);
    bench.inputs.plan = Some(over_v1(AirwayRows::Unmarked, 1));
    bench.wait(STEP_S);
    bench.plan(line(0)).unwrap();
    let PlanPageView::Direct(DirectView::Waypoint { chosen, .. }) = page(&bench) else {
        panic!("{:?}", page(&bench));
    };
    assert_eq!(chosen.unwrap().ident, text("FB"));
}
