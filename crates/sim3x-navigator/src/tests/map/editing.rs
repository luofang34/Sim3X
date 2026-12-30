//! The plan that the crew changes on the map (190-01004-03 Rev. P, "Graphically Edit Flight Plan
//! Mode").

use super::*;
use crate::tests::plan::place;

const FROM: [f64; 2] = [40.0, -75.0];
const TO: [f64; 2] = [40.2, -75.3];
const FAR: [f64; 2] = [41.0, -76.0];

fn spot([latitude, longitude]: [f64; 2]) -> Spot {
    Spot {
        latitude: Latitude::new(latitude).unwrap(),
        longitude: Longitude::new(longitude).unwrap(),
    }
}

fn edit(bench: &mut Bench, touch: EditTouch) -> Result<(), Refused> {
    bench.touch(Touch::Map(MapTouch::Edit(touch)))
}

/// A unit whose crew has moved the map to `FAR` and begins to change the plan there.
fn editing() -> Bench {
    let mut bench = mapping();
    for touch in [PanTouch::Move(spot(FAR)), PanTouch::EditPlan] {
        bench.touch(Touch::Map(MapTouch::Pan(touch))).unwrap();
    }
    bench
}

fn view(bench: &Bench) -> EditView {
    shown(bench).edit.unwrap()
}

fn back(bench: &Bench) -> &'static str {
    bench.view().left.back.unwrap().as_str()
}

/// What somebody tells a unit that asks, of a plan of the waypoints `names` that nobody has
/// changed yet.
fn answer(bench: &Bench, names: &[&str]) -> PlanInChange {
    let last = names.len().saturating_sub(NAMED - 1).max(1);
    let mut named = names.iter().take(1).chain(names.iter().skip(last));
    PlanInChange {
        asked: bench.unit.asks_edited().unwrap(),
        is_held: false,
        count: names.len(),
        names: core::array::from_fn(|_| {
            let name = named.next().copied().unwrap_or_default();
            PointName::new(name).unwrap()
        }),
        is_changed: false,
        has_way_back: false,
        offered: None,
    }
}

fn tell(bench: &mut Bench, answer: PlanInChange) {
    bench.inputs.page = Some(PageAnswer::Edited(answer));
    bench.wait(STEP_S);
}

/// The finger that comes down at `FROM` has hold of something of the plan there, or not.
fn hold(bench: &mut Bench, is_held: bool) {
    edit(bench, EditTouch::Hold(spot(FROM))).unwrap();
    let held = PlanInChange {
        is_held,
        ..answer(bench, &["KTST", "ALPHA"])
    };
    tell(bench, held);
}

fn pull(bench: &mut Bench, to: [f64; 2]) {
    let [to, centre] = [spot(to), spot(TO)];
    edit(bench, EditTouch::Pull { to, centre }).unwrap();
}

fn asked(bench: &mut Bench) -> Option<EditRequest> {
    bench.unit.take_request().map(|request| match request {
        PlanRequest::OnMap(request) => request,
        request => panic!("{request:?}"),
    })
}

// Fig. 8-42 and 8-43
#[test]
fn the_plan_is_changed_where_the_map_was_moved_to() {
    let mut bench = editing();
    assert!(bench.unit.edits_on_map());
    let page = shown(&bench);
    assert_eq!(page.pan, None);
    assert_eq!(page.looks.unwrap().centre, spot(FAR));
    assert!(page.corners.iter().all(Option::is_none));
    assert_eq!(bench.view().left.key, Some(LeftKey::Menu));
    let zoom_keys = Right::Zoom {
        closer: true,
        farther: true,
    };
    assert_eq!(bench.view().right, zoom_keys);
    let sight = bench.unit.map_sight().unwrap();
    assert_eq!(sight.centre, spot(FAR));
    // The menu leads back to it, and meanwhile the changes are not lost.
    touch(&mut bench, MapTouch::Menu).unwrap();
    assert!(bench.unit.edits_on_map());
    assert_eq!(bench.unit.asks_edited(), None);
    bench.touch(Touch::Back).unwrap();
    assert!(shown(&bench).edit.is_some());
    // 'Cancel' ends it at the map with the aircraft.
    assert_eq!(back(&bench), "Cancel");
    bench.touch(Touch::Back).unwrap();
    assert!(!bench.unit.edits_on_map());
    let page = shown(&bench);
    assert_eq!((page.pan, page.edit), (None, None));
    assert_eq!(asked(&mut bench), None);
}

// Fig. 8-43, 8-44 and 8-46
#[test]
fn the_first_waypoint_and_the_last_ones_stand_over_the_map() {
    let mut bench = editing();
    assert_eq!(view(&bench).names, [None; NAMED]);
    let all = ["KTST", "ALPHA", "BRAVO", "CHARL", "DELTA"];
    for (count, names, has_more) in [
        (0, &[][..], false),
        (1, &["KTST"], false),
        (4, &["KTST", "ALPHA", "BRAVO", "CHARL"], false),
        (5, &["KTST", "BRAVO", "CHARL", "DELTA"], true),
    ] {
        let told = answer(&bench, &all[..count]);
        tell(&mut bench, told);
        let shown = view(&bench);
        let letters = shown.names.iter().flatten().map(PointName::as_str);
        assert_eq!(letters.collect::<std::vec::Vec<_>>(), names);
        assert_eq!(shown.has_more, has_more);
    }
}

// Sec. 8.3.3.1, step 2
#[test]
fn what_of_the_plan_lies_under_the_finger_goes_with_it() {
    let mut bench = editing();
    hold(&mut bench, true);
    assert_eq!(view(&bench).pulled, None, "it has not moved yet");
    for to in [FAR, TO] {
        pull(&mut bench, to);
        assert_eq!(view(&bench).pulled, Some(spot(to)));
        assert_eq!(shown(&bench).looks.unwrap().centre, spot(FAR));
    }
    edit(&mut bench, EditTouch::Drop).unwrap();
    assert_eq!(view(&bench).pulled, None);
    let Some(EditRequest::Pull(from, to)) = asked(&mut bench) else {
        panic!("nothing was asked");
    };
    assert_eq!([from.at, to.at], [spot(FROM), spot(TO)]);
    // What lies as near counts as for the pointer of a map that is moved.
    let range_nm = shown(&bench).range.nautical_miles();
    assert!((to.within_nm - range_nm * 0.4).abs() < 1e-9);
    assert_eq!(to.shows, shown(&bench).shows);
}

// Assumed
#[test]
fn a_finger_that_has_hold_of_nothing_moves_the_map() {
    let mut bench = editing();
    hold(&mut bench, false);
    pull(&mut bench, FROM);
    assert_eq!(view(&bench).pulled, None);
    assert_eq!(shown(&bench).looks.unwrap().centre, spot(TO));
    edit(&mut bench, EditTouch::Drop).unwrap();
    assert_eq!(asked(&mut bench), None);
}

#[test]
fn a_finger_that_goes_away_does_nothing() {
    let mut bench = editing();
    hold(&mut bench, true);
    pull(&mut bench, TO);
    edit(&mut bench, EditTouch::LetGo).unwrap();
    assert_eq!(view(&bench).pulled, None);
    edit(&mut bench, EditTouch::Drop).unwrap();
    assert_eq!(asked(&mut bench), None);
}

// Sec. 8.3.3.2, step 2
#[test]
fn a_touch_brings_what_lies_there_to_the_end_of_the_plan() {
    let mut bench = editing();
    edit(&mut bench, EditTouch::Hold(spot(TO))).unwrap();
    edit(&mut bench, EditTouch::Enter(spot(TO))).unwrap();
    let Some(EditRequest::Enter(there)) = asked(&mut bench) else {
        panic!("nothing was asked");
    };
    assert_eq!((there.at, there.nth), (spot(TO), 0));
}

// Fig. 8-46
#[test]
fn of_several_waypoints_the_crew_says_which_it_means() {
    let mut bench = editing();
    let told = answer(&bench, &["KTST"]);
    let mut waypoints = [None; OFFERED];
    for (slot, ident) in waypoints.iter_mut().zip(["KGFL", "GFL"]) {
        *slot = Some(place(ident, "NEAR").waypoint);
    }
    let offered = Offered {
        at: spot(TO),
        waypoints,
    };
    let choose = |bench: &mut Bench, nth: usize| edit(bench, EditTouch::Choose(nth));
    tell(&mut bench, told);
    assert_eq!(choose(&mut bench, 0), REFUSED);
    tell(
        &mut bench,
        PlanInChange {
            offered: Some(offered),
            ..told
        },
    );
    assert_eq!(view(&bench).offered, Some(offered));
    assert_eq!(choose(&mut bench, 2), REFUSED);
    choose(&mut bench, 1).unwrap();
    assert_eq!(asked(&mut bench), Some(EditRequest::Choose(1)));
}

// Fig. 8-43 and 8-44
#[test]
fn undo_and_done_work_once_something_is_changed() {
    let mut bench = editing();
    let told = answer(&bench, &["KTST"]);
    tell(&mut bench, told);
    for touch in [EditTouch::Undo, EditTouch::Done] {
        assert_eq!(edit(&mut bench, touch), REFUSED);
    }
    let shown_keys = |bench: &Bench| [view(bench).has_way_back, view(bench).is_changed];
    assert_eq!(shown_keys(&bench), [false; 2]);
    let changed = PlanInChange {
        is_changed: true,
        has_way_back: true,
        ..told
    };
    tell(&mut bench, changed);
    assert_eq!(shown_keys(&bench), [true; 2]);
    assert_eq!(back(&bench), "Back");
    edit(&mut bench, EditTouch::Undo).unwrap();
    assert_eq!(asked(&mut bench), Some(EditRequest::Undo));
    assert!(bench.unit.edits_on_map());
    edit(&mut bench, EditTouch::Done).unwrap();
    assert_eq!(asked(&mut bench), Some(EditRequest::Done));
    assert!(!bench.unit.edits_on_map());
    assert_eq!(shown(&bench).pan, None);
}

#[test]
fn a_touch_that_nobody_has_carried_out_yet_is_not_lost_to_the_next() {
    let mut bench = editing();
    edit(&mut bench, EditTouch::Enter(spot(TO))).unwrap();
    let next = edit(&mut bench, EditTouch::Enter(spot(FROM)));
    assert_eq!(next, REFUSED);
    let Some(EditRequest::Enter(there)) = asked(&mut bench) else {
        panic!("nothing was asked");
    };
    assert_eq!(there.at, spot(TO));
}
