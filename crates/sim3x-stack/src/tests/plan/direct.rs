//! A direct course that is flown from the navigator's own page (190-01004-03 Rev. P, sec. 5).

use std::string::String;

use sim3x_navigator::{
    Action, DirectList, DirectTab, DirectTouch, DirectView, Key as Pressed, Navigator, NearestLine,
    Place, SurfaceLimit,
};

use super::*;

impl Planning {
    fn press(&mut self, key: Pressed) {
        let unit = self.bench.stack.navigator_mut().unwrap();
        unit.act(Action::Down(key)).unwrap();
        unit.act(Action::Up(key)).unwrap();
        self.step();
        self.step();
    }

    fn direct(&mut self, touch: DirectTouch) {
        self.plan(PlanTouch::Direct(touch));
    }

    fn direct_view(&self) -> DirectView {
        match self.page() {
            PageView::Planning(PlanPageView::Direct(view)) => view,
            page => panic!("{page:?}"),
        }
    }

    /// What the page has of the waypoint on it.
    fn chosen(&self) -> Place {
        match self.direct_view() {
            DirectView::Waypoint { place, .. } => place.unwrap(),
            view => panic!("{view:?}"),
        }
    }

    /// Which lines of the list of the plan can be chosen.
    fn offered(&self) -> Vec<(String, bool)> {
        match self.direct_view() {
            DirectView::List(DirectList::Plan(lines)) => lines
                .into_iter()
                .flatten()
                .map(|line| (line.ident.as_str().to_owned(), line.works))
                .collect(),
            view => panic!("{view:?}"),
        }
    }

    fn nearest(&self) -> Vec<NearestLine> {
        match self.direct_view() {
            DirectView::List(DirectList::Nearest(lines)) => lines.into_iter().flatten().collect(),
            view => panic!("{view:?}"),
        }
    }

    fn flies(&self) -> (LegKind, &str) {
        let leg = self.flown().leg.as_ref().unwrap();
        (leg.kind, leg.to.ident())
    }
}

/// Sec. 5.2: the plan goes on from there.
#[test]
fn a_direct_course_to_a_point_of_the_plan_is_flown_on_both_screens() {
    let mut planning = Planning::with(&["KTST", "BRAVO", "ALPHA"]);
    planning.press(Pressed::DirectTo);
    planning.direct(DirectTouch::Tab(DirectTab::Plan));
    let place = planning
        .offered()
        .iter()
        .position(|(ident, _)| ident == "ALPHA");
    planning.direct(DirectTouch::Line(place.unwrap()));
    let at = planning.world.named("ALPHA", planning.at()).remove(0).at;
    let (here, shown) = (planning.at(), planning.chosen());
    assert_eq!(shown.name.as_str(), "ALPHA POINT");
    assert!((shown.distance.unwrap().get() - here.distance_nm(at)).abs() < 0.1);
    assert!(wrap_180(shown.bearing.unwrap().get() - here.course_deg(at)).abs() < 0.5);
    planning.direct(DirectTouch::Activate);
    assert_eq!(planning.flies(), (LegKind::DirectToPlan(2), "ALPHA"));
    let marks: Vec<_> = planning.lines().iter().map(|line| line.leg).collect();
    assert_eq!(marks.last(), Some(&Some(LegMark::Direct)), "{marks:?}");
}

/// Sec. 5.1, step 3. The display counts from magnetic north whatever the crew has chosen here.
#[test]
fn a_course_to_a_waypoint_is_the_one_that_was_entered() {
    let mut planning = Planning::with(&["KTST", "BRAVO"]);
    planning.press(Pressed::DirectTo);
    planning.direct(DirectTouch::Waypoint);
    planning.enter("TSV");
    planning.direct(DirectTouch::Course);
    for digit in [2, 0, 0] {
        planning.touch(Touch::Digit(digit));
    }
    planning.touch(Touch::Enter);
    planning.direct(DirectTouch::Activate);
    assert_eq!(planning.flies(), (LegKind::DirectTo, "TSV"));
    let leg = planning.flown().leg.as_ref().unwrap();
    let course_deg = leg.from.unwrap().course_deg(leg.to.place().unwrap());
    let error_deg = wrap_180(course_deg - (200.0 + VARIATION_DEG));
    assert!(error_deg.abs() < 0.5, "{course_deg}");
    let title = planning.list().direct.unwrap();
    assert_eq!(
        (title.ident.as_str(), title.kind),
        ("TSV", WaypointKind::Vor)
    );
}

/// The databases do not have a point of the crew, but the aircraft flies to it.
#[test]
fn a_point_that_only_the_display_has_is_flown_to_again() {
    let mut planning = Planning::with(&["KTST", "BRAVO"]);
    let own = NavPoint {
        name: sim3x_avionics::navdata::place_name("Our lake"),
        ..point("LAKE", PointKind::User, 180.0, 25.0)
    };
    let there = PlanCommand::DirectTo(own.clone().into(), None);
    planning.display(there).unwrap();
    planning.step();
    planning.press(Pressed::DirectTo);
    let shown = planning.chosen();
    let words = (shown.waypoint.ident.as_str(), shown.name.as_str());
    assert_eq!(words, ("LAKE", "Our lake"));
    let begun = planning.flown().leg.as_ref().unwrap().from;
    let elsewhere = planning.at().moved(90.0, 5.0);
    if let Some(fix) = &mut planning.bench.readings.navigator.fix {
        fix.at = elsewhere;
    }
    planning.step();
    planning.step();
    planning.direct(DirectTouch::Activate);
    assert_eq!(planning.view().notice, None);
    let leg = planning.flown().leg.as_ref().unwrap();
    assert_eq!(leg.to.point(), Some(&own));
    assert_ne!(leg.from, begun, "from where the aircraft is now");
}

/// Sec. 5.4
#[test]
fn a_direct_course_is_removed_and_the_plan_goes_on() {
    let mut planning = Planning::with(&["KTST", "BRAVO", "ALPHA"]);
    planning.press(Pressed::DirectTo);
    planning.direct(DirectTouch::Waypoint);
    planning.enter("TSV");
    planning.direct(DirectTouch::Activate);
    assert_eq!(planning.flown().active_index(), None);
    planning.press(Pressed::DirectTo);
    assert_eq!(planning.chosen().waypoint.ident.as_str(), "TSV");
    planning.direct(DirectTouch::Remove);
    assert!(matches!(planning.flies().0, LegKind::Plan(_)));
    assert_eq!(planning.list().direct, None);
    // Without a plan there is nothing to go on along.
    let mut planning = Planning::new();
    planning.press(Pressed::DirectTo);
    planning.direct(DirectTouch::Waypoint);
    planning.enter("TSV");
    planning.direct(DirectTouch::Activate);
    planning.press(Pressed::DirectTo);
    planning.direct(DirectTouch::Remove);
    assert_eq!(planning.flown().leg, None);
}

/// Sec. 5.2
#[test]
fn a_hold_is_not_offered_and_the_threshold_of_an_approach_is() {
    let mut planning = Planning::with(&["KTST", "BRAVO"]);
    let hold = CrewHold {
        inbound_deg: 281.0,
        turn: Side::Right,
        length: Length::Time(60.0),
        cleared_s: None,
    };
    let hold = PlanCommand::Edit(PlanEdit::Hold(1, hold));
    planning.display(hold).unwrap();
    let load = PlanCommand::Load {
        airport: "KTST".into(),
        key: "R09".into(),
        transition: None,
        activate: false,
    };
    planning.display(load).unwrap();
    planning.step();
    planning.press(Pressed::DirectTo);
    planning.direct(DirectTouch::Tab(DirectTab::Plan));
    planning.touch(Touch::Drag(-99));
    let mut offered = planning.offered();
    for _ in 0..planning.flown().plan.legs.len().saturating_sub(3) {
        planning.touch(Touch::Drag(1));
        offered.extend(planning.offered().pop());
    }
    let legs = &planning.flown().plan.legs;
    assert_eq!(offered.len(), legs.len());
    for (leg, (ident, works)) in legs.iter().zip(&offered) {
        assert_eq!(!leg.is_hold(), *works, "{ident}: {offered:?}");
    }
    let threshold = |(ident, _): &(String, bool)| ident == "RW09";
    let nth = offered.iter().position(threshold).unwrap();
    planning.touch(Touch::Drag(-99));
    for _ in 0..nth.saturating_sub(2) {
        planning.touch(Touch::Drag(1));
    }
    planning.direct(DirectTouch::Line(nth.min(2)));
    planning.direct(DirectTouch::Activate);
    assert_eq!(planning.flies(), (LegKind::DirectToPlan(nth), "RW09"));
}

/// Sec. 5.3 and 15.4.3
#[test]
fn the_nearest_airports_are_those_that_the_crew_wants_to_see() {
    let mut planning = Planning::new();
    planning.world = World::country();
    planning.press(Pressed::DirectTo);
    planning.direct(DirectTouch::Tab(DirectTab::Nearest));
    let all = planning.nearest();
    let away: Vec<_> = all.iter().map(|one| one.distance.unwrap().get()).collect();
    assert!(away.is_sorted(), "{away:?}");
    let here = planning.at();
    let first = planning
        .world
        .nearest(PointKind::Airport, here, 1)
        .remove(0);
    assert_eq!(all[0].ident.as_str(), first.ident.as_str());
    let runway_ft = |place: &NearestLine| {
        let airport = planning.world.airport(place.ident.as_str());
        let runways = airport.unwrap().runways;
        runways.iter().map(|one| one.length_ft).fold(0.0, f64::max)
    };
    let longest_ft = runway_ft(&all[0]);
    planning.want(SurfaceLimit::Any, longest_ft as u32 + 1);
    let longer = planning.nearest();
    assert!(!longer.is_empty());
    let field = |place: &NearestLine| planning.world.airport(place.ident.as_str());
    for place in &longer {
        let runways = field(place).unwrap().runways;
        assert!(runways.iter().any(|one| one.length_ft > longest_ft));
    }
    planning.want(SurfaceLimit::Water, 0);
    assert_eq!(planning.nearest(), [], "there is none in this country");
}

impl Planning {
    /// The crew sets which airports it wants to see, and looks at the nearest again.
    fn want(&mut self, surface: SurfaceLimit, length_ft: u32) {
        let mut memory = self.bench.stack.navigator().unwrap().memory();
        memory.settings.nearest.surface = surface;
        memory.settings.nearest.length_ft = length_ft;
        let unit = self.bench.stack.navigator_mut().unwrap();
        *unit = Navigator::remembered(memory, Setup::default());
        self.step();
        self.press(Pressed::DirectTo);
        self.direct(DirectTouch::Tab(DirectTab::Nearest));
    }
}
