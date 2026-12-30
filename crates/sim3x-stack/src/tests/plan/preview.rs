//! The pictures of the plan and of an airway (190-01004-03 Rev. P, sec. 4.2.2 and 4.3.9.1).

use std::string::String;

use sim3x_avionics::navdata::Ident;
use sim3x_avionics::suite::fms::ParallelTrack;
use sim3x_navigator::{
    AirwayChoice, AirwayTouch, MapRange, PREVIEW_CORNERS, PageAnswer, Preview, PreviewCorner,
    PreviewMark, PreviewTouch,
};

use super::*;

impl Planning {
    fn look(&mut self) -> Preview {
        self.plan(PlanTouch::Menu);
        self.plan(PlanTouch::Key(PlanKey::Preview));
        self.preview()
    }

    /// The picture that the unit was told last.
    pub(super) fn preview(&self) -> Preview {
        match self.bench.told.navigator.page {
            Some(PageAnswer::Preview(told)) => told,
            other => panic!("{other:?}"),
        }
    }
}

fn marks(preview: &Preview) -> Vec<PreviewMark> {
    preview.map.marks.into_iter().flatten().collect()
}

fn corners(preview: &Preview) -> Vec<PreviewCorner> {
    preview.map.corners.into_iter().flatten().collect()
}

fn mark(preview: &Preview, ident: &str) -> PreviewMark {
    let all = marks(preview);
    let found = all.iter().find(|mark| mark.point.ident.as_str() == ident);
    *found.unwrap()
}

/// How far two places on the map are apart, nautical miles.
fn far(preview: &Preview, [from, to]: [[f32; 2]; 2]) -> f64 {
    let lengths = (from[0] - to[0]).hypot(from[1] - to[1]);
    f64::from(lengths) * preview.map.range.nautical_miles()
}

/// ALPHA lies 30 miles west of the airport and BRAVO 20; KFAR is 60 miles north.
#[test]
fn all_of_the_plan_is_on_the_map_with_north_at_its_top() {
    let mut planning = Planning::with(&["ALPHA", "KTST", "KFAR"]);
    let preview = planning.look();
    let idents: Vec<_> = preview.rows.iter().flatten().collect();
    assert_eq!(idents.len(), 3);
    let [alpha, field, north] = ["ALPHA", "KTST", "KFAR"].map(|ident| mark(&preview, ident).at);
    assert!(alpha[0] < field[0] && (alpha[1] - field[1]).abs() < 0.05);
    assert!(north[1] > field[1] && (north[0] - field[0]).abs() < 0.05);
    assert!((far(&preview, [alpha, field]) - 30.0).abs() < 0.2);
    assert!((far(&preview, [north, field]) - 60.0).abs() < 0.2);
    // The middle of the way is that of the map, which has no shorter scale for all of it.
    assert!((alpha[0] + field[0]).abs() < 0.05 && (north[1] + field[1]).abs() < 0.05);
    let [wide, high] = preview.of.window();
    let half = |mark: &PreviewMark| mark.at[0].abs() < wide / 2.0 && mark.at[1].abs() < high / 2.0;
    assert!(marks(&preview).iter().all(half));
    assert_eq!(preview.map.range.as_str(), "25 NM");
}

#[test]
fn the_leg_that_is_flown_stands_out_and_the_aircraft_is_there() {
    let mut planning = Planning::with(&["ALPHA", "KTST", "KFAR"]);
    planning.display(PlanCommand::ActivateLeg(2)).unwrap();
    planning.step();
    let preview = planning.look();
    let active: Vec<_> = preview
        .rows
        .iter()
        .flatten()
        .map(|row| row.is_active)
        .collect();
    assert_eq!(active, [false, false, true]);
    assert_eq!(marks(&preview)[0].point.ident.as_str(), "KFAR");
    let flown: Vec<_> = corners(&preview)
        .into_iter()
        .filter(|to| to.is_active)
        .collect();
    let far_field = mark(&preview, "KFAR").at;
    assert!(far(&preview, [flown.last().unwrap().at, far_field]) < 1.0);
    let others = corners(&preview).into_iter().filter(|to| !to.is_active);
    assert!(others.count() >= 2);
    let (at, track) = preview.map.aircraft.unwrap();
    let fix = planning.bench.readings.navigator.fix.unwrap();
    assert!((track.unwrap().get() - fix.track_deg).abs() < 1e-6);
    let field = mark(&preview, "KTST").at;
    let apart = fix.at.distance_nm(planning.named("KTST").at);
    assert!((far(&preview, [at, field]) - apart).abs() < 0.3);
}

/// What cannot be seen on a map with a shorter scale takes no room. Here the middle of the way
/// lies on its second leg.
#[test]
fn a_shorter_scale_leaves_out_what_lies_beside_the_map() {
    let mut planning = Planning::with(&["ALPHA", "BRAVO", "KTST"]);
    let whole = planning.look();
    assert_eq!(whole.map.range.as_str(), "10 NM");
    // Table 8-2.
    for range in ["7.5 NM", "5 NM", "4 NM", "2.5 NM", "1.5 NM", "1 NM"] {
        planning.plan(PlanTouch::Preview(PreviewTouch::In));
        assert_eq!(planning.preview().map.range.as_str(), range);
    }
    let near = planning.preview();
    assert_eq!(near.rows, whole.rows);
    assert!(marks(&near).len() < marks(&whole).len());
    let [wide, high] = near.of.window();
    let is_seen = |[from, to]: [[f32; 2]; 2]| {
        from[0].min(to[0]) <= wide / 2.0
            && from[0].max(to[0]) >= -wide / 2.0
            && from[1].min(to[1]) <= high / 2.0
            && from[1].max(to[1]) >= -high / 2.0
    };
    let all = corners(&near);
    assert!(all.len() >= 2 && all.len() < corners(&whole).len());
    let mut pieces = all.iter().zip(&all[1..]).filter(|(_, to)| !to.begins);
    assert!(pieces.all(|(from, to)| is_seen([from.at, to.at])));
}

// Fig. 4-26.
#[test]
fn an_airway_is_seen_before_it_is_in_the_plan() {
    let mut planning = Planning::over(&["KTST", "CHARL", "KFAR"]);
    planning.show(1);
    planning.plan(PlanTouch::Waypoint(WaypointKey::LoadAirway));
    planning.take("V1");
    planning.take("TSV");
    planning.airway(AirwayTouch::Preview);
    let preview = planning.preview();
    let rows = preview.rows.iter().flatten();
    let rows: Vec<String> = rows.map(|row| row.ident.as_str().to_owned()).collect();
    assert_eq!(rows, ["CHARL", "BRAVO", "TSV"]);
    assert_eq!(corners(&preview).len(), 4, "two lines");
    assert!(corners(&preview).iter().all(|corner| !corner.is_active));
    assert_eq!(preview.map.aircraft, None);
    assert_eq!(planning.idents(), ["KTST", "CHARL", "KFAR"]);
    planning.airway(AirwayTouch::Load);
    assert_eq!(planning.idents(), ["KTST", "CHARL", "BRAVO", "TSV", "KFAR"]);
}

#[test]
fn the_picture_of_another_airway_has_its_own_points() {
    let mut planning = Planning::over(&["KTST", "CHARL", "KFAR"]);
    planning.show(1);
    planning.plan(PlanTouch::Waypoint(WaypointKey::LoadAirway));
    planning.take("V1");
    planning.take("TSV");
    planning.airway(AirwayTouch::Preview);
    assert_eq!(planning.preview().count, 3);
    planning.touch(Touch::Back);
    planning.airway(AirwayTouch::Choose(AirwayChoice::Exit));
    planning.take("BRAVO");
    planning.airway(AirwayTouch::Preview);
    assert_eq!(planning.preview().count, 2);
}

/// There is more of this way than the unit has room for.
#[test]
fn the_leg_that_is_flown_is_there_whatever_else_is_missing() {
    let there_and_back: Vec<_> = ["ALPHA", "KFAR"].into_iter().cycle().take(60).collect();
    let mut planning = Planning::with(&there_and_back);
    planning.display(PlanCommand::ActivateLeg(59)).unwrap();
    planning.step();
    let corners = corners(&planning.look());
    assert_eq!(corners.len(), PREVIEW_CORNERS);
    assert!(corners.iter().any(|corner| corner.is_active));
}

/// A hold and the bends between the legs are drawn as they are flown.
#[test]
fn a_hold_is_drawn_round_its_waypoint() {
    let mut planning = Planning::with(&["KTST", "BRAVO", "ALPHA"]);
    let straight = corners(&planning.look()).len();
    let hold = CrewHold {
        inbound_deg: 270.0,
        turn: Side::Right,
        length: Length::Distance(6.0),
        cleared_s: None,
    };
    let hold = PlanCommand::Edit(PlanEdit::Hold(1, hold));
    planning.display(hold).unwrap();
    planning.step();
    let preview = planning.preview();
    assert!(
        corners(&preview).len() > straight + 6,
        "{:?}",
        corners(&preview)
    );
    let marks = marks(&preview);
    let at_bravo = marks
        .iter()
        .filter(|mark| mark.point.ident.as_str() == "BRAVO");
    assert_eq!(at_bravo.count(), 1);
}

#[test]
fn a_point_that_is_passed_twice_is_on_the_map_once() {
    let mut planning = Planning::with(&["KTST", "BRAVO", "KFAR", "BRAVO", "KTST"]);
    let preview = planning.look();
    assert_eq!(preview.count, 5, "the list has it twice");
    let marks = marks(&preview);
    let mut idents: Vec<_> = marks.iter().map(|mark| mark.point.ident.as_str()).collect();
    idents.sort_unstable();
    assert_eq!(idents, ["BRAVO", "KFAR", "KTST"]);
}

#[test]
fn two_points_with_one_name_are_both_on_the_map() {
    let mut planning = Planning::with(&["KTST", "BRAVO"]);
    let here = planning.at();
    let [bravo, mut far] =
        ["BRAVO", "KFAR"].map(|ident| planning.world.named(ident, here).remove(0));
    far.ident = bravo.ident;
    let insert = PlanEdit::Insert(2, far.into());
    planning.display(PlanCommand::Edit(insert)).unwrap();
    let marks = marks(&planning.look());
    let named = marks
        .iter()
        .filter(|mark| mark.point.ident.as_str() == "BRAVO");
    assert_eq!(named.count(), 2);
}

/// It is longer than the longest scale can show.
#[test]
fn the_longest_scale_is_taken_for_a_plan_round_the_world() {
    let mut planning = Planning::with(&["KTST", "KFAR"]);
    let far = NavPoint {
        ident: Ident::new("AWAY").unwrap(),
        at: planning.at().moved(40.0, 8_000.0),
        ..planning.named("KFAR")
    };
    let add = PlanCommand::Edit(PlanEdit::Insert(2, far.into()));
    planning.display(add).unwrap();
    planning.step();
    let longest = MapRange::all().last();
    assert_eq!(Some(planning.look().map.range), longest);
}

/// The picture that is shown now, and as it is without a map that was drawn before.
fn shown_and_new(planning: &mut Planning) -> [Preview; 2] {
    let stack = &planning.bench.stack;
    let (suite, world) = (&planning.bench.suite, &planning.world);
    let mut without = Stations::default();
    [&mut planning.stations, &mut without]
        .map(|stations| stations.preview(stack, suite, world).unwrap())
}

#[test]
fn only_the_aircraft_moves_on_the_map_while_it_flies_on() {
    let mut planning = Planning::with(&["ALPHA", "KTST", "KFAR"]);
    planning.look();
    let begun = planning.stations.map.clone();
    let mut before = None;
    for _ in 0..20 {
        let fix = planning.bench.readings.navigator.fix.as_mut().unwrap();
        fix.at = fix.at.moved(fix.track_deg, 0.01);
        planning.step();
        let [shown, new] = shown_and_new(&mut planning);
        assert_eq!(shown, new);
        assert!(planning.stations.map.is_that_of(&begun));
        assert_ne!(before.replace(shown.map.aircraft), Some(shown.map.aircraft));
    }
}

#[test]
fn a_map_that_is_no_longer_right_is_drawn_again_in_the_same_step() {
    type Change = fn(&mut Planning);
    let changes: [(&str, Change); 5] = [
        ("a shorter scale", |planning| {
            planning.plan(PlanTouch::Preview(PreviewTouch::In));
        }),
        ("another leg flown", |planning| {
            planning.display(PlanCommand::ActivateLeg(1)).unwrap();
        }),
        ("a leg less", |planning| {
            let less = PlanCommand::Edit(PlanEdit::Remove(0));
            planning.display(less).unwrap();
        }),
        ("a leg more", |planning| {
            let more = planning.named("BRAVO");
            let more = PlanCommand::Edit(PlanEdit::Insert(1, more.into()));
            planning.display(more).unwrap();
        }),
        ("beside the plan", |planning| {
            let track = ParallelTrack {
                side: Side::Left,
                nm: 5.0,
            };
            let track = PlanCommand::Parallel(Some(track));
            planning.display(track).unwrap();
        }),
    ];
    for (told, change) in changes {
        let mut planning = Planning::with(&["ALPHA", "KTST", "KFAR"]);
        planning.display(PlanCommand::ActivateLeg(2)).unwrap();
        planning.step();
        planning.look();
        let [begun, _] = shown_and_new(&mut planning);
        let drawn = planning.stations.map.clone();
        change(&mut planning);
        let [shown, new] = shown_and_new(&mut planning);
        assert_eq!(shown, new, "{told}");
        assert_ne!(shown.map, begun.map, "{told}");
        assert!(!planning.stations.map.is_that_of(&drawn), "{told}");
    }
}

/// The legs behind the one that is flown stay as they were.
#[test]
fn a_held_course_that_is_turned_is_turned_on_the_map() {
    let mut planning = Planning::with(&["ALPHA", "KTST", "KFAR"]);
    let hold = |course_deg| PlanCommand::Obs(Some(course_deg));
    planning.display(hold(40.0)).unwrap();
    planning.step();
    planning.look();
    let [begun, _] = shown_and_new(&mut planning);
    planning.display(hold(80.0)).unwrap();
    planning.step();
    let [shown, new] = shown_and_new(&mut planning);
    assert_eq!(shown, new);
    assert_ne!(shown.map.corners, begun.map.corners);
}

/// The leg that is flown stays as it was, and so do all the points.
#[test]
fn the_turns_ahead_are_wider_on_the_map_of_a_faster_aircraft() {
    let mut planning = Planning::with(&["ALPHA", "BRAVO", "KTST", "KFAR"]);
    planning.look();
    let [begun, _] = shown_and_new(&mut planning);
    let air = planning.bench.readings.air.as_mut().unwrap();
    air.ias_kt += 60.0;
    planning.step();
    let [shown, new] = shown_and_new(&mut planning);
    assert_eq!(shown, new);
    assert_eq!(shown.map.marks, begun.map.marks);
    assert_ne!(shown.map.corners, begun.map.corners);
}

/// Nobody flies along the airway yet, so it is no part of the avionics.
#[test]
fn the_map_of_an_airway_stays_too_and_is_not_that_of_the_plan() {
    let mut planning = Planning::over(&["KTST", "CHARL", "KFAR"]);
    planning.look();
    let of_plan = planning.stations.map.clone();
    planning.touch(Touch::Back);
    planning.show(1);
    planning.plan(PlanTouch::Waypoint(WaypointKey::LoadAirway));
    planning.take("V1");
    planning.take("TSV");
    planning.airway(AirwayTouch::Preview);
    let drawn = planning.stations.map.clone();
    assert!(!drawn.is_that_of(&of_plan));
    planning.step();
    let [shown, new] = shown_and_new(&mut planning);
    assert_eq!(shown, new);
    assert!(planning.stations.map.is_that_of(&drawn));
}
