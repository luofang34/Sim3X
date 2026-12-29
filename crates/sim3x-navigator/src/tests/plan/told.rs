//! The rows that the unit asks for.

use super::*;

#[test]
fn a_long_plan_is_told_round_what_is_in_view() {
    let many = ["KP"; PLAN_ROWS];
    let mut long = plan(&many, Some(1));
    [long.count, long.lines] = [40; 2];
    let mut bench = planning(long);
    assert_eq!(bench.unit.plan_from(), 0);
    for _ in 0..20 {
        bench.touch(Touch::Down).unwrap();
    }
    let from = bench.unit.plan_from();
    assert!(from < 20 && from + PLAN_ROWS > 23, "{from}");
    // What it has not been told yet is empty, and is no key.
    assert_eq!(idents(&bench), [""; 0]);
    assert_eq!(bench.plan(PlanTouch::Point(0)), REFUSED);
    long.from = from;
    bench.inputs.plan = Some(long);
    bench.wait(STEP_S);
    assert_eq!(idents(&bench), ["KP"; 3]);
}

/// The question whether to fly a leg names the point where it begins (sec. 4.2.1.1).
#[test]
fn the_pages_for_a_point_far_down_know_what_stands_beside_it() {
    let idents: Vec<_> = (0..40).map(|nth| format!("P{nth}")).collect();
    let idents: Vec<_> = idents.iter().map(String::as_str).collect();
    let told = |from: usize| {
        let mut long = plan(&idents[from..from + PLAN_ROWS], Some(1));
        [long.count, long.lines] = [40; 2];
        long.from = from;
        let rows = long.rows.iter_mut().flatten();
        rows.for_each(|row| row.place += from);
        long
    };
    let mut bench = planning(told(0));
    let listen = |bench: &mut Bench| {
        bench.inputs.plan = Some(told(bench.unit.plan_from()));
        bench.wait(STEP_S);
    };
    for _ in 0..20 {
        bench.touch(Touch::Down).unwrap();
    }
    listen(&mut bench);
    bench.plan(PlanTouch::Point(1)).unwrap();
    listen(&mut bench);
    bench
        .plan(PlanTouch::Waypoint(WaypointKey::Activate))
        .unwrap();
    listen(&mut bench);
    let asked = question(&bench);
    assert_eq!(asked.question, PlanQuestion::Activate(point(21, "P21")));
    assert_eq!(asked.from, Some(text("P20")));
}
