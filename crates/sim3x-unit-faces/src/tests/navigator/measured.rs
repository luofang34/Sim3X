//! The units behind the figures.

use sim3x_navigator::{
    HomeKey, NearestKey, NearestList, NearestTouch, PlanColumn, PlanKey, PlanTouch, Touch,
    UtilityTouch, WaypointKind,
};

use super::super::ink::{Ink, Word};
use super::banner::in_plan;
use super::bench::Bench;
use super::planning::{planning, press, then};
use super::{air, descent, faces, figures, fuel_plan, prediction, shots, trip_plan};

/// What is lettered on the page, a unit apart from its figures.
fn lettered(bench: &Bench) -> Vec<Word> {
    Ink::of(&bench.picture(&mut faces())).words
}

fn behind(touches: &[Touch]) -> Bench {
    let mut bench = Bench::new();
    for touch in touches {
        press(&mut bench, *touch);
    }
    bench
}

/// The keypad for the fuel on board.
fn fuel() -> Bench {
    let mut bench = Bench::new();
    bench.start_again();
    for touch in [Touch::Anywhere, Touch::Continue, Touch::FuelOnBoard] {
        press(&mut bench, touch);
    }
    bench
}

/// Fig. 1-22, 4-51, 4-53, 4-70, 6-7, 12-5, 14-5, 14-14, 14-21, 14-22, 14-27, 14-28, 14-30, 14-37,
/// 14-40 and 14-42: in a list, in a field, on a key, on a map and on a keypad.
#[test]
fn a_unit_stands_in_smaller_letters_on_the_line_of_its_figures() {
    let airports = NearestKey::Waypoints(NearestList::Kind(WaypointKind::Airport));
    let mut on_key = planning();
    press(&mut on_key, Touch::Plan(PlanTouch::Menu));
    let mut map = on_key.clone();
    press(
        &mut on_key,
        Touch::Plan(PlanTouch::Key(PlanKey::ParallelTrack)),
    );
    press(&mut map, Touch::Plan(PlanTouch::Key(PlanKey::Preview)));
    let nearest = behind(&[
        Touch::Home(HomeKey::Nearest),
        Touch::Nearest(NearestTouch::Menu(airports)),
    ]);
    let heights = figures::showing([PlanColumn::Altitude, PlanColumn::SafeAltitude]);
    let fields = behind(&[Touch::Home(HomeKey::DefaultNavigation)]);
    let [fuel_worked_out, trip_worked_out] = [fuel_plan::entered(), trip_plan::entered()]
        .map(|bench| then(bench, &[Touch::Utility(UtilityTouch::Compute)]));
    for (name, bench, units) in [
        ("plan", planning(), &[" NM"][..]),
        ("leg", in_plan(0), &["FT"]),
        ("heights", heights, &[" FT"]),
        ("nearest", nearest, &[" NM", " FT"]),
        ("fields", fields, &[" NM", " KT"]),
        ("key", on_key, &[" NM"]),
        ("map", map, &[" NM"]),
        ("air", air::told(), &[" FT", " KT", "C"]),
        ("worked out", air::worked_out(air::told()), &[" FT", " KT"]),
        ("setting", air::untouched_setting(), &[" IN"]),
        ("fuel", fuel(), &[" GAL"]),
        ("descent", descent::begun(), &[" FT", " FPM", " NM"]),
        ("arrival", prediction::begun(), &[" UTC"]),
        ("fuel plan", fuel_plan::entered(), &[" LB", " LB/HR", " KT"]),
        (
            "fuel plan worked out",
            fuel_worked_out,
            &[" LB", " NM", " NM/LB"],
        ),
        ("trip", trip_plan::entered(), &[" UTC", " KT"]),
        ("trip worked out", trip_worked_out, &[" NM", " FT", " UTC"]),
    ] {
        let words = lettered(&bench);
        for named in units {
            let of = |at: usize| words[at].text == *named;
            let at = (1..words.len()).find(|at| of(*at) && !words[at - 1].text.contains('_'));
            let at = at.unwrap_or_else(|| panic!("{name}: no {named:?}"));
            let [figures, unit] = [&words[at - 1], &words[at]];
            assert!(unit.over.h < 0.85 * figures.over.h, "{name}: {unit:?}");
            assert!((unit.over.x - figures.over.right()).abs() < 0.1, "{name}");
            let foot = unit.over.bottom() - figures.over.bottom();
            assert!(foot.abs() < 0.1, "{name}: {foot}");
            assert_eq!(unit.colour, figures.colour, "{name}");
        }
        let whole = |word: &Word| {
            let long = word.text.len();
            let is_behind = |unit: &&str| long > unit.len().max(3) && word.text.ends_with(*unit);
            units.iter().any(is_behind)
        };
        let left = words.iter().find(|word| whole(word));
        assert!(left.is_none(), "{name}: {left:?}");
    }
}

/// Fig. 6-7 to 6-9, 14-25, 14-29 and 14-50.
#[test]
fn the_dashes_of_an_empty_field_stand_apart() {
    let mut run_together = std::collections::BTreeSet::new();
    let mut apart = 0;
    for (name, frame) in shots(&mut faces()) {
        let words = Ink::as_lettered(&frame).words;
        for word in words.iter().filter(|word| word.text.contains("__")) {
            run_together.insert(format!("{}: {name}", word.text));
        }
        for [one, next] in words.array_windows() {
            let gap = next.over.x - one.over.right();
            if [&one.text, &next.text] == ["_", "_"] && one.over.y == next.over.y {
                assert!(gap > 0.1 * one.over.w, "{name}: {gap} {one:?}");
                apart += 1;
            }
        }
    }
    assert!(run_together.is_empty(), "{run_together:#?}");
    assert!(apart > 100, "{apart}");
}
