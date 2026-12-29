//! The figures beside the points of the plan (190-01004-03 Rev. P, sec. 4.3.6).

use sim3x_lines::Height;

use super::*;

/// The page of the plan of four points with these columns.
fn showing(columns: [PlanColumn; 2]) -> Bench {
    let mut bench = Bench::new();
    bench.unit.memory.settings.plan_columns = columns;
    bench.inputs.plan = Some(plan(&["KA", "KB", "KC", "KD"], Some(1)));
    bench.wait(STEP_S);
    bench.touch(Touch::Home(HomeKey::FlightPlan)).unwrap();
    bench
}

// Fig. 4-55.
#[test]
fn the_list_has_eight_values_in_the_order_of_their_letters() {
    let letters: Vec<_> = PlanColumn::ALL.iter().map(|one| one.letters()).collect();
    assert_eq!(letters.len(), 8);
    assert!(letters.is_sorted());
    for (letters, words) in letters.into_iter().zip(PlanColumn::WORDS) {
        assert_eq!(words.split_once(" - ").unwrap().0, letters);
    }
}

#[test]
fn it_asks_about_the_legs_in_view_only_for_what_their_rows_do_not_tell() {
    for column in PlanColumn::ALL.iter().copied() {
        let is_told = matches!(
            column,
            PlanColumn::Total
                | PlanColumn::Distance
                | PlanColumn::DesiredTrack
                | PlanColumn::PathAngle
        );
        for columns in [
            [column, PlanColumn::Distance],
            [PlanColumn::DesiredTrack, column],
        ] {
            let bench = showing(columns);
            let asked = bench.unit.asks_legs();
            assert_eq!(asked.is_none(), is_told, "{column:?}");
            if let Some(asked) = asked {
                assert_eq!(asked.places, [Some(0), Some(1), Some(2)]);
                assert!(asked.shows(column));
            }
        }
    }
}

#[test]
fn it_asks_about_other_legs_while_the_list_is_moved_and_about_none_on_another_page() {
    let mut bench = showing([PlanColumn::Enroute, PlanColumn::Arrival]);
    let places = |bench: &Bench| bench.unit.asks_legs().unwrap().places;
    bench.touch(Touch::Drag(1)).unwrap();
    assert_eq!(places(&bench), [Some(1), Some(2), Some(3)]);
    // The key for one more point is no leg.
    bench.touch(Touch::Drag(1)).unwrap();
    assert_eq!(places(&bench), [Some(2), Some(3), None]);
    bench.plan(PlanTouch::Menu).unwrap();
    assert_eq!(bench.unit.asks_legs(), None);
}

/// It stands for several legs, whose figures are their own.
#[test]
fn it_asks_nothing_about_the_row_of_an_airway() {
    let mut bench = showing([PlanColumn::Enroute, PlanColumn::Distance]);
    let rows = &mut bench.inputs.plan.as_mut().unwrap().rows;
    rows[1].as_mut().unwrap().kind = RowKind::Airway { legs: 1 };
    bench.wait(STEP_S);
    let asked = bench.unit.asks_legs().unwrap();
    assert_eq!(asked.places, [Some(0), None, Some(2)]);
}

fn chosen(bench: &Bench) -> [PlanColumn; 2] {
    match page(bench) {
        PlanPageView::Columns(columns) => columns,
        page => panic!("{page:?}"),
    }
}

// Fig. 4-53 to 4-55.
#[test]
fn the_crew_chooses_what_stands_beside_the_points() {
    let mut bench = showing(PlanColumn::USUAL);
    let field = |place| PlanTouch::Column(ColumnTouch::Field(place));
    assert_eq!(bench.plan(field(0)), REFUSED);
    bench.plan(PlanTouch::Menu).unwrap();
    bench.plan(PlanTouch::Key(PlanKey::DataFields)).unwrap();
    assert_eq!(
        chosen(&bench),
        [PlanColumn::DesiredTrack, PlanColumn::Distance]
    );
    assert_eq!(bench.plan(field(2)), REFUSED);
    bench.plan(field(1)).unwrap();
    let PageView::Choice(shown) = bench.view().page else {
        panic!("{:?}", bench.view().page);
    };
    let lines = shown
        .lines
        .map(|line| line.map(|(nth, _, holds)| (nth, holds)));
    assert_eq!(
        lines,
        [Some((1, false)), Some((2, true)), Some((3, false)), None]
    );
    assert_eq!(shown.setting.in_view(), 3);
    // The last three of eight are the end of the list.
    for _ in 0..4 {
        bench.touch(Touch::Down).unwrap();
    }
    assert_eq!(bench.touch(Touch::Down), REFUSED);
    assert_eq!(bench.touch(Touch::Choice(8)), REFUSED);
    bench.touch(Touch::Choice(1)).unwrap();
    assert_eq!(
        chosen(&bench),
        [PlanColumn::DesiredTrack, PlanColumn::Total]
    );
    bench.touch(Touch::Back).unwrap();
    bench.touch(Touch::Back).unwrap();
    assert_eq!(
        list_of(&bench),
        [PlanColumn::DesiredTrack, PlanColumn::Total]
    );
    let totals = list(&bench).lines.map(|line| match line {
        Some(PlanLine::Point(point)) => point.values[1],
        line => panic!("{line:?}"),
    });
    let wanted = [None, miles(10.0), miles(20.0)].map(PlanValue::Distance);
    assert_eq!(totals, wanted);
    assert_eq!(
        bench.unit.memory().settings.plan_columns[1],
        PlanColumn::Total
    );
    bench.plan(PlanTouch::Menu).unwrap();
    bench.plan(PlanTouch::Key(PlanKey::DataFields)).unwrap();
    bench.plan(PlanTouch::Column(ColumnTouch::Restore)).unwrap();
    assert_eq!(chosen(&bench), PlanColumn::USUAL);
}

fn list_of(bench: &Bench) -> [PlanColumn; 2] {
    list(bench).columns
}

/// Those beside the points in view.
fn values(bench: &Bench, columns: [PlanColumn; 2]) -> Vec<[PlanValue; 2]> {
    let mut bench = *bench;
    bench.unit.memory.settings.plan_columns = columns;
    let lines = list(&bench).lines.into_iter().flatten();
    lines
        .map(|line| match line {
            PlanLine::Point(line) => line.values,
            line => panic!("{line:?}"),
        })
        .collect()
}

#[test]
fn what_it_was_told_of_a_leg_stands_beside_the_point_at_its_end() {
    let mut bench = showing([PlanColumn::Enroute, PlanColumn::Arrival]);
    let seconds = |seconds: f64| Seconds::new(seconds).ok();
    bench.inputs.satellites.report = Some(PositionReport {
        utc: seconds(3_661.0),
        ..report()
    });
    bench.inputs.variation.deg = Some(15.0);
    let safe = Height::new(4_300.0).ok();
    let altitude = Some(LegAltitude::AtOrAbove(Height::new(3_000.0).unwrap()));
    bench.inputs.legs[2] = Some(LegMore {
        place: 1,
        enroute: seconds(200.0),
        until: seconds(500.0),
        altitude,
        safe,
    });
    bench.wait(STEP_S);
    let [first, second, third] = values(&bench, [PlanColumn::Enroute, PlanColumn::Arrival])[..]
    else {
        panic!("three points are in view");
    };
    let nothing = [PlanValue::Duration(None), PlanValue::Time(None)];
    assert_eq!([first, third], [nothing; 2]);
    assert_eq!(second[0], PlanValue::Duration(seconds(200.0)));
    let PlanValue::Time(Some(arrival)) = second[1] else {
        panic!("{second:?}");
    };
    assert_eq!(arrival.to_string(), "01:09:21 UTC");
    let shown = values(&bench, [PlanColumn::Altitude, PlanColumn::SafeAltitude]);
    assert_eq!(
        shown[0],
        [PlanValue::Altitude(None), PlanValue::Height(None)]
    );
    assert_eq!(
        shown[1],
        [PlanValue::Altitude(altitude), PlanValue::Height(safe)]
    );
    // Sec. 4.3.3.1: nobody has enabled what works it out.
    let shown = values(&bench, [PlanColumn::PathAngle, PlanColumn::DesiredTrack]);
    assert_eq!(shown[1][0], PlanValue::Angle(None));
    assert_ne!(shown[1][1], PlanValue::Angle(None));
}
