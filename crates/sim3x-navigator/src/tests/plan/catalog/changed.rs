//! What the crew changes in one of them (sec. 4.3.7 and 4.3.7.4).

use sim3x_lines::Height;

use super::super::info::{airport, facts, waypoint};
use super::*;

/// The catalogue with a plan to KB and one to KC, and the list of the one with this `number`,
/// which has these `idents`.
fn told(bench: &mut Bench, number: u32, idents: &[&str]) {
    hold(bench, &["KB", "KC"], None);
    let changed = StoredRoute {
        number,
        plan: Plan {
            from: bench.unit.stored_from(),
            ..plan(idents, None)
        },
    };
    let catalog = bench.inputs.catalog.as_mut().unwrap();
    catalog.changed = Some(changed);
    bench.wait(STEP_S);
}

/// The page of the plan to KC, which begins at KA and leads over KX.
fn changing() -> Bench {
    let mut bench = catalog(&["KB", "KC"]);
    bench.route(1, RouteKey::Edit).unwrap();
    told(&mut bench, 101, &["KA", "KX", "KC"]);
    bench
}

/// What was asked, and of which plan.
fn asked(bench: &mut Bench) -> (Option<PlanRequest>, Option<u32>) {
    let request = bench.unit.take_request();
    (request, bench.unit.request_for())
}

#[test]
fn a_stored_plan_is_changed_on_the_page_of_the_plan() {
    let mut bench = changing();
    assert_eq!(bench.unit.edits(), Some(101));
    assert_eq!(idents(&bench), ["KA", "KX", "KC"]);
    assert_eq!(
        bench.view().left.key,
        None,
        "no menu: those keys are for the active one"
    );
    assert_eq!(bench.plan(PlanTouch::Menu), REFUSED);
    bench.plan(PlanTouch::Point(1)).unwrap();
    let PlanPageView::Options(options) = page(&bench) else {
        panic!("{:?}", page(&bench));
    };
    let keys = options.keys.into_iter().flatten();
    let dead: Vec<_> = keys.filter(|(_, works)| !works).collect();
    assert_eq!(dead, [(WaypointKey::Activate, false)], "nobody flies it");
    let activate = PlanTouch::Waypoint(WaypointKey::Activate);
    assert_eq!(bench.plan(activate), REFUSED);
    bench
        .plan(PlanTouch::Waypoint(WaypointKey::Remove))
        .unwrap();
    assert_eq!(
        question(&bench).question,
        PlanQuestion::Remove(point(1, "KX"))
    );
    bench.plan(PlanTouch::Accept).unwrap();
    let remove = PlanRequest::Remove(point(1, "KX"));
    assert_eq!(asked(&mut bench), (Some(remove), Some(101)));
    assert_eq!(bench.unit.edits(), Some(101), "its list again");
    // One more behind the last.
    bench.touch(Touch::Down).unwrap();
    bench.plan(PlanTouch::Add).unwrap();
    let near = place("KZ", "");
    bench.look_up("KZ", &[near], None);
    bench.touch(Touch::Enter).unwrap();
    let append = PlanRequest::Append(near.waypoint);
    assert_eq!(asked(&mut bench), (Some(append), Some(101)));
    // The way back leads to the catalogue.
    bench.touch(Touch::Back).unwrap();
    assert_eq!(names(&bench), ["KA / KB", "KA / KC", CatalogLine::CREATE]);
    assert_eq!(bench.unit.edits(), None);
}

#[test]
fn what_is_for_the_active_plan_stays_so_meanwhile() {
    let mut bench = changing();
    assert_eq!(bench.unit.plan_from(), 0);
    // Whoever takes a request later finds out of which plan it was.
    bench.plan(PlanTouch::Point(1)).unwrap();
    bench
        .plan(PlanTouch::Waypoint(WaypointKey::Remove))
        .unwrap();
    bench.plan(PlanTouch::Accept).unwrap();
    bench.press(Key::Home).unwrap();
    assert_eq!(bench.unit.edits(), None);
    assert_eq!(asked(&mut bench).1, Some(101));
    // The key for a direct course has the page with the active plan.
    let mut bench = changing();
    bench.press(Key::DirectTo).unwrap();
    assert_eq!(bench.unit.edits(), None);
    let tab = PlanTouch::Direct(DirectTouch::Tab(DirectTab::Plan));
    bench.plan(tab).unwrap();
    let PlanPageView::Direct(DirectView::List(DirectList::Plan(lines))) = page(&bench) else {
        panic!("{:?}", page(&bench));
    };
    let lines = lines.into_iter().flatten();
    let idents: Vec<_> = lines.map(|line| line.ident).collect();
    assert_eq!(idents, ["KA", "KB"].map(text));
}

#[test]
fn the_crew_puts_a_new_plan_together_without_flying_it() {
    let mut bench = catalog(&["KB", "KC"]);
    bench.stored(CatalogTouch::Create).unwrap();
    assert_eq!(bench.unit.edits(), Some(NEXT));
    // Before anybody has answered there is nothing of the active one either.
    assert_eq!(idents(&bench), [PlanLine::ADD]);
    told(&mut bench, NEXT, &[]);
    assert_eq!(idents(&bench), [PlanLine::ADD]);
    bench.plan(PlanTouch::Add).unwrap();
    let near = place("KZ", "");
    bench.look_up("KZ", &[near], None);
    bench.touch(Touch::Enter).unwrap();
    let append = PlanRequest::Append(near.waypoint);
    assert_eq!(asked(&mut bench), (Some(append), Some(NEXT)));
    // There is no room for one more.
    let mut bench = catalog(&["KB"; CATALOG_PLANS]);
    while bench.touch(Touch::Down).is_ok() {
        hold(&mut bench, &["KB"; CATALOG_PLANS], None);
    }
    assert_eq!(listed(&bench).lines[2], Some(CatalogLine::Create(false)));
    assert_eq!(bench.stored(CatalogTouch::Create), REFUSED);
}

/// A procedure of the active plan is none of this one, and nobody activates one here.
#[test]
fn a_procedure_is_loaded_into_it_but_not_activated() {
    let mut bench = catalog(&["KB", "KC"]);
    let active = bench.inputs.plan.as_mut().unwrap();
    active.procedures.offers_approach = true;
    active.procedures.airports = [Some(text("KA")); 3];
    bench.route(1, RouteKey::Edit).unwrap();
    told(&mut bench, 101, &["KA", "KC"]);
    bench.plan(PlanTouch::Point(1)).unwrap();
    bench
        .plan(PlanTouch::Waypoint(WaypointKey::LoadProcedure))
        .unwrap();
    assert_eq!(bench.unit.edits(), Some(101));
    let PageView::Procedures(ProceduresView::Overview(view)) = bench.view().page else {
        panic!("{:?}", bench.view().page);
    };
    assert!(view.keys.iter().all(|(_, works)| !works));
}

/// Every page that can be opened on the way to the last one leads back to the one before it.
#[test]
fn the_longest_way_down_leads_all_the_way_back() {
    let mut bench = changing();
    bench.plan(PlanTouch::Point(2)).unwrap();
    bench.of_point(WaypointKey::Info).unwrap();
    bench.tell(Facts {
        airport: Some(airport()),
        ..facts(place("KC", "Somewhere"))
    });
    bench.of_airport(AirportKey::Runways).unwrap();
    bench.info(InfoTouch::Runway).unwrap();
    bench.press(Key::DirectTo).unwrap();
    let direct = PlanTouch::Direct(DirectTouch::Waypoint);
    bench.plan(direct).unwrap();
    let alike = [place("KX", "One"), waypoint("KX", WaypointKind::Airport)];
    bench.look_up("KX", &alike, None);
    bench.touch(Touch::Enter).unwrap();
    for touch in [
        Touch::StandbyWindow,
        Touch::Find,
        Touch::FindBy(FindKey::User),
        Touch::AddOwn,
        Touch::OwnName,
        Touch::Messages,
    ] {
        bench.touch(touch).unwrap();
    }
    let mut back = 0;
    while bench.touch(Touch::Back).is_ok() {
        back += 1;
    }
    assert!(bench.is_home(), "{:?}", bench.page());
    assert_eq!(back, 16);
}

/// Sec. 4.3.6: the same two stand beside its points.
#[test]
fn the_unit_asks_for_the_figures_beside_its_points() {
    let mut bench = changing();
    assert_eq!(bench.unit.asks_legs(), None, "all is in the rows");
    let columns = [PlanColumn::SafeAltitude, PlanColumn::Distance];
    bench.unit.memory.settings.plan_columns = columns;
    let asked = bench.unit.asks_legs().unwrap();
    assert_eq!(asked.places, [Some(0), Some(1), Some(2)]);
    let safe = Height::new(4_300.0).ok();
    bench.inputs.legs[1] = Some(LegMore {
        place: 1,
        safe,
        ..LegMore::default()
    });
    bench.wait(STEP_S);
    let Some(PlanLine::Point(second)) = list(&bench).lines[1] else {
        panic!("{:?}", list(&bench));
    };
    assert_eq!(second.values[0], PlanValue::Height(safe));
    // Another one is flown, of which it is not.
    bench.inputs.plan = Some(plan(&["KA"], None));
    bench.wait(STEP_S);
    let asked = bench.unit.asks_legs().unwrap();
    assert_eq!(asked.places, [Some(0), Some(1), Some(2)]);
}
