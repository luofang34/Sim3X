//! The procedures at the navigator, put into the plan of the display and flown there
//! (190-01004-03 Rev. P, sec. 6).

use std::string::String;

use sim3x_avionics::navdata::ProcedureKind as Kind;
use sim3x_navigator::{
    FlyKey, OptionKey, OverviewView, ProcedureKind, ProcedureRow, ProcedureTouch, ProceduresView,
    SelectionKey, WindowKey,
};

use super::*;

mod banner;
mod beside;
mod courses;
mod fixes;
mod picture;
mod routes;

pub(super) use routes::coded;

/// How far the aircraft goes in a step, nautical miles: fast enough for a test, and slow enough
/// to pass no point unseen.
const STRIDE_NM: f64 = 0.02;

impl Planning {
    /// On the page with the procedures, with a flight that ends at the field.
    fn to_the_field() -> Self {
        let mut planning = Self::with(&["BRAVO", "KTST"]);
        planning.touch(Touch::Back);
        planning.touch(Touch::Home(HomeKey::Procedures));
        planning
    }

    fn procedure(&mut self, touch: ProcedureTouch) {
        self.touch(Touch::Procedures(touch));
    }

    fn select(&mut self, key: SelectionKey) {
        self.procedure(ProcedureTouch::Selection(key));
    }

    fn overview(&self) -> OverviewView {
        match self.page() {
            PageView::Procedures(ProceduresView::Overview(view)) => view,
            page => panic!("{page:?}"),
        }
    }

    /// Which keys of that page have the approach flown now.
    fn flown_keys(&self) -> Vec<FlyKey> {
        let keys = self.overview().keys.into_iter();
        keys.filter_map(|(key, works)| works.then_some(key))
            .collect()
    }

    /// The names in the list that is shown.
    fn named_in_list(&self) -> Vec<String> {
        let PageView::Procedures(ProceduresView::List(list)) = self.page() else {
            panic!("{:?}", self.page());
        };
        let rows = list.lines.into_iter().flatten();
        rows.map(|(row, _)| match row {
            ProcedureRow::Procedure(row) => row.name.as_str().to_owned(),
            ProcedureRow::Transition(row) => row.as_str().to_owned(),
            ProcedureRow::Runway(row) => row.as_str().to_owned(),
        })
        .collect()
    }

    /// Chooses the approach by satellites, by way of `transition` if that is given.
    fn choose_approach(&mut self, transition: Option<usize>) {
        self.procedure(ProcedureTouch::Kind(ProcedureKind::Approach));
        self.select(SelectionKey::Procedure);
        self.procedure(ProcedureTouch::Choose(1));
        if let Some(line) = transition {
            self.select(SelectionKey::Transition);
            self.procedure(ProcedureTouch::Choose(line));
        }
    }

    /// Where the leg that is flown ends.
    fn flies_to(&self) -> String {
        let leg = self.flown().leg.as_ref().unwrap();
        leg.to.ident().to_owned()
    }

    /// Goes along the plan until it `is_there`, for no more than a hundred miles.
    fn fly_until(&mut self, is_there: impl Fn(&Self) -> bool) {
        for _ in 0..(100.0 / STRIDE_NM) as usize {
            if is_there(self) {
                return;
            }
            self.fly_a_step();
        }
        panic!("it is on the way to {} still", self.flies_to());
    }

    fn fly_a_step(&mut self) {
        let end = self.flown().leg.as_ref().unwrap().to.point().unwrap().at;
        let fix = self.bench.readings.navigator.fix.as_mut().unwrap();
        // Past a point where the plan waits the aircraft goes straight on.
        if fix.at.distance_nm(end) > STRIDE_NM {
            fix.track_deg = fix.at.course_deg(end);
        }
        fix.at = fix.at.moved(fix.track_deg, STRIDE_NM);
        self.step();
    }

    fn sequence_word(&self) -> &'static str {
        self.view().bar.navigation.sequence
    }

    fn overview_again(&mut self) {
        self.touch(Touch::Back);
        self.touch(Touch::Home(HomeKey::Procedures));
    }
}

#[test]
fn the_page_offers_the_airports_of_the_plan() {
    let mut planning = Planning::to_the_field();
    assert_eq!(
        planning.overview().kinds.map(|(_, loaded)| loaded),
        [None; 3]
    );
    assert_eq!(planning.flown_keys(), []);
    planning.procedure(ProcedureTouch::Kind(ProcedureKind::Approach));
    let PageView::Procedures(ProceduresView::Selection(view)) = planning.page() else {
        panic!("{:?}", planning.page());
    };
    assert_eq!(view.airport.unwrap().as_str(), "KTST");
    planning.select(SelectionKey::Procedure);
    assert_eq!(planning.named_in_list(), ["ILS 09", "RNAV 09", "VISUAL 09"]);
    planning.touch(Touch::Down);
    assert_eq!(
        planning.named_in_list(),
        ["RNAV 09", "VISUAL 09", "VISUAL 27"]
    );
    planning.touch(Touch::Up);
    planning.procedure(ProcedureTouch::Choose(0));
    planning.select(SelectionKey::Transition);
    assert_eq!(planning.named_in_list(), ["Vectors", "ALPHA"]);
}

/// From the page of the unit to the hold behind the runway, as a crew does it.
#[test]
fn an_approach_is_chosen_loaded_activated_and_flown_at_the_navigator() {
    let mut planning = Planning::to_the_field();
    planning.choose_approach(Some(1));
    let goes_on_to = planning.flies_to();
    planning.select(SelectionKey::Load);
    // It stands at the end of the plan, which goes on as it did, over the airport.
    let approach = ["ALPHA", "INTER", "FINAL", "RW09", "MISSD"];
    let plan = ["BRAVO", "KTST"].into_iter().chain(approach);
    assert_eq!(planning.idents(), plan.collect::<Vec<_>>());
    assert_eq!(planning.flies_to(), goes_on_to);
    let loaded = planning.flown().plan.procedure(Kind::Approach).unwrap();
    assert_eq!(loaded.transition.as_deref(), Some("ALPHA"));
    assert!(matches!(
        planning.page(),
        PageView::Planning(PlanPageView::List(_))
    ));

    planning.overview_again();
    let (_, loaded) = planning.overview().kinds[2];
    let loaded = loaded.unwrap();
    let written = [loaded.airport.as_str(), loaded.name.as_str()];
    assert_eq!(written, ["KTST", "RNAV 09"]);
    assert_eq!(loaded.level.unwrap().as_str(), "LPV");
    assert_eq!(planning.flown_keys(), [FlyKey::Approach, FlyKey::Vectors]);
    planning.procedure(ProcedureTouch::Fly(FlyKey::Approach));
    assert_eq!(planning.flies_to(), "ALPHA");
    assert_eq!(planning.flown_keys(), [FlyKey::Vectors, FlyKey::Missed]);

    planning.fly_until(|planning| planning.flies_to() == "FINAL");
    planning.fly_until(|planning| planning.flies_to() == "RW09");
    assert_eq!(planning.view().window, None);
    planning.fly_until(|planning| planning.view().window.is_some());
    assert_eq!(planning.flies_to(), "RW09");
    assert_eq!(planning.sequence_word(), "SUSP");
    planning.touch(Touch::Window(WindowKey::Missed));
    assert_eq!(planning.view().window, None);
    assert_eq!(planning.flies_to(), "MISSD");
}

#[test]
fn an_approach_that_is_loaded_and_activated_is_flown_at_once() {
    let mut planning = Planning::to_the_field();
    planning.choose_approach(Some(1));
    planning.select(SelectionKey::LoadAndActivate);
    assert_eq!(planning.flies_to(), "ALPHA");
    // Without a fix it is joined from vectors.
    let mut planning = Planning::to_the_field();
    planning.choose_approach(None);
    planning.select(SelectionKey::LoadAndActivate);
    assert!(planning.flown().on_vectors());
    planning.overview_again();
    assert_eq!(planning.flown_keys(), [FlyKey::Approach, FlyKey::Missed]);
}

#[test]
fn the_plan_waits_behind_the_runway_until_the_crew_says_so() {
    let mut planning = Planning::to_the_field();
    planning.choose_approach(None);
    planning.select(SelectionKey::LoadAndActivate);
    planning.fly_until(|planning| planning.view().window.is_some());
    // The display asks the same.
    assert!(planning.bench.suite.fms.navigator.advice.asks_missed);
    planning.touch(Touch::Window(WindowKey::Remain));
    assert_eq!(planning.view().window, None);
    assert!(!planning.bench.suite.fms.navigator.advice.asks_missed);
    assert_eq!(planning.sequence_word(), "SUSP");
    assert_eq!(planning.flies_to(), "RW09");
}

#[test]
fn an_approach_leaves_the_plan_with_the_airport_in_its_place() {
    let mut planning = Planning::to_the_field();
    planning.choose_approach(None);
    planning.select(SelectionKey::Load);
    planning.overview_again();
    planning.procedure(ProcedureTouch::Kind(ProcedureKind::Approach));
    planning.procedure(ProcedureTouch::Option(OptionKey::Remove));
    planning.procedure(ProcedureTouch::Accept);
    assert_eq!(planning.idents(), ["BRAVO", "KTST"]);
    assert_eq!(planning.overview().kinds[2].1, None);
    assert_eq!(planning.flown_keys(), []);
}

/// What is loaded at the display stands at the unit, which can do with it what it can with its
/// own.
#[test]
fn an_approach_from_the_display_is_flown_at_the_navigator() {
    let mut planning = Planning::to_the_field();
    let load = PlanCommand::Load {
        airport: "KTST".into(),
        key: "I09".into(),
        transition: None,
        activate: false,
    };
    planning.display(load).unwrap();
    planning.step();
    planning.step();
    let (_, loaded) = planning.overview().kinds[2];
    let loaded = loaded.unwrap();
    assert_eq!((loaded.name.as_str(), loaded.level), ("ILS 09", None));
    planning.procedure(ProcedureTouch::Fly(FlyKey::Vectors));
    assert!(planning.flown().on_vectors());
}

/// Sec. 6.4: the chart of an approach with satellites has a channel for it.
#[test]
fn an_approach_is_found_by_the_channel_of_its_chart() {
    let mut planning = Planning::to_the_field();
    planning.procedure(ProcedureTouch::Kind(ProcedureKind::Approach));
    let typed = |planning: &mut Planning, digits: [u8; 5]| {
        planning.select(SelectionKey::Channel);
        for digit in digits {
            planning.touch(Touch::Digit(digit));
        }
        match planning.page() {
            PageView::Procedures(ProceduresView::Channel(view)) => (view.found, view.is_unknown),
            page => panic!("{page:?}"),
        }
    };
    assert_eq!(typed(&mut planning, [9, 0, 1, 1, 0]), (None, true));
    planning.touch(Touch::Back);
    assert!(typed(&mut planning, [9, 0, 1, 0, 9]).0.is_some());
    planning.touch(Touch::Enter);
    let PageView::Procedures(ProceduresView::Selection(view)) = planning.page() else {
        panic!("{:?}", planning.page());
    };
    let chosen = view.chosen.unwrap();
    assert_eq!(chosen.name.as_str(), "RNAV 09");
    let channel = chosen.channel.unwrap();
    assert_eq!((channel.number, channel.ident.as_str()), (90_109, "W09A"));
}

/// Sec. 6.7: whether a hold on the way in is flown the crew says as it activates the approach.
#[test]
fn a_hold_of_the_approach_is_flown_or_skipped_as_the_crew_says() {
    let asked = || {
        let mut planning = Planning::to_the_field();
        let coded = World::coded().procedures.into_iter();
        planning.world.procedures = coded.filter(|it| it.head.title == "RNAV X 09").collect();
        planning.procedure(ProcedureTouch::Kind(ProcedureKind::Approach));
        planning.select(SelectionKey::Procedure);
        let names = planning.named_in_list();
        let line = names.iter().position(|name| name == "RNAV X 09").unwrap();
        planning.procedure(ProcedureTouch::Choose(line));
        planning.select(SelectionKey::Transition);
        planning.procedure(ProcedureTouch::Choose(1));
        planning.select(SelectionKey::LoadAndActivate);
        let window = planning.view().window.unwrap();
        assert_eq!(window.title()[1], "FINAL");
        planning
    };
    let mut planning = asked();
    planning.touch(Touch::Window(WindowKey::FlyHold));
    assert_eq!(planning.view().window, None);
    // Once it is begun it is no longer ahead, and leads round to where it began.
    planning.fly_until(|planning| planning.flown().hold_ahead().is_none());
    for _ in 0..50 {
        planning.step();
        assert_eq!(planning.flies_to(), "FINAL");
    }

    let mut planning = asked();
    planning.touch(Touch::Window(WindowKey::SkipHold));
    assert_eq!(planning.view().window, None);
    assert!(planning.flown().hold_ahead().is_none());
    planning.fly_until(|planning| planning.flies_to() == "RW09");
}

/// Sec. 6.13: a synthesized visual approach is listed under PROC - Approach and loads into the
/// flight plan as a straight-in final leg to the threshold.
#[test]
fn a_visual_approach_is_listed_and_loaded_from_proc() {
    let mut planning = Planning::to_the_field();
    planning.procedure(ProcedureTouch::Kind(ProcedureKind::Approach));
    planning.select(SelectionKey::Procedure);
    let names = planning.named_in_list();
    let line = names.iter().position(|name| name == "VISUAL 09").unwrap();
    planning.procedure(ProcedureTouch::Choose(line));
    planning.select(SelectionKey::LoadAndActivate);
    assert_eq!(planning.idents(), ["BRAVO", "KTST", "VFF09", "RW09"]);
    assert!(planning.flown().on_vectors());
    assert!(
        planning
            .flown()
            .final_path
            .is_some_and(|p| p.descent.is_some())
    );
}
