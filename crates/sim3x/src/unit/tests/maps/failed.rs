//! Maps whose ground the host cannot draw.

use std::collections::BTreeSet;

use sim_glass::{MapContent, MapView, Rect, Theme};

use super::super::album::{SHOTS, show, show_page};
use super::super::crew::Crew;
use super::super::failing::{cross, crossed, ends, keys_lie_over};
use super::super::ink::{Fill, Ink};
use crate::unit::act::{Act, MapAct, Page};
use crate::unit::pfd::TERRAIN_AHEAD;

/// Whether `map` is crossed out when it fails. The view ahead has the plain sky and ground in
/// its place, and a terminal chart its banner.
fn is_crossed_out(map: &MapView) -> bool {
    !matches!(map.content, MapContent::Conformal(_)) && map.id != "terminal"
}

/// What is lettered in the picture `crew` last saw, and where.
fn lettered(crew: &Crew) -> Vec<(String, [f32; 2])> {
    let words = Ink::of(crew.frame()).words.into_iter();
    words
        .map(|word| (word.text, [word.at.x, word.at.y]))
        .collect()
}

/// Whether the sign of the aircraft lies on the map at `rect`: its outline has 24 corners.
fn is_flown_on(ink: &Ink, rect: Rect) -> bool {
    let outline = |fill: &&Fill| fill.corners == 24 && fill.colour == Theme::WHITE;
    let mut signs = ink.fills.iter().filter(outline);
    signs.any(|sign| rect.contains(sign.at))
}

/// Whether nothing but the crosses over `maps` came to what is drawn in `shot`: the aircraft,
/// the plan and all other signs stay.
fn assert_only_crossed(shot: &str, [before, after]: [&Ink; 2], maps: &[(String, Rect)]) {
    let crosses = maps
        .iter()
        .filter_map(|(_, rect)| cross(after, ends(*rect)));
    let crosses: Vec<usize> = crosses.flatten().collect();
    let others = after.lines.iter().enumerate();
    let others = others.filter(|(index, _)| !crosses.contains(index));
    assert!(others.map(|(_, line)| line).eq(&before.lines), "{shot}");
    let filled = |ink: &Ink| -> Vec<_> {
        let fills = ink.fills.iter();
        fills
            .map(|fill| (fill.over, fill.colour, fill.first))
            .collect()
    };
    assert!(filled(after) == filled(before), "{shot}");
    assert!(after.rings == before.rings, "{shot}");
}

/// Black ground beneath symbols looks like the open sea, so every page and window with a map
/// must tell that it failed. The rest of the screen, its alerts among it, and what is drawn on
/// the map stay, and the next good drawing brings back the picture as it was.
#[test]
fn every_map_that_failed_is_crossed_out_and_nothing_else_changes() {
    let mut seen = BTreeSet::new();
    let mut flown = BTreeSet::new();
    let mut alerts = 0;
    for (shot, act) in SHOTS.concat() {
        let mut crew = Crew::aboard();
        act(&mut crew);
        crew.look();
        if crew.unit.set_failed_maps(Vec::new()) {
            // One of the pictures that show a failed map.
            crew.look();
        }
        let asked = crew.frame().maps().filter(|map| is_crossed_out(map));
        let maps: Vec<(String, Rect)> = asked.map(|map| (map.id.clone(), map.rect)).collect();
        if maps.is_empty() {
            continue;
        }
        let (whole, words) = (crew.frame().clone(), lettered(&crew));
        let before = Ink::of(&whole);
        for (id, rect) in &maps {
            assert!(!crossed(&whole, ends(*rect)), "{shot}: {id}");
        }
        let ids: Vec<String> = maps.iter().map(|(id, _)| id.clone()).collect();
        assert!(crew.unit.set_failed_maps(ids.clone()), "{shot}");
        assert!(!crew.unit.set_failed_maps(ids.clone()), "{shot}: no news");
        crew.look();
        for (id, rect) in &maps {
            assert!(crossed(crew.frame(), ends(*rect)), "{shot}: {id}");
        }
        assert_eq!(lettered(&crew), words, "{shot}");
        let after = Ink::of(crew.frame());
        assert_only_crossed(shot, [&before, &after], &maps);
        let flown_on = maps.iter().filter(|(_, rect)| is_flown_on(&after, *rect));
        flown.extend(flown_on.map(|(id, _)| id.clone()));
        alerts += usize::from(words.iter().any(|(word, _)| word == "TERRAIN"));
        let again: Vec<_> = crew.frame().maps().map(|map| &map.id).collect();
        assert!(
            ids.iter().all(|id| again.contains(&id)),
            "{shot}: asked for"
        );
        assert!(crew.unit.set_failed_maps(Vec::new()), "{shot}");
        crew.look();
        assert!(*crew.frame() == whole, "{shot}: as it was");
        seen.extend(ids);
    }
    assert!(alerts > 0, "an alert was up while a map failed");
    for id in ["page", "chart", "inset-0"] {
        assert!(
            seen.contains(id),
            "no picture of the album has the map {id}"
        );
        assert!(flown.contains(id), "no aircraft on the failed map {id}");
    }
}

/// The lines of the cross over the map `id` of a unit whose `act` brings it up, by their
/// places in its frame, and their widths.
fn failing(id: &str, act: fn(&mut Crew)) -> (Crew, [usize; 2], [f32; 2]) {
    let mut crew = Crew::aboard();
    act(&mut crew);
    assert!(crew.unit.set_failed_maps(vec![id.to_owned()]));
    crew.look();
    let ink = Ink::of(crew.frame());
    let map = crew.frame().maps().find(|map| map.id == id).unwrap();
    let lines = cross(&ink, ends(map.rect)).unwrap();
    (crew, lines, lines.map(|line| ink.lines[line].width))
}

/// The guide has the cross over a page only. Lines as wide as that would hide a small map.
#[test]
fn the_cross_is_thinner_over_a_small_map_and_lies_beneath_the_keys() {
    let (crew, lines, widths) = failing("page", |crew| show_page(crew, Page::Map));
    assert_eq!(widths, [11.0; 2]);
    assert!(keys_lie_over(&crew, lines));
    let (_, _, widths) = failing("inset-0", |crew| show(crew, "04-insets-map-and-traffic"));
    assert_eq!(widths, [6.0; 2]);
}

#[test]
fn a_map_that_failed_can_still_be_zoomed() {
    let mut crew = Crew::aboard();
    show_page(&mut crew, Page::Map);
    assert!(crew.unit.set_failed_maps(vec!["page".to_owned()]));
    crew.look();
    let range = crew.unit.state.map.range_nm();
    crew.tap(&Act::Map(MapAct::Zoom(1)));
    assert!(crew.unit.state.map.range_nm() < range);
}

/// Without its ground the attitude indicator has the plain sky and ground, and works.
#[test]
fn a_view_ahead_that_failed_crosses_nothing_out() {
    let mut crew = Crew::aboard().over_ground();
    let asked = crew.frame().maps().find(|map| map.id == TERRAIN_AHEAD);
    let rect = asked.unwrap().rect;
    assert!(crew.unit.set_failed_maps(vec![TERRAIN_AHEAD.to_owned()]));
    crew.look();
    assert!(!crossed(crew.frame(), ends(rect)));
}
