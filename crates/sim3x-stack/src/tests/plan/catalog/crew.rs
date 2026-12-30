//! What becomes of the plans when the crew changes a waypoint of its own (190-01004-03 Rev. P,
//! sec. 7.7.3 and 7.7.4).

use sim3x_navigator::{InfoKey, InfoTouch, PlacedBy, UserNumber, UserTouch};

use super::*;

impl Planning {
    /// With a waypoint of the crew in the plan that is flown, in one of the display's memory and
    /// in one of the navigator's.
    fn with_dock_in_every_plan() -> Self {
        let mut planning = Self::with(&["KTST"]);
        let own = point("DOCK", PointKind::User, 90.0, 10.0);
        let store = UserCommand::Store(own.clone().into());
        planning.display(PlanCommand::User(store)).unwrap();
        let end = PlanEdit::Insert(1, own.into());
        planning.display(PlanCommand::Edit(end)).unwrap();
        planning
            .display(PlanCommand::Stored(StoredCommand::Save(None)))
            .unwrap();
        planning.step();
        planning.store();
        // To the Home page.
        planning.touch(Touch::Back);
        planning.touch(Touch::Back);
        planning
    }

    /// The last point of the plan that is flown, of the display's stored one and of the
    /// navigator's.
    fn ends(&self) -> [NavPoint; 3] {
        let fms = &self.bench.suite.fms;
        let own = self.bench.stack.stored_plans().unwrap();
        let plans = [
            &fms.navigator.flown.plan,
            &fms.stored[0],
            own.plan(1).unwrap(),
        ];
        plans.map(|plan| plan.points().last().unwrap().clone())
    }

    /// Opens the page of the one with that name.
    fn page_of(&mut self, name: &str) {
        self.info_page(InfoKey::User);
        self.touch(Touch::Info(InfoTouch::Waypoint));
        self.enter(name);
    }
}

#[test]
fn a_change_at_either_unit_reaches_every_plan() {
    let mut planning = Planning::with_dock_in_every_plan();
    let is_so = |planning: &Planning, name: &str, at: LatLon| {
        let ends = planning.ends();
        ends.iter()
            .all(|end| end.ident == name && end.at.distance_nm(at) < 0.02)
    };
    let before = point("DOCK", PointKind::User, 90.0, 10.0);
    assert!(is_so(&planning, "DOCK", before.at), "{:?}", planning.ends());

    // At the navigator: another name and another place.
    planning.page_of("DOCK");
    planning.user(UserTouch::Edit);
    planning.user(UserTouch::Name);
    planning.enter("PIER");
    planning.user(UserTouch::Place);
    planning.user(UserTouch::By(PlacedBy::Distance));
    planning.type_in(UserNumber::Distance, "7.5");
    planning.touch(Touch::Back);
    planning.user(UserTouch::Store);
    assert!(planning.crew("DOCK").is_none());
    let pier = planning.crew("PIER").unwrap().clone();
    assert!(pier.at.distance_nm(before.at) > 1.0, "{pier:?}");
    assert!(is_so(&planning, "PIER", pier.at), "{:?}", planning.ends());

    // At the display.
    let quay = point("QUAY", PointKind::User, 90.0, 12.0);
    let change = UserCommand::Change("PIER".into(), quay.clone().into());
    planning.display(PlanCommand::User(change)).unwrap();
    planning.step();
    assert!(is_so(&planning, "QUAY", quay.at), "{:?}", planning.ends());
}

/// The guide tells nothing of a plan with a waypoint that is taken out. It keeps the place, as at
/// the display.
#[test]
fn a_plan_keeps_the_place_of_a_waypoint_that_is_taken_out() {
    for at_the_navigator in [true, false] {
        let mut planning = Planning::with_dock_in_every_plan();
        let before = planning.ends();
        if at_the_navigator {
            planning.page_of("DOCK");
            planning.user(UserTouch::Delete);
            planning.user(UserTouch::Accept);
        } else {
            let delete = UserCommand::Delete("DOCK".into());
            planning.display(PlanCommand::User(delete)).unwrap();
            planning.step();
        }
        assert!(planning.crew("DOCK").is_none());
        assert_eq!(planning.ends(), before);
    }
}
