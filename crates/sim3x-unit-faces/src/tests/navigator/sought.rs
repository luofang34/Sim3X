//! The pages that find a waypoint without its identifier (190-01004-03 Rev. P, sec. 4.1).

use sim_glass::Theme;
use sim3x_navigator::{BackKey, PlanTouch, SoughtList, Touch, WaypointSource};

use super::bench::Bench;
use super::info::says_all;
use super::ink;
use super::planning::{planning, press, press_word};

/// The page with the ways, from the key beside the keypad for one more waypoint.
fn finding() -> Bench {
    let mut bench = planning();
    for _ in 0..7 {
        press(&mut bench, Touch::Down);
    }
    press(&mut bench, Touch::Plan(PlanTouch::Add));
    press_word(&mut bench, "Find", PlanTouch::Find);
    bench
}

// Fig. 4-6: two rows of three keys under the title.
#[test]
fn the_six_ways_stand_in_two_rows_of_three() {
    let bench = finding();
    let page = ink(&bench);
    let ways = ["Recent", "Nearest", "Flight Plan", "User", "Name", "City"];
    says_all(&page, &["Find Waypoints", BackKey::Back.as_str()]);
    says_all(&page, &ways);
    let at = ways.map(|word| page.word(word).over.centre());
    let [recent, nearest, plan, user, name, city] = at;
    for (above, below) in [(recent, user), (nearest, name), (plan, city)] {
        assert!((above.x - below.x).abs() < 1.0 && above.y < below.y);
    }
    assert!(recent.x < nearest.x && nearest.x < plan.x);
    assert!((recent.y - plan.y).abs() < 1.0);
    for (word, source) in ways.iter().zip(WaypointSource::ALL) {
        let mut bench = bench.clone();
        press_word(&mut bench, word, PlanTouch::FindIn(*source));
    }
}

#[test]
fn what_was_found_stands_with_its_symbol_and_the_way_there() {
    let mut bench = finding();
    press_word(
        &mut bench,
        "Recent",
        PlanTouch::FindIn(WaypointSource::Recent),
    );
    let page = ink(&bench);
    let words = [
        "Recent Waypoints",
        "KPDX",
        "Portland Intl",
        "BTG",
        "12.5 NM",
    ];
    says_all(&page, &words);
    let [name, way] = ["KPDX", "12.5 NM"].map(|word| page.word(word).over);
    assert!(name.right() < way.x);
    let needles = page.fills.iter().filter(|fill| fill.colour == Theme::CYAN);
    let in_the_way = needles.filter(|fill| fill.mean[0] > way.x - 40.0);
    assert_eq!(in_the_way.count(), 3, "a needle in each row");
    press_word(&mut bench, "BTG", PlanTouch::Found(1));
    assert!(ink(&bench).says("Add Waypoint"), "back at the plan");
}

#[test]
fn a_part_of_a_name_is_entered_with_blanks() {
    let mut bench = finding();
    press_word(&mut bench, "City", PlanTouch::FindIn(WaypointSource::City));
    let page = ink(&bench);
    says_all(&page, &["City", "BKSP", "Space"]);
    for sign in "LA GR".chars() {
        press(&mut bench, Touch::Sign(sign));
    }
    assert!(ink(&bench).says("LA GR"));
    press(&mut bench, Touch::Enter);
    let page = ink(&bench);
    says_all(&page, &["Search by City", SoughtList::NONE]);
}
