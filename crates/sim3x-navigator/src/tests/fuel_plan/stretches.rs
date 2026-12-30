//! What the crew plans its fuel for: a way between two places, or a part of the plan.

use super::*;

/// The one that the unit wants to know of.
fn asked(bench: &Bench) -> Option<Stretch> {
    bench.unit.stretch()
}

fn leg(place: usize, ident: &str) -> PlanPart {
    PlanPart::Leg(PlanPoint {
        place,
        ident: text(ident),
    })
}

/// Tells what is known of the stretch, with the parts of the plan beside it.
fn tell(bench: &mut Bench, beside: [Option<PlanPart>; 2]) {
    answer(bench, [Some(10.0), Some(20.0)]);
    let facts = bench.inputs.plan.as_mut().unwrap().stretch.as_mut();
    facts.unwrap().beside = beside;
    bench.wait(STEP_S);
}

fn lines(bench: &Bench) -> Vec<(String, bool, bool)> {
    let PageView::Utilities(UtilitiesView::Stretch(StretchList::Legs(lines))) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    let words = |line: StretchLine| {
        let [from, to] = line.names;
        (
            format!("{}-{}", from.as_str(), to.as_str()),
            line.is_whole,
            line.is_chosen,
        )
    };
    lines.into_iter().flatten().map(words).collect()
}

/// Sec. 14.5.1. Until the crew chooses, the ends are those of the leg that is flown.
#[test]
fn a_way_between_two_places_begins_with_the_leg_that_is_flown() {
    let mut bench = planning();
    let between = Stretch::Between([StretchEnd::Leg; 2]);
    assert_eq!(asked(&bench), Some(between));
    assert_eq!(chosen(&bench).names, [Text::EMPTY; 2], "nothing is known");
    answer(&mut bench, [Some(10.0); 2]);
    assert_eq!(chosen(&bench).names, [text("KBKE"), text("KPUC")]);
    assert!(!chosen(&bench).is_whole);

    stretch(&mut bench, StretchTouch::End(StretchSide::To)).unwrap();
    let field = place("KRNO", "Reno");
    bench.look_up("KRNO", &[field], None);
    let looks_for = Search::Called {
        ident: text("KRNO"),
        around: Around::Aircraft,
        kind: None,
    };
    assert_eq!(bench.unit.search(), Some(looks_for));
    bench.touch(Touch::Enter).unwrap();
    let to = StretchEnd::Waypoint(field.waypoint);
    assert_eq!(asked(&bench), Some(Stretch::Between([StretchEnd::Leg, to])));
    // The answer to the other question is none to this, but the crew sees what it has chosen.
    assert_eq!(chosen(&bench).names, [Text::EMPTY, text("KRNO")]);
    assert_eq!(bench.unit.take_request(), None, "the plan stays as it is");
    // Nor does an answer with others in their places hide it.
    answer(&mut bench, [Some(10.0); 2]);
    assert_eq!(chosen(&bench).names, [text("KBKE"), text("KRNO")]);

    stretch(&mut bench, StretchTouch::End(StretchSide::From)).unwrap();
    let field = place("KSMF", "Sacramento");
    bench.look_up("KSMF", &[field], None);
    bench.touch(Touch::Enter).unwrap();
    let from = StretchEnd::Waypoint(field.waypoint);
    assert_eq!(asked(&bench), Some(Stretch::Between([from, to])));
    assert_eq!(chosen(&bench).names, [text("KSMF"), text("KRNO")]);
}

/// Of several that are called alike the crew chooses one, and is on the page again.
#[test]
fn an_end_can_be_one_of_several() {
    let mut bench = planning();
    stretch(&mut bench, StretchTouch::End(StretchSide::From)).unwrap();
    let alike = [place("ABC", "Here"), place("ABC", "There")];
    bench.look_up("ABC", &alike, None);
    bench.touch(Touch::Enter).unwrap();
    let found = Touch::Plan(PlanTouch::Found(1));
    bench.touch(found).unwrap();
    assert_eq!(chosen(&bench).names[0], text("ABC"));
    bench.touch(Touch::Back).unwrap();
    assert_eq!(asked(&bench), None, "no page is open that needs it");
}

// Sec. 14.5.1, step 3.
#[test]
fn it_begins_at_the_aircraft_while_the_crew_wants_that() {
    let mut bench = planning();
    stretch(&mut bench, StretchTouch::Here).unwrap();
    let here = Stretch::Between([StretchEnd::Aircraft, StretchEnd::Leg]);
    assert_eq!(asked(&bench), Some(here));
    let from = StretchTouch::End(StretchSide::From);
    assert_eq!(stretch(&mut bench, from), REFUSED);
    answer(&mut bench, [Some(10.0); 2]);
    let shown = chosen(&bench);
    assert!(shown.begins_here);
    assert_eq!(shown.names, [Text::EMPTY, text("KPUC")]);
    let written = shown.here.unwrap().map(|angle| angle.to_string());
    assert!(written[0].starts_with('N') && written[1].starts_with('W'));
    // The unit goes by its own position.
    enter(&mut bench, FuelNumber::Flow, "10").unwrap();
    enter(&mut bench, FuelNumber::GroundSpeed, "100").unwrap();
    work(&mut bench, UtilityTouch::Compute).unwrap();
    assert!(near(results(&bench).required, 1.0, 1e-9));
    bench.inputs.satellites = Satellites::NONE;
    bench.wait(STEP_S);
    assert_eq!(results(&bench).required, None);
    assert_eq!(results(&bench).stretch.unwrap().here, None);
    work(&mut bench, UtilityTouch::Compute).unwrap();
    stretch(&mut bench, StretchTouch::Here).unwrap();
    let between = Stretch::Between([StretchEnd::Leg; 2]);
    assert_eq!(asked(&bench), Some(between));
}

/// Sec. 14.5.2, and 190-02327-03 Rev. H, "Fuel Planning", for how it begins.
#[test]
fn along_the_plan_it_begins_with_all_of_it() {
    let mut bench = planning();
    stretch(&mut bench, StretchTouch::Mode).unwrap();
    assert_eq!(asked(&bench), Some(Stretch::Plan(None, PlanPart::Whole)));
    answer(&mut bench, [Some(30.0); 2]);
    let shown = chosen(&bench);
    assert!(shown.is_whole);
    assert_eq!((shown.mode, shown.has), (StretchMode::Plan, [true; 2]));
    for touch in [
        StretchTouch::Here,
        StretchTouch::End(StretchSide::To),
        StretchTouch::Before,
        StretchTouch::Line(0),
    ] {
        assert_eq!(stretch(&mut bench, touch), REFUSED, "{touch:?}");
    }
    stretch(&mut bench, StretchTouch::Plan).unwrap();
    let active = PlanChoiceLine {
        plan: PlanChoice::Active([text("KSLE"), text("KPUC")]),
        is_chosen: true,
    };
    let list = StretchList::Plans([Some(active), None, None]);
    let shown = PageView::Utilities(UtilitiesView::Stretch(list));
    assert_eq!(bench.page(), shown);
    let nowhere = ScrollKeys {
        first: 0,
        in_view: 3,
        rows: 1,
    };
    assert_eq!(bench.view().right, Right::Scroll(nowhere));
    assert_eq!(stretch(&mut bench, StretchTouch::Line(1)), REFUSED);
    stretch(&mut bench, StretchTouch::Line(0)).unwrap();
    assert!(chosen(&bench).is_whole);
    stretch(&mut bench, StretchTouch::Mode).unwrap();
    assert_eq!(chosen(&bench).mode, StretchMode::Points);
}

// Fig. 14-35
#[test]
fn a_leg_is_chosen_from_the_list() {
    let mut bench = planning();
    stretch(&mut bench, StretchTouch::Mode).unwrap();
    answer(&mut bench, [Some(30.0); 2]);
    stretch(&mut bench, StretchTouch::Leg).unwrap();
    let line = |names: &str, is_whole, is_chosen| (names.to_owned(), is_whole, is_chosen);
    let begins = [
        line("KSLE-KPUC", true, true),
        line("KSLE-KBKE", false, false),
        line("KBKE-KTWF", false, false),
    ];
    assert_eq!(lines(&bench), begins);
    bench.touch(Touch::Down).unwrap();
    assert_eq!(lines(&bench)[2], line("KTWF-KPUC", false, false));
    assert_eq!(bench.touch(Touch::Down), REFUSED);
    // The one behind those in view is not under a finger.
    bench.touch(Touch::Up).unwrap();
    assert_eq!(stretch(&mut bench, StretchTouch::Line(3)), REFUSED);
    bench.touch(Touch::Down).unwrap();
    stretch(&mut bench, StretchTouch::Line(1)).unwrap();
    assert_eq!(asked(&bench), Some(Stretch::Plan(None, leg(2, "KTWF"))));
    answer(&mut bench, [Some(10.0), Some(20.0)]);
    assert!(!chosen(&bench).is_whole);
    stretch(&mut bench, StretchTouch::Leg).unwrap();
    let is_chosen = lines(&bench).into_iter().map(|(.., is_chosen)| is_chosen);
    assert_eq!(is_chosen.collect::<Vec<_>>(), [false, false, true]);
}

/// The unit is told only a part of a long plan: that round the legs in view.
#[test]
fn the_list_of_legs_asks_for_the_rows_it_shows() {
    let mut long = plan(&["KA"; PLAN_ROWS], Some(1));
    [long.count, long.lines] = [60; 2];
    let mut bench = Bench::new();
    bench.inputs.plan = Some(long);
    bench.wait(STEP_S);
    open(&mut bench);
    stretch(&mut bench, StretchTouch::Mode).unwrap();
    stretch(&mut bench, StretchTouch::Leg).unwrap();
    assert_eq!(bench.unit.plan_from(), 0);
    bench.touch(Touch::Drag(30)).unwrap();
    let from = bench.unit.plan_from();
    assert!((20..=30).contains(&from), "{from}");
}

/// The list is asked for without the rows that name a procedure. One that is still there is no leg.
#[test]
fn a_row_that_names_a_procedure_is_no_leg() {
    let mut bench = planning();
    let plan = bench.inputs.plan.as_mut().unwrap();
    plan.rows[2..5].rotate_right(1);
    plan.rows[2] = Some(PlanRow {
        kind: RowKind::Procedure(ProcedureKind::Approach),
        ..plan.rows[3].unwrap()
    });
    plan.lines = 5;
    bench.wait(STEP_S);
    stretch(&mut bench, StretchTouch::Mode).unwrap();
    stretch(&mut bench, StretchTouch::Leg).unwrap();
    assert_eq!(bench.unit.airway_rows(), AirwayRows::Unmarked);
    assert_eq!(lines(&bench).len(), 2);
    assert_eq!(stretch(&mut bench, StretchTouch::Line(2)), REFUSED);
    bench.touch(Touch::Down).unwrap();
    stretch(&mut bench, StretchTouch::Line(2)).unwrap();
    assert_eq!(asked(&bench), Some(Stretch::Plan(None, leg(2, "KTWF"))));
}

/// A leg that was moved is the chosen one at its new place.
#[test]
fn the_chosen_leg_is_the_one_that_the_answer_names() {
    let mut bench = planning();
    stretch(&mut bench, StretchTouch::Mode).unwrap();
    stretch(&mut bench, StretchTouch::Leg).unwrap();
    stretch(&mut bench, StretchTouch::Line(2)).unwrap();
    answer(&mut bench, [Some(10.0); 2]);
    let facts = bench.inputs.plan.as_mut().unwrap().stretch.as_mut();
    facts.unwrap().part = Some(leg(1, "KBKE"));
    bench.wait(STEP_S);
    stretch(&mut bench, StretchTouch::Leg).unwrap();
    let is_chosen = lines(&bench).into_iter().map(|(.., is_chosen)| is_chosen);
    assert_eq!(is_chosen.collect::<Vec<_>>(), [false, true, false]);
}

// Sec. 14.5.2, step 8, with fig. 14-25 and 14-26.
#[test]
fn two_keys_lead_along_the_plan() {
    let mut bench = planning();
    stretch(&mut bench, StretchTouch::Mode).unwrap();
    let [first, second] = [leg(1, "KBKE"), leg(2, "KTWF")];
    tell(&mut bench, [None, Some(first)]);
    assert_eq!(stretch(&mut bench, StretchTouch::Behind), REFUSED);
    work(&mut bench, UtilityTouch::Compute).unwrap();
    assert_eq!(results(&bench).stretch.unwrap().leads, [false, true]);
    assert_eq!(stretch(&mut bench, StretchTouch::Before), REFUSED);
    assert_eq!(stretch(&mut bench, StretchTouch::Mode), REFUSED);
    stretch(&mut bench, StretchTouch::Behind).unwrap();
    assert_eq!(asked(&bench), Some(Stretch::Plan(None, first)));
    // Until something is known of it no key leads on.
    assert_eq!(results(&bench).stretch.unwrap().leads, [false; 2]);
    tell(&mut bench, [Some(PlanPart::Whole), Some(second)]);
    stretch(&mut bench, StretchTouch::Behind).unwrap();
    assert_eq!(asked(&bench), Some(Stretch::Plan(None, second)));
    tell(&mut bench, [Some(first), None]);
    stretch(&mut bench, StretchTouch::Before).unwrap();
    assert_eq!(asked(&bench), Some(Stretch::Plan(None, first)));
    work(&mut bench, UtilityTouch::Compute).unwrap();
    assert_eq!(asked(&bench), Some(Stretch::Plan(None, first)));
}

#[test]
fn without_a_plan_there_is_none_to_choose() {
    for (idents, has) in [(&[][..], [false; 2]), (&["KSLE"][..], [true, false])] {
        let mut bench = Bench::new();
        bench.inputs.plan = Some(plan(idents, None));
        bench.wait(STEP_S);
        open(&mut bench);
        stretch(&mut bench, StretchTouch::Mode).unwrap();
        assert_eq!(chosen(&bench).has, has);
        let [plans, legs] = has;
        assert_eq!(stretch(&mut bench, StretchTouch::Leg).is_ok(), legs);
        assert_eq!(stretch(&mut bench, StretchTouch::Plan).is_ok(), plans);
    }
}
