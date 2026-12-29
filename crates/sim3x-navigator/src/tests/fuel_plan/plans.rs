//! Along which plan the crew plans: the one that is flown, or one of the catalogue
//! (190-01004-03 Rev. P, sec. 14.4.2 and 14.5.2).

use super::super::plan::catalog::{hold, hold_and_list};
use super::*;

/// What the unit was asked to plan along.
fn asked(bench: &Bench) -> Option<Stretch> {
    bench.unit.stretch()
}

fn leg(place: usize, ident: &str) -> PlanPart {
    PlanPart::Leg(PlanPoint {
        place,
        ident: text(ident),
    })
}

/// The page while the crew plans along a plan, with plans from KA to those `ends` in the catalogue.
fn along(ends: &[&str]) -> Bench {
    let mut bench = planning();
    stretch(&mut bench, StretchTouch::Mode).unwrap();
    hold(&mut bench, ends, None);
    bench
}

/// Opens the list of the plans and touches a line of it.
fn choose(bench: &mut Bench, line: usize) {
    stretch(bench, StretchTouch::Plan).unwrap();
    stretch(bench, StretchTouch::Line(line)).unwrap();
}

/// The plans in view, and which of them is chosen.
fn plans(bench: &Bench) -> (Vec<String>, Option<usize>) {
    let PageView::Utilities(UtilitiesView::Stretch(StretchList::Plans(lines))) = bench.page()
    else {
        panic!("{:?}", bench.page());
    };
    let lines: Vec<PlanChoiceLine> = lines.into_iter().flatten().collect();
    let name = |line: &PlanChoiceLine| match line.plan {
        PlanChoice::Active([from, to]) => format!("{}-{} active", from.as_str(), to.as_str()),
        PlanChoice::Stored(name) => name.as_str().to_owned(),
    };
    (
        lines.iter().map(name).collect(),
        lines.iter().position(|line| line.is_chosen),
    )
}

/// The ends of the legs in view.
fn legs(bench: &Bench) -> Vec<String> {
    let PageView::Utilities(UtilitiesView::Stretch(StretchList::Legs(lines))) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    let name = |line: StretchLine| line.names.map(|name| name.as_str().to_owned()).join("-");
    lines.into_iter().flatten().map(name).collect()
}

/// Fig. 14-23 and 14-34.
#[test]
fn the_plans_of_the_catalogue_stand_behind_the_one_that_is_flown() {
    let mut bench = along(&["KB", "KC", "KD"]);
    let flown = PlanChoice::Active([text("KSLE"), text("KPUC")]);
    assert_eq!(chosen(&bench).plan, Some(flown));
    stretch(&mut bench, StretchTouch::Plan).unwrap();
    let active = "KSLE-KPUC active";
    assert_eq!(
        plans(&bench),
        (
            vec![active.to_owned(), "KA / KB".into(), "KA / KC".into()],
            Some(0)
        )
    );
    bench.touch(Touch::Down).unwrap();
    assert_eq!(plans(&bench).0, ["KA / KB", "KA / KC", "KA / KD"]);
    assert_eq!(bench.touch(Touch::Down), REFUSED);
    assert_eq!(stretch(&mut bench, StretchTouch::Line(3)), REFUSED);
    stretch(&mut bench, StretchTouch::Line(1)).unwrap();
    assert_eq!(
        asked(&bench),
        Some(Stretch::Plan(Some(101), PlanPart::Whole))
    );
    assert_eq!(bench.unit.take_request(), None, "it is not flown for that");
    let ends = ["KB", "KC", "KD"];
    hold_and_list(&mut bench, &ends, 101, &["KA", "KX", "KC"]);
    let stored = PlanChoice::Stored(text("KA / KC"));
    assert_eq!(chosen(&bench).plan, Some(stored));
    stretch(&mut bench, StretchTouch::Plan).unwrap();
    assert_eq!(plans(&bench).1, Some(2));
    stretch(&mut bench, StretchTouch::Line(0)).unwrap();
    assert_eq!(asked(&bench), Some(Stretch::Plan(None, PlanPart::Whole)));
    assert_eq!(chosen(&bench).plan, Some(flown));
}

/// The unit is told so many plans at once.
#[test]
fn a_long_list_asks_for_the_plans_that_it_shows() {
    let ends: Vec<String> = (0..30).map(|nth| format!("K{nth:02}")).collect();
    let ends: Vec<&str> = ends.iter().map(String::as_str).collect();
    let mut bench = along(&ends);
    stretch(&mut bench, StretchTouch::Plan).unwrap();
    for _ in 0..28 {
        bench.touch(Touch::Down).unwrap();
        hold(&mut bench, &ends, None);
        assert_eq!(plans(&bench).0.len(), 3);
    }
    assert_eq!(plans(&bench).0, ["KA / K27", "KA / K28", "KA / K29"]);
    assert_eq!(bench.touch(Touch::Down), REFUSED);
}

/// Step 3 of both sections.
#[test]
fn the_legs_are_those_of_the_chosen_plan() {
    let mut bench = along(&["KB", "KC"]);
    choose(&mut bench, 2);
    assert_eq!(chosen(&bench).has, [true, false], "its legs are not known");
    let idents = ["KA", "KX", "KY", "KZ", "KC"];
    hold_and_list(&mut bench, &["KB", "KC"], 101, &idents);
    assert_eq!((bench.unit.lists(), bench.unit.edits()), (Some(101), None));
    assert_eq!(chosen(&bench).has, [true; 2]);
    stretch(&mut bench, StretchTouch::Leg).unwrap();
    assert_eq!(legs(&bench), ["KA-KC", "KA-KX", "KX-KY"]);
    assert_eq!(bench.unit.airway_rows(), AirwayRows::Unmarked);
    bench.touch(Touch::Down).unwrap();
    bench.touch(Touch::Down).unwrap();
    assert_eq!(bench.touch(Touch::Down), REFUSED);
    stretch(&mut bench, StretchTouch::Line(2)).unwrap();
    let last = Stretch::Plan(Some(101), leg(4, "KC"));
    assert_eq!(asked(&bench), Some(last));
    // The same plan once more leaves the leg, and another is chosen with all of it.
    choose(&mut bench, 2);
    assert_eq!(asked(&bench), Some(last));
    choose(&mut bench, 1);
    let whole = Stretch::Plan(Some(100), PlanPart::Whole);
    assert_eq!(asked(&bench), Some(whole));
}

/// Its rows are asked for where the list of the legs stands.
#[test]
fn a_long_plan_of_the_catalogue_is_told_where_its_list_stands() {
    let idents: Vec<String> = (0..40).map(|nth| format!("P{nth:02}")).collect();
    let idents: Vec<&str> = idents.iter().map(String::as_str).collect();
    let mut bench = along(&["KB"]);
    choose(&mut bench, 1);
    hold_and_list(&mut bench, &["KB"], 100, &idents);
    stretch(&mut bench, StretchTouch::Leg).unwrap();
    for _ in 0..37 {
        bench.touch(Touch::Down).unwrap();
        hold_and_list(&mut bench, &["KB"], 100, &idents);
        assert_eq!(legs(&bench).len(), 3);
    }
    assert_eq!(legs(&bench)[2], "P38-P39");
}

/// The number never comes back, so nothing else takes the place of a plan that was taken out.
#[test]
fn nothing_is_known_of_a_plan_that_has_left_the_catalogue() {
    let mut bench = along(&["KB", "KC"]);
    choose(&mut bench, 2);
    hold_and_list(&mut bench, &["KB", "KC"], 101, &["KA", "KC"]);
    hold_and_list(&mut bench, &["KB"], 101, &[]);
    let shown = chosen(&bench);
    assert_eq!((shown.plan, shown.has), (None, [true, false]));
    assert_eq!(stretch(&mut bench, StretchTouch::Leg), REFUSED);
    stretch(&mut bench, StretchTouch::Plan).unwrap();
    assert_eq!(plans(&bench).1, None);
    stretch(&mut bench, StretchTouch::Line(0)).unwrap();
    assert_eq!(chosen(&bench).has, [true; 2]);
}

#[test]
fn without_a_plan_that_is_flown_the_catalogue_stands_alone() {
    let mut bench = Bench::new();
    bench.inputs.plan = Some(plan(&[], None));
    bench.wait(STEP_S);
    open(&mut bench);
    stretch(&mut bench, StretchTouch::Mode).unwrap();
    assert_eq!(chosen(&bench).has, [false; 2]);
    hold(&mut bench, &["KB", "KC"], None);
    assert_eq!(chosen(&bench).has, [true, false]);
    stretch(&mut bench, StretchTouch::Plan).unwrap();
    assert_eq!(
        plans(&bench),
        (vec!["KA / KB".to_owned(), "KA / KC".into()], None)
    );
    assert_eq!(stretch(&mut bench, StretchTouch::Line(2)), REFUSED);
    stretch(&mut bench, StretchTouch::Line(0)).unwrap();
    let whole = Stretch::Plan(Some(100), PlanPart::Whole);
    assert_eq!(asked(&bench), Some(whole));
}

/// Between two places no plan is needed, and the chosen one is still that afterwards.
#[test]
fn the_catalogue_is_wanted_only_along_a_plan() {
    let mut bench = planning();
    assert!(!bench.unit.looks_at_catalog());
    stretch(&mut bench, StretchTouch::Mode).unwrap();
    assert!(bench.unit.looks_at_catalog());
    hold(&mut bench, &["KB"], None);
    choose(&mut bench, 1);
    assert_eq!(bench.unit.lists(), Some(100));
    stretch(&mut bench, StretchTouch::Mode).unwrap();
    assert!(!bench.unit.looks_at_catalog());
    assert_eq!(bench.unit.lists(), None);
    stretch(&mut bench, StretchTouch::Mode).unwrap();
    assert_eq!(bench.unit.lists(), Some(100));
}
