//! The plans in the navigator's own memory (190-01004-03 Rev. P, sec. 4.3.1 and 4.3.7).

mod changed;
mod crew;
mod planned;

use std::format;
use std::string::String;

use sim3x_avionics::navdata::EmptyNavDb;
use sim3x_avionics::suite::fms::{Catalog, StoredCommand, UserCommand};
use sim3x_navigator::{
    CatalogKey, CatalogLine, CatalogListView, CatalogTouch, CatalogView, RouteKey,
};

use super::*;

impl Planning {
    fn stored(&mut self, touch: CatalogTouch) {
        self.plan(PlanTouch::Catalog(touch));
    }

    /// Has the navigator store the plan that is flown. It shows its list then.
    pub(super) fn store(&mut self) {
        self.plan(PlanTouch::Menu);
        self.plan(PlanTouch::Key(PlanKey::Store));
    }

    /// Opens the list from the page of the plan.
    fn open_catalog(&mut self) {
        self.plan(PlanTouch::Menu);
        self.plan(PlanTouch::Key(PlanKey::Catalog));
    }

    /// Touches `key` of the plan in a row, and 'OK'.
    fn route(&mut self, line: usize, key: RouteKey) {
        self.stored(CatalogTouch::Plan(line));
        self.stored(CatalogTouch::Route(key));
        self.stored(CatalogTouch::Accept);
    }

    fn catalog(&self) -> CatalogListView {
        match self.page() {
            PageView::Planning(PlanPageView::Catalog(CatalogView::List(list))) => list,
            page => panic!("{page:?}"),
        }
    }

    /// The names in view.
    fn plans(&self) -> Vec<String> {
        let name = |line: CatalogLine| match line {
            CatalogLine::Plan(row) => Some(row.plan.name.as_str().to_owned()),
            CatalogLine::Create(_) => None,
        };
        let lines = self.catalog().lines.into_iter().flatten();
        lines.filter_map(name).collect()
    }

    /// The unit with what it kept, after its power was gone.
    fn power_cycle(&mut self) {
        let fitting = Fitting {
            navigator: Some(Setup::default()),
            ..Fitting::default()
        };
        let stack = &self.bench.stack;
        let crew = &self.bench.suite.fms.user_points;
        let (kept, plans) = (stack.kept(), stack.stored_plans().unwrap().beside(crew));
        let radios = &self.bench.suite.radios;
        self.bench.stack = Stack::new(&fitting, &kept, radios).unwrap();
        self.bench.stack.remember_plans(plans, crew);
        self.step();
        self.touch(Touch::Home(HomeKey::FlightPlan));
    }
}

#[test]
fn each_of_the_two_units_has_a_list_of_its_own_and_both_fly_one_plan() {
    let mut planning = Planning::with(&["KTST", "BRAVO", "ALPHA"]);
    planning.store();
    assert_eq!(planning.plans(), ["KTST / ALPHA"]);
    assert_eq!((planning.catalog().used, planning.catalog().empty), (1, 98));
    assert!(planning.bench.suite.fms.stored.is_empty());
    let keep = PlanCommand::Stored(StoredCommand::New);
    planning.display(keep).unwrap();
    assert_eq!(planning.bench.suite.fms.stored.len(), 1);
    assert_eq!(planning.catalog().used, 1);

    planning.display(PlanCommand::Clear).unwrap();
    planning.step();
    planning.route(0, RouteKey::Activate);
    assert_eq!(planning.idents(), ["KTST", "BRAVO", "ALPHA"]);
    assert_eq!(planning.lines()[0].ident.as_str(), "KTST", "its page again");
    assert_eq!(planning.flown().active_index(), Some(1));
    planning.open_catalog();
    planning.route(0, RouteKey::Invert);
    assert_eq!(planning.idents(), ["ALPHA", "BRAVO", "KTST"]);
    planning.open_catalog();
    assert_eq!(planning.plans(), ["KTST / ALPHA"]);
}

#[test]
fn what_is_stored_is_there_after_the_power_was_gone() {
    let mut planning = Planning::with(&["KTST", "BRAVO"]);
    planning.store();
    planning.route(0, RouteKey::Copy);
    assert_eq!(planning.plans(), ["KTST / BRAVO", "KTST / BRAVO 2"]);
    planning.power_cycle();
    planning.open_catalog();
    assert_eq!(planning.plans(), ["KTST / BRAVO", "KTST / BRAVO 2"]);
    planning.route(0, RouteKey::Delete);
    assert_eq!(planning.plans(), ["KTST / BRAVO 2"]);
    planning.plan(PlanTouch::Menu);
    planning.stored(CatalogTouch::Key(CatalogKey::DeleteAll));
    planning.stored(CatalogTouch::Accept);
    assert_eq!(planning.catalog().used, 0);
}

/// The key is dead while that very plan is there.
#[test]
fn a_plan_is_stored_once() {
    let mut planning = Planning::with(&["KTST", "BRAVO"]);
    planning.store();
    let can_store = |planning: &mut Planning| {
        planning.touch(Touch::Back);
        planning.plan(PlanTouch::Menu);
        let PageView::Planning(PlanPageView::Menu(menu)) = planning.page() else {
            panic!("{:?}", planning.page());
        };
        menu.keys.contains(&(PlanKey::Store, true))
    };
    assert!(!can_store(&mut planning));
    planning
        .display(PlanCommand::Edit(PlanEdit::Remove(1)))
        .unwrap();
    assert!(can_store(&mut planning));
    planning.plan(PlanTouch::Key(PlanKey::Store));
    assert_eq!(planning.plans(), ["KTST", "KTST / BRAVO"]);
    assert!(!can_store(&mut planning));
    planning.plan(PlanTouch::Key(PlanKey::Catalog));
    planning.route(0, RouteKey::Delete);
    assert!(can_store(&mut planning), "it is there no longer");
}

/// To compare the plan with ninety-nine takes longer than all else that a step does.
#[test]
fn the_plans_are_asked_again_only_when_something_changed() {
    let mut planning = Planning::with(&["KTST", "BRAVO"]);
    planning.store();
    let asked = |planning: &Planning| {
        let own = planning.bench.stack.navigator.as_ref();
        own.unwrap().stored.asked().unwrap()
    };
    let before = asked(&planning);
    for _ in 0..3 {
        planning.step();
        assert_eq!(asked(&planning), before);
    }
}

/// A plan of its list is refused as every other change is.
#[test]
fn the_navigator_shows_that_a_plan_cannot_be_flown() {
    let mut planning = Planning::with(&["KTST", "BRAVO"]);
    planning.store();
    // Somebody else has taken it out meanwhile.
    planning.stored(CatalogTouch::Plan(0));
    planning.stored(CatalogTouch::Route(RouteKey::Activate));
    planning.bench.stack.remember_plans(Catalog::default(), &[]);
    planning.stored(CatalogTouch::Accept);
    assert_eq!(planning.view().notice, Some(Notice::NotPossible));
    assert_eq!(planning.idents(), ["KTST", "BRAVO"]);
}

#[test]
fn a_procedure_that_the_database_lacks_leaves_the_plans_and_the_crew_is_told() {
    let mut planning = Planning::with(&["ALPHA", "KTST"]);
    let load = PlanCommand::Load {
        airport: "KTST".into(),
        key: "R09".into(),
        transition: None,
        activate: false,
    };
    planning.display(load).unwrap();
    planning.step();
    planning.store();
    let row = planning.catalog().lines[0];
    let is_turned = |line: Option<CatalogLine>| match line {
        Some(CatalogLine::Plan(row)) => row.can_invert,
        line => panic!("{line:?}"),
    };
    assert!(!is_turned(row), "with an approach");
    // Only the plan in memory has it now.
    planning.display(PlanCommand::Clear).unwrap();
    let bench = &mut planning.bench;
    bench
        .suite
        .look_up_plans_with(&EmptyNavDb, &mut bench.stack);
    planning.step();
    assert!(is_turned(planning.catalog().lines[0]));
    let mut told = planning.bench.suite.alerts.messages.iter();
    assert!(told.any(|message| message.text.contains("Procedures")));
}

#[test]
fn a_waypoint_of_the_crew_moves_in_these_plans_too() {
    let mut planning = Planning::with(&["KTST"]);
    let own = point("DOCK", PointKind::User, 90.0, 10.0);
    let user = |command| PlanCommand::User(command);
    planning
        .display(user(UserCommand::Store(own.clone().into())))
        .unwrap();
    let end = PlanEdit::Insert(1, own.into());
    planning.display(PlanCommand::Edit(end)).unwrap();
    planning.step();
    planning.store();
    planning.display(PlanCommand::Clear).unwrap();
    let moved = point("PIER", PointKind::User, 90.0, 12.0);
    planning
        .display(user(UserCommand::Change("DOCK".into(), moved.into())))
        .unwrap();
    planning.step();
    assert_eq!(planning.plans(), ["KTST / PIER"]);
}

/// What the display keeps and these plans are in two files, and can be of different moments. An
/// aircraft without this unit changes only the one.
#[test]
fn a_waypoint_that_the_crew_moved_while_the_unit_was_away_has_moved_in_these_plans() {
    let mut planning = Planning::with(&["KTST"]);
    let user = |command| PlanCommand::User(command);
    let own = point("DOCK", PointKind::User, 90.0, 10.0);
    planning
        .display(user(UserCommand::Store(own.clone().into())))
        .unwrap();
    let end = PlanEdit::Insert(1, own.into());
    planning.display(PlanCommand::Edit(end)).unwrap();
    planning.step();
    planning.store();
    let crew = &planning.bench.suite.fms.user_points;
    let earlier = planning.bench.stack.stored_plans().unwrap().beside(crew);
    let moved = point("DOCK", PointKind::User, 90.0, 12.0);
    let change = UserCommand::Change("DOCK".into(), moved.clone().into());
    planning.display(user(change)).unwrap();
    let crew = &planning.bench.suite.fms.user_points;
    planning.bench.stack.remember_plans(earlier, crew);
    let plans = planning.bench.stack.stored_plans().unwrap();
    let end = plans.plans()[0].plan().points().next_back();
    assert_eq!(end, Some(&moved));
}

/// Sec. 4.3.9.2. The picture goes along with a waypoint that the crew moves at the display.
#[test]
fn a_stored_plan_is_looked_at_while_another_is_flown() {
    let mut planning = Planning::with(&["KTST"]);
    planning.store();
    planning.touch(Touch::Back);
    let user = |command| PlanCommand::User(command);
    let own = point("DOCK", PointKind::User, 90.0, 10.0);
    planning
        .display(user(UserCommand::Store(own.clone().into())))
        .unwrap();
    let end = PlanEdit::Insert(1, own.into());
    planning.display(PlanCommand::Edit(end)).unwrap();
    planning.step();
    planning.store();
    planning
        .display(PlanCommand::Edit(PlanEdit::Remove(1)))
        .unwrap();
    assert_eq!(planning.plans(), ["KTST", "KTST / DOCK"]);
    planning.stored(CatalogTouch::Plan(1));
    planning.stored(CatalogTouch::Route(RouteKey::Preview));
    let seen = |planning: &Planning| {
        let preview = planning.bench.told.navigator.preview.unwrap();
        let rows: Vec<_> = preview.rows.into_iter().flatten().collect();
        assert!(rows.iter().all(|row| !row.is_active), "nobody flies it");
        assert_eq!(preview.map.marks.iter().flatten().count(), rows.len());
        let idents = rows.iter().map(|row| row.ident.as_str().to_owned());
        idents.collect::<Vec<_>>()
    };
    assert_eq!(planning.idents(), ["KTST"]);
    assert_eq!(seen(&planning), ["KTST", "DOCK"]);
    let moved = point("PIER", PointKind::User, 90.0, 12.0);
    planning
        .display(user(UserCommand::Change("DOCK".into(), moved.into())))
        .unwrap();
    planning.step();
    planning.step();
    assert_eq!(seen(&planning), ["KTST", "PIER"]);
}

#[test]
fn a_stored_plan_is_drawn_as_it_would_be_flown() {
    let mut planning = Planning::with(&["KTST", "BRAVO", "ALPHA"]);
    let hold = CrewHold {
        inbound_deg: 270.0,
        turn: Side::Right,
        length: Length::Distance(6.0),
        cleared_s: None,
    };
    let hold = PlanCommand::Edit(PlanEdit::Hold(1, hold));
    planning.display(hold).unwrap();
    planning.step();
    planning.store();
    planning.stored(CatalogTouch::Plan(0));
    planning.stored(CatalogTouch::Route(RouteKey::Preview));
    let preview = planning.bench.told.navigator.preview.unwrap();
    let corners = preview.map.corners.iter().flatten();
    assert!(corners.count() > 9, "round the hold: {:?}", preview.map);
}
