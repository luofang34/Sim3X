//! The figures beside the points of the plan (190-01004-03 Rev. P, sec. 4.3.6).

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
