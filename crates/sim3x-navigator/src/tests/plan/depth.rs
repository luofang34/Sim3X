//! The way back from the page that lies deepest.

use super::catalog::changing;
use super::user::{own, stored};
use super::*;

impl Bench {
    /// From the keypad for an identifier to the list of the waypoints with a part of a name.
    fn found_by_name(&mut self) {
        self.plan(PlanTouch::Find).unwrap();
        let by_name = PlanTouch::FindIn(WaypointSource::Name);
        self.plan(by_name).unwrap();
        self.touch(Touch::Sign('A')).unwrap();
        self.touch(Touch::Enter).unwrap();
    }
}

/// Every page that can be opened on the way to the last one leads back to the one before it.
#[test]
fn the_longest_way_down_leads_all_the_way_back() {
    let mut bench = changing();
    let active = bench.inputs.catalog.as_mut().unwrap();
    let row = active.listed.as_mut().unwrap().plan.rows[1].as_mut();
    let row = row.unwrap();
    row.kind = RowKind::Waypoint(WaypointKind::User);
    row.waypoint = Some(own("KX").waypoint);
    bench.wait(STEP_S);
    bench.plan(PlanTouch::Point(1)).unwrap();
    bench.of_point(WaypointKey::Info).unwrap();
    bench.inputs.facts = Some(Facts {
        place: own("KX"),
        ..stored()
    });
    bench.told_of_user();
    bench.user(UserTouch::Edit).unwrap();
    bench.told_of_user();
    bench.user(UserTouch::Place).unwrap();
    bench.told_of_user();
    bench.user(UserTouch::From(0)).unwrap();
    bench.found_by_name();
    bench.press(Key::DirectTo).unwrap();
    let direct = PlanTouch::Direct(DirectTouch::Waypoint);
    bench.plan(direct).unwrap();
    bench.found_by_name();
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
    assert_eq!(back, 22);
}
