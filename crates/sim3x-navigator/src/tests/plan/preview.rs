//! The picture of the plan and of an airway (190-01004-03 Rev. P, sec. 4.2.2 and 4.3.9).

use super::*;
use crate::view::PreviewLine;

/// The whole of `asked`, a way over so many points, on a map whose scale is so long.
pub(in crate::tests) fn picture(asked: PreviewAsked, count: usize, miles: f64) -> Preview {
    let point = |nth: usize| PreviewRow {
        ident: text(&format!("P{nth}")),
        kind: RowKind::Waypoint(WaypointKind::Intersection),
        fix: None,
        course: None,
        is_arc: false,
        is_active: nth == 1,
    };
    let mut rows = (asked.from..count).map(point);
    Preview {
        of: asked.of,
        count,
        from: asked.from,
        rows: std::array::from_fn(|_| rows.next()),
        procedures: [None; 3],
        map: PreviewMap {
            range: MapRange::of_at_least(miles),
            marks: [None; PREVIEW_MARKS],
            corners: [None; PREVIEW_CORNERS],
            aircraft: None,
        },
    }
}

fn shown(bench: &Bench) -> PreviewView {
    match page(bench) {
        PlanPageView::Preview(page) => page,
        page => panic!("{page:?}"),
    }
}

fn rows(bench: &Bench) -> Vec<String> {
    let lines = shown(bench).lines.into_iter().flatten();
    lines
        .map(|line| line.row.ident.as_str().to_owned())
        .collect()
}

/// The picture of a plan over `count` points, told on a scale of 40 miles unless the crew has
/// chosen another.
fn of_plan(count: usize) -> Bench {
    let mut bench = planning(plan(&["KA", "KB", "KC"], Some(1)));
    bench.plan(PlanTouch::Menu).unwrap();
    bench.plan(PlanTouch::Key(PlanKey::Preview)).unwrap();
    bench.look(count);
    bench
}

impl Bench {
    fn look(&mut self, count: usize) {
        self.inputs.page = self.unit.preview().map(|asked| {
            let miles = asked.range.map_or(40.0, MapRange::nautical_miles);
            PageAnswer::Preview(picture(asked, count, miles))
        });
        self.wait(STEP_S);
    }

    /// The picture that it was told last.
    fn told_picture(&mut self) -> &mut Preview {
        match &mut self.inputs.page {
            Some(PageAnswer::Preview(told)) => told,
            other => panic!("{other:?}"),
        }
    }

    fn zoom(&mut self, touch: PreviewTouch) -> Result<(), Refused> {
        self.plan(PlanTouch::Preview(touch))
    }
}

// Fig. 4-70.
#[test]
fn the_picture_of_the_plan_is_told_by_whoever_has_it() {
    let mut bench = planning(plan(&["KA", "KB", "KC"], Some(1)));
    assert_eq!(bench.unit.preview(), None);
    bench.plan(PlanTouch::Menu).unwrap();
    bench.plan(PlanTouch::Key(PlanKey::Preview)).unwrap();
    let asked = PreviewAsked {
        of: PreviewOf::Plan,
        range: None,
        from: 0,
    };
    assert_eq!(bench.unit.preview(), Some(asked));
    let nothing = shown(&bench);
    assert!(nothing.map.is_none() && nothing.lines == [None; 8]);
    let dead = Right::Zoom {
        closer: false,
        farther: false,
    };
    assert_eq!(bench.view().right, dead);
    assert_eq!(bench.zoom(PreviewTouch::In), REFUSED);
    bench.look(3);
    assert_eq!(rows(&bench), ["P0", "P1", "P2"]);
    assert_eq!(shown(&bench).map.unwrap().range.as_str(), "40 NM");
    // Not to the menu, from which it was opened (sec. 4.3.9.1).
    assert_eq!(bench.view().left.back, Some(BackKey::Back));
    bench.touch(Touch::Back).unwrap();
    assert_eq!(idents(&bench), ["KA", "KB", "KC"]);
}

#[test]
fn a_plan_of_one_point_has_no_picture() {
    let mut bench = planning(plan(&["KA"], None));
    bench.plan(PlanTouch::Menu).unwrap();
    assert_eq!(bench.plan(PlanTouch::Key(PlanKey::Preview)), REFUSED);
}

// Table 8-2 has the lengths of the scale.
#[test]
fn the_scale_becomes_shorter_and_longer_step_by_step() {
    let mut bench = of_plan(3);
    let mut seen = vec!["40 NM"];
    for _ in MapRange::all().take_while(|range| range.nautical_miles() < 40.0) {
        bench.zoom(PreviewTouch::In).unwrap();
        bench.look(3);
        seen.push(shown(&bench).map.unwrap().range.as_str());
    }
    assert_eq!(seen[1..4], ["25 NM", "15 NM", "10 NM"]);
    assert_eq!(seen.last(), Some(&"250 FT"));
    let ends = |closer, farther| Right::Zoom { closer, farther };
    assert_eq!(bench.view().right, ends(false, true));
    assert_eq!(bench.zoom(PreviewTouch::In), REFUSED);
    for _ in MapRange::all().skip(1) {
        bench.zoom(PreviewTouch::Out).unwrap();
        bench.look(3);
    }
    assert_eq!(shown(&bench).map.unwrap().range.as_str(), "400 NM");
    assert_eq!(bench.view().right, ends(true, false));
    assert_eq!(bench.zoom(PreviewTouch::Out), REFUSED);
}

#[test]
fn the_scale_that_is_needed_is_the_next_longer_one() {
    let needed = |miles| MapRange::of_at_least(miles).as_str();
    assert_eq!(needed(0.0), "250 FT");
    assert_eq!(needed(25.0), "25 NM");
    assert_eq!(needed(25.1), "40 NM");
    assert_eq!(needed(9_000.0), "400 NM");
    let miles: Vec<f64> = MapRange::all().map(MapRange::nautical_miles).collect();
    assert!(miles.is_sorted());
}

/// The keys at the right turn the scale, so a finger moves the list.
#[test]
fn the_points_of_a_long_plan_are_told_as_they_come_into_view() {
    let mut bench = of_plan(40);
    assert_eq!(rows(&bench).len(), 7, "fig. 4-82");
    bench.touch(Touch::Drag(20)).unwrap();
    let from = bench.unit.preview().unwrap().from;
    assert!(from < 20 && from + PREVIEW_ROWS > 26, "{from}");
    bench.look(40);
    let rows = rows(&bench);
    assert_eq!([&rows[0], &rows[6]], ["P20", "P26"]);
}

/// The page with V165 from UBG to OLM.
fn airway() -> Bench {
    let entry = place("UBG", "").waypoint;
    let mut plan = plan(&["KA", "UBG", "KC"], Some(1));
    if let Some(row) = &mut plan.rows[1] {
        row.kind = RowKind::Waypoint(WaypointKind::Vor);
        row.waypoint = Some(entry);
    }
    let mut bench = planning(plan);
    bench.plan(PlanTouch::Point(1)).unwrap();
    bench.offer(AirwayRow::Airway(text("V165")));
    bench.of_point(WaypointKey::LoadAirway).unwrap();
    for row in [
        AirwayRow::Airway(text("V165")),
        AirwayRow::Exit(place("OLM", "")),
    ] {
        bench.offer(row);
        bench.plan(PlanTouch::Airway(AirwayTouch::Row(0))).unwrap();
    }
    bench
}

impl Bench {
    /// The databases have `row` alone in the list that is open.
    fn offer(&mut self, row: AirwayRow) {
        self.inputs.page = self.unit.airway_list().map(|(list, from)| {
            PageAnswer::Airways(Airways {
                list,
                count: 1,
                from,
                rows: std::array::from_fn(|nth| (nth == 0).then_some(row)),
            })
        });
        self.wait(STEP_S);
    }
}

// Fig. 4-26.
#[test]
fn an_airway_is_looked_at_and_loaded_from_its_picture() {
    let mut bench = airway();
    let preview = PlanTouch::Airway(AirwayTouch::Preview);
    bench.plan(preview).unwrap();
    let asked = bench.unit.preview().unwrap();
    let PreviewOf::Airway {
        airway,
        entry,
        exit,
    } = asked.of
    else {
        panic!("{asked:?}");
    };
    let named = [airway.as_str(), entry.ident.as_str(), exit.as_str()];
    assert_eq!(named, ["V165", "UBG", "OLM"]);
    // What was told of the plan is no picture of the airway.
    let of_plan = PreviewAsked {
        of: PreviewOf::Plan,
        ..asked
    };
    bench.inputs.page = Some(PageAnswer::Preview(picture(of_plan, 9, 40.0)));
    bench.wait(STEP_S);
    assert!(shown(&bench).map.is_none() && rows(&bench).is_empty());
    bench.look(9);
    assert_eq!(shown(&bench).of, asked.of);
    assert_eq!(rows(&bench).len(), 8, "fig. 4-26");
    assert_eq!(bench.view().right, Right::LoadAirway);
    assert_eq!(bench.zoom(PreviewTouch::Out), REFUSED);
    assert_eq!(bench.view().left.back, Some(BackKey::Back));
    bench.touch(Touch::Back).unwrap();
    assert!(matches!(page(&bench), PlanPageView::Airway(_)));
    bench.plan(preview).unwrap();
    bench.plan(PlanTouch::Airway(AirwayTouch::Load)).unwrap();
    let request =
        PlanRequest::LoadAirway(AirwayAt::Behind(point(1, "UBG")), text("V165"), text("OLM"));
    assert_eq!(bench.unit.take_request(), Some(request));
    assert_eq!(idents(&bench), ["KA", "UBG", "KC"]);
}

/// Fig. 4-82.
#[test]
fn what_is_flown_stands_in_the_list_with_what_ends_it() {
    let mut bench = of_plan(2);
    let given = bench.told_picture();
    let course = |is_all| LegCourse {
        by: CourseBy::Heading,
        direction: Direction::new(118.0).unwrap(),
        is_all,
    };
    for (row, is_all) in given.rows.iter_mut().flatten().zip([false, true]) {
        row.course = Some(course(is_all));
    }
    bench.inputs.variation.deg = Some(-10.0);
    bench.wait(STEP_S);
    let [Some(first), Some(second), ..] = shown(&bench).lines else {
        panic!("{:?}", shown(&bench).lines);
    };
    let told = |line: PreviewLine| {
        let angle = line.course.unwrap().angle.unwrap();
        (line.row.ident, angle.direction.get())
    };
    assert_eq!(told(first), (text("P0"), 128.0));
    assert_eq!(told(second), (Text::EMPTY, 128.0));
}

/// Fig. 4-82.
#[test]
fn a_procedure_in_the_plan_has_a_row_before_its_points() {
    let mut bench = of_plan(9);
    let departure = LoadedProcedure {
        airport: text("KPDX"),
        name: text("RW10R.LAVAA5.YKM"),
        level: None,
    };
    let preview = bench.told_picture();
    preview.procedures = [Some(departure), None, None];
    let row = preview.rows[1].as_mut().unwrap();
    row.ident = Text::EMPTY;
    row.kind = RowKind::Procedure(ProcedureKind::Departure);
    bench.wait(STEP_S);
    let lines = shown(&bench)
        .lines
        .map(|line| line.and_then(|line| line.procedure));
    assert_eq!(lines[..3], [None, Some(departure), None]);
}
