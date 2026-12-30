//! The plans in memory (190-01004-03 Rev. P, sec. 4.3.1 and 4.3.7).

mod changed;

use super::*;

pub(super) use changed::changing;

/// The number that a new plan has.
const NEXT: u32 = 300;

/// Puts plans that lead from KA to those `ends` into the memory, as far as the unit asks to be
/// told of them.
pub(in crate::tests) fn hold(bench: &mut Bench, ends: &[&str], newest: Option<usize>) {
    let from = bench.unit.catalog_from();
    let mut rows = ends.iter().enumerate().skip(from).map(|(nth, end)| {
        let ends = ["KA", end].map(|ident| Some(place(ident, "").waypoint));
        CatalogRow {
            plan: stored(nth, end),
            ends,
            can_invert: *end != "KAPP",
        }
    });
    bench.inputs.catalog = Some(Catalog {
        used: ends.len(),
        from,
        rows: std::array::from_fn(|_| rows.next()),
        newest,
        can_store: ends.len() < CATALOG_PLANS,
        next: NEXT,
        listed: None,
    });
    bench.wait(STEP_S);
}

/// The same, and the list of the plan with this `number`, which has these `idents`.
pub(in crate::tests) fn hold_and_list(
    bench: &mut Bench,
    ends: &[&str],
    number: u32,
    idents: &[&str],
) {
    // Of what it was told last, which the next line takes away.
    let from = bench.unit.stored_from();
    hold(bench, ends, None);
    let catalog = bench.inputs.catalog.as_mut().unwrap();
    let mut rows = catalog.rows.iter().flatten();
    let kept = rows.find(|row| row.plan.number == number);
    let mut told = plan(idents.get(from..).unwrap_or_default(), None).rows;
    told.iter_mut().flatten().for_each(|row| row.place += from);
    catalog.listed = Some(StoredRoute {
        number,
        name: kept.map_or(Text::EMPTY, |row| row.plan.name),
        plan: Plan {
            from,
            rows: told,
            ..plan(idents, None)
        },
    });
    bench.wait(STEP_S);
}

/// The plan at a place of the list.
fn stored(nth: usize, end: &str) -> StoredPlan {
    StoredPlan {
        number: 100 + u32::try_from(nth).unwrap(),
        name: text(&format!("KA / {end}")),
    }
}

/// The list with plans to those `ends`.
fn catalog(ends: &[&str]) -> Bench {
    let mut bench = planning(plan(&["KA", "KB"], Some(1)));
    hold(&mut bench, ends, None);
    bench.plan(PlanTouch::Menu).unwrap();
    bench.plan(PlanTouch::Key(PlanKey::Catalog)).unwrap();
    hold(&mut bench, ends, None);
    bench
}

fn shown(bench: &Bench) -> CatalogView {
    match page(bench) {
        PlanPageView::Catalog(shown) => shown,
        page => panic!("{page:?}"),
    }
}

fn listed(bench: &Bench) -> CatalogListView {
    match shown(bench) {
        CatalogView::List(list) => list,
        page => panic!("{page:?}"),
    }
}

/// The names in view, or what stands on the key for one more.
fn names(bench: &Bench) -> Vec<String> {
    let word = |line: CatalogLine| match line {
        CatalogLine::Plan(row) => row.plan.name.as_str().to_owned(),
        CatalogLine::Create(_) => CatalogLine::CREATE.to_owned(),
    };
    listed(bench)
        .lines
        .into_iter()
        .flatten()
        .map(word)
        .collect()
}

fn asks(request: CatalogRequest) -> Option<PlanRequest> {
    Some(PlanRequest::Catalog(request))
}

impl Bench {
    fn stored(&mut self, touch: CatalogTouch) -> Result<(), Refused> {
        self.plan(PlanTouch::Catalog(touch))
    }

    /// Opens the options of the plan in a row and touches `key` there.
    fn route(&mut self, line: usize, key: RouteKey) -> Result<(), Refused> {
        self.stored(CatalogTouch::Plan(line))?;
        self.stored(CatalogTouch::Route(key))
    }
}

/// Fig. 4-56.
#[test]
fn the_list_has_every_plan_and_a_key_for_one_more() {
    let mut bench = catalog(&["KB", "KC", "KD"]);
    let list = listed(&bench);
    assert_eq!((list.used, list.empty), (3, 96));
    assert_eq!(names(&bench), ["KA / KB", "KA / KC", "KA / KD"]);
    assert_eq!(bench.view().left.key, Some(LeftKey::Menu));
    bench.touch(Touch::Down).unwrap();
    assert_eq!(names(&bench), ["KA / KC", "KA / KD", CatalogLine::CREATE]);
    assert_eq!(bench.touch(Touch::Down), REFUSED);
    assert_eq!(bench.stored(CatalogTouch::Plan(2)), REFUSED, "no plan");
    assert_eq!(bench.stored(CatalogTouch::Plan(3)), REFUSED, "not in view");
    bench.touch(Touch::Back).unwrap();
    assert_eq!(idents(&bench), ["KA", "KB", PlanLine::ADD]);
}

#[test]
fn the_unit_asks_for_the_part_of_the_list_that_it_shows() {
    let ends: Vec<_> = (0..CATALOG_PLANS).map(|nth| format!("K{nth}")).collect();
    let ends: Vec<_> = ends.iter().map(String::as_str).collect();
    let mut bench = catalog(&ends);
    for first in 1..=CATALOG_PLANS - 2 {
        bench.touch(Touch::Down).unwrap();
        // What is in view is there before anybody has answered.
        assert_eq!(names(&bench)[0], format!("KA / K{first}"));
        assert_eq!(names(&bench).len(), 3, "{first}");
        hold(&mut bench, &ends, None);
    }
    assert_eq!(names(&bench)[2], CatalogLine::CREATE);
    // Nobody is told of it who does not look.
    assert!(bench.unit.looks_at_catalog());
    bench.touch(Touch::Home(HomeKey::FlightPlan)).unwrap_err();
    bench.press(Key::Home).unwrap();
    assert!(!bench.unit.looks_at_catalog());
}

/// Sec. 4.1: the catalogue is shown then, with the new plan in it.
#[test]
fn the_active_plan_is_stored_and_shown_among_the_others() {
    let mut bench = planning(plan(&["KA", "KE"], Some(1)));
    hold(&mut bench, &["KB", "KC", "KD"], None);
    bench.plan(PlanTouch::Menu).unwrap();
    assert!(bench.unit.looks_at_catalog(), "for the key");
    bench.plan(PlanTouch::Key(PlanKey::Store)).unwrap();
    assert_eq!(bench.unit.take_request(), asks(CatalogRequest::Store));
    hold(&mut bench, &["KB", "KC", "KD", "KE"], Some(3));
    let end = ["KA / KD", "KA / KE", CatalogLine::CREATE];
    assert_eq!(names(&bench), end);
    // The crew moves the list from there.
    bench.touch(Touch::Up).unwrap();
    assert_eq!(names(&bench), ["KA / KC", "KA / KD", "KA / KE"]);
    bench.touch(Touch::Back).unwrap();
    assert_eq!(idents(&bench), ["KA", "KE", PlanLine::ADD]);
}

#[test]
fn a_plan_that_cannot_be_stored_leaves_the_key_dead() {
    let mut bench = planning(plan(&["KA", "KE"], Some(1)));
    let is_live = |bench: &Bench, key: PlanKey| match page(bench) {
        PlanPageView::Menu(menu) => menu.keys.contains(&(key, true)),
        page => panic!("{page:?}"),
    };
    let ends = [""; CATALOG_PLANS];
    hold(&mut bench, &ends, None);
    bench.plan(PlanTouch::Menu).unwrap();
    hold(&mut bench, &ends, None);
    assert!(is_live(&bench, PlanKey::Catalog) && !is_live(&bench, PlanKey::Store));
    assert_eq!(bench.plan(PlanTouch::Key(PlanKey::Store)), REFUSED);
    assert_eq!(bench.view().notice, None);
    // Without anybody who flies by a plan there is no memory for them either.
    bench.inputs.catalog = None;
    bench.wait(STEP_S);
    assert!(!is_live(&bench, PlanKey::Catalog) && !is_live(&bench, PlanKey::Store));
    assert_eq!(bench.plan(PlanTouch::Key(PlanKey::Catalog)), REFUSED);
}

/// Sec. 4.3.7.1 and 4.3.7.2: the page of the active plan is shown then.
#[test]
fn a_plan_is_flown_either_way_after_a_question() {
    for (key, request) in [
        (RouteKey::Activate, CatalogRequest::Activate(101)),
        (RouteKey::Invert, CatalogRequest::Invert(101)),
    ] {
        let mut bench = catalog(&["KB", "KC", "KD"]);
        bench.route(1, key).unwrap();
        let CatalogView::Asks(question) = shown(&bench) else {
            panic!("{key:?}");
        };
        assert_eq!(question.words(), "Replace current active route?");
        assert_eq!(question.plan(), None);
        assert_eq!(bench.unit.take_request(), None);
        // Fig. 4-58 leaves open where 'Cancel' leads.
        assert_eq!(bench.view().left.back, Some(BackKey::Cancel));
        bench.touch(Touch::Back).unwrap();
        assert_eq!(names(&bench).len(), 3);
        bench.route(1, key).unwrap();
        bench.stored(CatalogTouch::Accept).unwrap();
        assert_eq!(bench.unit.take_request(), asks(request));
        assert_eq!(idents(&bench), ["KA", "KB", PlanLine::ADD]);
    }
}

/// Sec. 4.3.7.5 and 4.3.7.6.
#[test]
fn a_plan_is_copied_and_taken_out_after_a_question() {
    let mut bench = catalog(&["KB", "KC", "KD"]);
    for (key, words, request) in [
        (
            RouteKey::Copy,
            "Copy Flight Plan",
            CatalogRequest::Copy(101),
        ),
        (
            RouteKey::Delete,
            "Delete Flight Plan",
            CatalogRequest::Delete(101),
        ),
    ] {
        bench.route(1, key).unwrap();
        let CatalogView::Asks(question) = shown(&bench) else {
            panic!("{key:?}");
        };
        assert_eq!(question.words(), words);
        assert_eq!(question.plan(), Some(stored(1, "KC")));
        bench.stored(CatalogTouch::Accept).unwrap();
        assert_eq!(bench.unit.take_request(), asks(request));
        assert_eq!(names(&bench).len(), 3, "the list is there again");
    }
    // The copy is in view, with the plan before it.
    let ends = ["KB", "KC", "KD", "KE", "KF"];
    hold(&mut bench, &ends, Some(4));
    bench.route(0, RouteKey::Copy).unwrap();
    bench.stored(CatalogTouch::Accept).unwrap();
    assert_eq!(names(&bench), ["KA / KE", "KA / KF", CatalogLine::CREATE]);
}

/// Fig. 4-57. A plan with an approach is flown one way only, as the active one.
#[test]
fn a_key_that_can_do_nothing_with_a_plan_is_dead() {
    let mut bench = catalog(&["KB", "KAPP"]);
    let dead = |bench: &Bench| match shown(bench) {
        CatalogView::Options(options) => {
            let dead = options.keys.into_iter().filter(|(_, works)| !works);
            dead.map(|(key, _)| key).collect::<Vec<_>>()
        }
        page => panic!("{page:?}"),
    };
    bench.stored(CatalogTouch::Plan(0)).unwrap();
    assert_eq!(dead(&bench), []);
    bench.touch(Touch::Back).unwrap();
    bench.stored(CatalogTouch::Plan(1)).unwrap();
    assert_eq!(dead(&bench), [RouteKey::Invert]);
    let invert = CatalogTouch::Route(RouteKey::Invert);
    assert_eq!(bench.stored(invert), REFUSED);
    assert_eq!(bench.view().notice, None);
    // There is no room for a copy.
    let mut bench = catalog(&["KB"; CATALOG_PLANS]);
    bench.stored(CatalogTouch::Plan(0)).unwrap();
    assert_eq!(dead(&bench), [RouteKey::Copy]);
}

/// Sec. 4.3.9.2. The way back leads to the list and not to the options.
#[test]
fn the_crew_looks_at_a_stored_plan_on_the_page_for_the_plan() {
    let mut bench = catalog(&["KB", "KC"]);
    assert_eq!(bench.unit.preview(), None);
    bench.stored(CatalogTouch::Plan(1)).unwrap();
    let key = CatalogTouch::Route(RouteKey::Preview);
    bench.stored(key).unwrap();
    let of = PreviewOf::Stored(101);
    assert_eq!(bench.unit.preview().unwrap().of, of);
    let PlanPageView::Preview(shown) = page(&bench) else {
        panic!("{:?}", page(&bench));
    };
    assert_eq!(shown.of, of);
    bench.touch(Touch::Back).unwrap();
    assert_eq!(names(&bench), ["KA / KB", "KA / KC", CatalogLine::CREATE]);
}

/// Sec. 4.3.8.2.
#[test]
fn the_menu_takes_all_out_after_a_question() {
    let mut bench = catalog(&["KB", "KC"]);
    bench.plan(PlanTouch::Menu).unwrap();
    let keys = [
        (CatalogKey::Import, true),
        (CatalogKey::DeleteAll, true),
        (CatalogKey::DeletePending, false),
    ];
    assert_eq!(shown(&bench), CatalogView::Menu(keys));
    let key = CatalogTouch::Key;
    assert_eq!(bench.stored(key(CatalogKey::DeletePending)), REFUSED);
    assert_eq!(bench.view().notice, None);
    assert_eq!(bench.stored(key(CatalogKey::Import)), REFUSED);
    assert_eq!(bench.view().notice, Some(Notice::NotAvailable));
    bench.stored(key(CatalogKey::DeleteAll)).unwrap();
    assert_eq!(bench.unit.take_request(), None);
    bench.stored(CatalogTouch::Accept).unwrap();
    assert_eq!(bench.unit.take_request(), asks(CatalogRequest::DeleteAll));
    hold(&mut bench, &[], None);
    assert_eq!(names(&bench), [CatalogLine::CREATE]);
    bench.plan(PlanTouch::Menu).unwrap();
    assert_eq!(bench.stored(key(CatalogKey::DeleteAll)), REFUSED);
}
