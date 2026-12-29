//! The row over the legs of a procedure (190-01004-03 Rev. P, fig. 6-7, 6-14 and 6-22).

use super::*;

/// The way from KTWF by a departure over JACKS, an arrival over BDF and MOTIF and an approach
/// from COLDI, with the leg to the point at `active` flown.
fn with_procedures(active: usize) -> Bench {
    let mut plan = plan(&["KTWF", "JACKS", "BDF", "MOTIF", "COLDI"], Some(active));
    let mut rows: Vec<PlanRow> = plan.rows.into_iter().flatten().collect();
    let begins = [1, 2, 4];
    for (kind, place) in ProcedureKind::ALL.into_iter().zip(begins).rev() {
        let row = PlanRow {
            place,
            ident: Text::EMPTY,
            name: Text::EMPTY,
            kind: RowKind::Procedure(kind),
            fix: None,
            course: None,
            waypoint: None,
            track: None,
            distance: None,
            total: None,
            ..rows[place]
        };
        rows.insert(place, row);
    }
    if let Some(shown) = &mut plan.active {
        shown.line += begins.iter().filter(|begin| **begin <= active).count();
    }
    plan.lines = rows.len();
    let mut rows = rows.into_iter();
    plan.rows = std::array::from_fn(|_| rows.next());
    let loaded = |airport: &str, name: &str| {
        Some(LoadedProcedure {
            airport: text(airport),
            name: text(name),
            level: None,
        })
    };
    let mut bench = Bench::new();
    bench.inputs.plan = Some(plan);
    bench.inputs.procedures = Some(Procedures {
        loaded: [
            loaded("KTWF", "RW25.SNAKO1.JACKS"),
            loaded("KMDW", "BDF.MOTIF3.ALL"),
            loaded("KMDW", "ILS 13C"),
        ],
        ..Procedures::default()
    });
    bench.wait(STEP_S);
    bench.touch(Touch::Home(HomeKey::FlightPlan)).unwrap();
    bench
}

const ROWS: [&str; 9] = [
    "KTWF",
    "Departure RW25.SNAKO1.JACKS",
    "JACKS",
    "Arrival BDF.MOTIF3.ALL",
    "BDF",
    "MOTIF",
    "Approach ILS 13C",
    "COLDI",
    PlanLine::ADD,
];

#[test]
fn a_procedure_stands_over_its_legs_and_opens_its_options() {
    for (kind, line) in ProcedureKind::ALL.into_iter().zip([1, 3, 6]) {
        // The list opens one row before the leg that is flown.
        let mut bench = with_procedures([1, 2, 4][kind as usize]);
        assert_eq!(idents(&bench), ROWS[line..line + 3]);
        bench.plan(PlanTouch::Point(0)).unwrap();
        let PageView::Procedures(ProceduresView::Options(options)) = bench.view().page else {
            panic!("{:?}", bench.view().page);
        };
        assert_eq!(options.kind, kind);
        bench.touch(Touch::Back).unwrap();
        assert_eq!(idents(&bench), ROWS[line..line + 3]);
    }
}

#[test]
fn a_procedure_that_is_taken_out_from_the_plan_leads_back_to_it() {
    let mut bench = with_procedures(2);
    bench.plan(PlanTouch::Point(0)).unwrap();
    let remove = ProcedureTouch::Option(OptionKey::Remove);
    bench.touch(Touch::Procedures(remove)).unwrap();
    assert_eq!(bench.unit.take_request(), None, "it is asked first");
    bench
        .touch(Touch::Procedures(ProcedureTouch::Accept))
        .unwrap();
    let removed = ProcedureRequest::Remove(ProcedureKind::Arrival);
    let request = bench.unit.take_request();
    assert_eq!(request, Some(PlanRequest::Procedure(removed)));
    assert_eq!(idents(&bench).len(), 3);
}

/// Fig. 6-22.
#[test]
fn a_point_of_an_approach_tells_in_its_line_what_it_is_for() {
    let mut bench = with_procedures(4);
    let told = bench.inputs.plan.as_mut().unwrap();
    let last = told.rows.iter_mut().flatten().last().unwrap();
    last.fix = Some(ApproachFix::Final);
    bench.wait(STEP_S);
    let fixes = list(&bench).lines.map(|line| match line {
        Some(PlanLine::Point(point)) => Some((point.ident.as_str().to_owned(), point.fix)),
        _ => None,
    });
    let coldi = Some(("COLDI".to_owned(), Some(ApproachFix::Final)));
    assert_eq!(fixes, [None, coldi, None]);
}

/// Fig. 6-7. A leg that ends with the turn onto the next one has nothing but its heading.
#[test]
fn what_is_flown_stands_in_the_line_of_a_leg_without_a_waypoint() {
    let mut bench = with_procedures(1);
    let told = bench.inputs.plan.as_mut().unwrap();
    let mut rows = told.rows.iter_mut().flatten().skip(2);
    let [climb, turn] = [rows.next().unwrap(), rows.nth(1).unwrap()];
    for (row, is_all) in [(climb, false), (turn, true)] {
        row.kind = RowKind::Leg;
        row.course = Some(LegCourse {
            by: CourseBy::Heading,
            direction: Direction::new(118.0).unwrap(),
            is_all,
        });
    }
    bench.inputs.variation_deg = Some(-10.0);
    bench.wait(STEP_S);
    bench.touch(Touch::Down).unwrap();
    let points = list(&bench).lines.into_iter().flatten();
    let points = points.filter_map(|line| match line {
        PlanLine::Point(point) => Some((point.ident, point.course)),
        _ => None,
    });
    let heading = CourseView {
        by: CourseBy::Heading,
        angle: Some(Angle {
            direction: Direction::new(128.0).unwrap(),
            from: NavAngle::Magnetic,
        }),
    };
    let expected = [(text("JACKS"), Some(heading)), (Text::EMPTY, Some(heading))];
    assert_eq!(points.collect::<Vec<_>>(), expected);
}

/// The mark of the leg that is flown runs from point to point, past the row between them.
#[test]
fn the_leg_into_a_procedure_begins_at_the_point_before_its_row() {
    let mut bench = with_procedures(2);
    assert_eq!(marks(&bench), [None, Some(LegMark::To), None]);
    bench.touch(Touch::Up).unwrap();
    assert_eq!(idents(&bench), ROWS[2..5]);
    let between = [Some(LegMark::From), None, Some(LegMark::To)];
    assert_eq!(marks(&bench), between);
}

#[test]
fn what_is_asked_of_a_leg_of_a_procedure_names_points_and_no_airway() {
    let mut bench = with_procedures(1);
    // The first leg of the arrival, over which that stands.
    bench.touch(Touch::Down).unwrap();
    let nth = idents(&bench).iter().position(|ident| ident == "BDF");
    bench.plan(PlanTouch::Point(nth.unwrap())).unwrap();
    bench.of_point(WaypointKey::Activate).unwrap();
    let asked = QuestionView {
        question: PlanQuestion::Activate(point(2, "BDF")),
        from: Some(text("JACKS")),
        airway: None,
    };
    assert_eq!(question(&bench), asked);
}

/// What is told of the plan can begin with the row of a procedure.
#[test]
fn no_leg_begins_at_the_row_of_a_procedure() {
    let mut bench = with_procedures(2);
    let told = bench.inputs.plan.as_mut().unwrap();
    told.from = 3;
    told.rows.rotate_left(told.from);
    told.rows[told.lines - told.from..].fill(None);
    bench.wait(STEP_S);
    assert_eq!(idents(&bench), ROWS[3..6]);
    bench.plan(PlanTouch::Point(1)).unwrap();
    bench.of_point(WaypointKey::Activate).unwrap();
    assert_eq!(question(&bench).from, None);
}
