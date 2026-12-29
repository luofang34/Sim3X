//! Points along the plan (190-01004-03 Rev. P, sec. 4.2.1.4).

use super::*;

/// The keypad for a point beside that at `place`.
fn opened(place: usize) -> Bench {
    let mut bench = planning(plan(&["KA", "KB", "KC"], Some(1)));
    bench.plan(PlanTouch::Point(place)).unwrap();
    bench.of_point(WaypointKey::AlongTrack).unwrap();
    bench
}

fn along(bench: &Bench) -> AlongTrack {
    match page(bench) {
        PlanPageView::Number(PlanNumber::AlongTrack(along), _) => along,
        page => panic!("{page:?}"),
    }
}

fn entered(bench: &mut Bench, digits: &[u8]) -> Result<Option<PlanRequest>, Refused> {
    bench.digits(digits);
    bench.touch(Touch::Enter)?;
    Ok(bench.unit.take_request())
}

// Fig. 4-16.
#[test]
fn a_point_is_put_before_or_behind_another_on_the_way() {
    let mut bench = opened(1);
    assert!(along(&bench).is_before);
    assert_eq!(bench.view().left.back, Some(BackKey::Back));
    let asked = entered(&mut bench, &[4]);
    let of = point(1, "KB");
    assert_eq!(asked, Ok(Some(PlanRequest::AlongTrack(of, -4))));
    assert_eq!(idents(&bench), ["KA", "KB", "KC"]);

    // What is entered stays while the other side is chosen.
    let mut bench = opened(1);
    bench.digits(&[1, 2]);
    bench.plan(PlanTouch::Mode).unwrap();
    assert_eq!(along(&bench).mode(), "After");
    let asked = entered(&mut bench, &[0]);
    assert_eq!(asked, Ok(Some(PlanRequest::AlongTrack(of, 120))));
}

#[test]
fn nothing_lies_before_the_first_point() {
    let mut bench = opened(0);
    assert!(!along(&bench).is_before);
    assert_eq!(bench.plan(PlanTouch::Mode), REFUSED);
    let asked = entered(&mut bench, &[7]);
    let first = PlanRequest::AlongTrack(point(0, "KA"), 7);
    assert_eq!(asked, Ok(Some(first)));
}

#[test]
fn it_lies_one_to_200_miles_away() {
    for (digits, is_right) in [
        (&[][..], false),
        (&[0], false),
        (&[1], true),
        (&[2, 0, 0], true),
        (&[2, 0, 1], false),
    ] {
        let mut bench = opened(1);
        let asked = entered(&mut bench, digits);
        assert_eq!(asked.is_ok(), is_right, "{digits:?}");
        let notice = (!is_right).then_some(Notice::NotPossible);
        assert_eq!(bench.view().notice, notice, "{digits:?}");
    }
}

/// The crew takes it out and puts in another: nothing is changed at it, and it is no waypoint of a
/// database.
#[test]
fn it_is_held_at_and_taken_out_but_not_looked_up() {
    let mut with_one = plan(&["KA", "KB -4", "KB"], Some(1));
    if let Some(row) = &mut with_one.rows[1] {
        row.kind = RowKind::AlongTrack;
    }
    let mut bench = planning(with_one);
    bench.plan(PlanTouch::Point(1)).unwrap();
    let PlanPageView::Options(options) = page(&bench) else {
        panic!("{:?}", page(&bench));
    };
    for (key, works) in options.keys.into_iter().flatten() {
        let is_of_waypoint = matches!(
            key,
            WaypointKey::LoadAirway | WaypointKey::Info | WaypointKey::AlongTrack
        );
        assert_eq!(works, !is_of_waypoint, "{key:?}");
    }
    bench.of_point(WaypointKey::Remove).unwrap();
    let removes = PlanQuestion::Remove(point(1, "KB -4"));
    assert_eq!(question(&bench).question, removes);
}
