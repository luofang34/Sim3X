//! The pages with what is nearest (190-01004-03 Rev. P, sec. 12).

use sim_glass::Theme;
use sim3x_navigator::{
    Filter, HomeKey, NearestKey, NearestList, NearestTouch, Touch, WaypointKind,
};

use super::super::ink::{Ink, Word};
use super::bench::Bench;
use super::info::says_all;
use super::planning::press;
use super::{ink, touched};

const WEATHER: NearestKey = NearestKey::Waypoints(NearestList::Weather);

const fn kind(kind: WaypointKind) -> NearestKey {
    NearestKey::Waypoints(NearestList::Kind(kind))
}

fn listed(key: NearestKey) -> Bench {
    let mut bench = Bench::new();
    press(&mut bench, Touch::Home(HomeKey::Nearest));
    press(&mut bench, Touch::Nearest(NearestTouch::Menu(key)));
    bench
}

/// What is touched on the word.
fn at(bench: &Bench, word: &str) -> Option<Touch> {
    let at = ink(bench).word(word).over.centre();
    touched(&bench.unit.screen().unwrap(), [at.x, at.y])
}

/// What is touched where the word stands first.
fn at_first(bench: &Bench, word: &str) -> Option<Touch> {
    let page = ink(bench);
    let at = every(&page, word)[0].over.centre();
    touched(&bench.unit.screen().unwrap(), [at.x, at.y])
}

fn every<'a>(page: &'a Ink, word: &str) -> Vec<&'a Word> {
    page.words.iter().filter(|one| one.text == word).collect()
}

const fn touch(touch: NearestTouch) -> Option<Touch> {
    Some(Touch::Nearest(touch))
}

// Fig. 12-1 and 12-2.
#[test]
fn the_keys_of_what_can_be_nearest_stand_in_rows_of_four() {
    let mut bench = Bench::new();
    press(&mut bench, Touch::Home(HomeKey::Nearest));
    let page = ink(&bench);
    says_all(
        &page,
        &[
            "Nearest", "Airport", "INT", "VOR", "VRP", "NDB", "Airspace", "ARTCC",
        ],
    );
    let ndb = kind(WaypointKind::Ndb);
    assert_eq!(at(&bench, "NDB"), touch(NearestTouch::Menu(ndb)));
    press(&mut bench, Touch::Down);
    let fss = NearestKey::Stations(Filter::FlightServices);
    assert_eq!(at(&bench, "FSS"), touch(NearestTouch::Menu(fss)));
}

// Fig. 12-3.
#[test]
fn an_airport_stands_with_the_way_to_it_and_its_approach_and_runway() {
    let bench = listed(kind(WaypointKind::Airport));
    let page = ink(&bench);
    let words = [
        "Nearest Airport",
        "DIS / BRG",
        "APPR / RWY",
        "K00S",
        "12.5 NM",
    ];
    says_all(&page, &words);
    assert_eq!(at(&bench, "K01S"), touch(NearestTouch::Waypoint(1)));
    for (word, right) in [("ILS", 457.0), ("10000 FT", 457.0)] {
        let all = every(&page, word);
        assert_eq!(all.len(), 3, "{word}");
        for one in all {
            assert!((one.over.right() - right).abs() < 3.0, "{:?}", one.over);
            assert_eq!(one.colour, Theme::WHITE);
        }
    }
    assert_eq!(at_first(&bench, "ILS"), None);
}

// Fig. 12-5 and 12-11: nothing stands beside the way.
#[test]
fn an_intersection_and_a_visual_point_have_only_the_way() {
    let int = (Theme::FOCUS, "Nearest Intersection", "Oregon");
    let vrp = (Theme::MAGENTA, "Nearest VRP", "Some Field");
    for (of, (symbol, title, under)) in [
        (WaypointKind::Intersection, int),
        (WaypointKind::Visual, vrp),
    ] {
        let page = ink(&listed(kind(of)));
        says_all(&page, &[title, "DIS / BRG", "K00S"]);
        assert_eq!(every(&page, under).len(), 3);
        assert!(!page.says("Frequency"));
        let ident = every(&page, "K00S")[0].over;
        let beside = |mean: [f32; 2]| (ident.y..ident.bottom()).contains(&mean[1]);
        let mut symbols = page.fills.iter().filter(|fill| beside(fill.mean));
        assert!(symbols.any(|fill| fill.colour == symbol), "{title}");
    }
}

// Fig. 12-8, 12-13, 12-20, 12-22 and 12-24.
#[test]
fn a_frequency_is_a_key_where_a_radio_can_be_tuned_to_it() {
    let first = touch(NearestTouch::Frequency(0));
    for (key, title, written, leads) in [
        (kind(WaypointKind::Vor), "Nearest VOR", "117.10", first),
        (kind(WaypointKind::Ndb), "Nearest NDB", "344.0", None),
        (WEATHER, "Nearest Weather", "ATIS", first),
    ] {
        let bench = listed(key);
        says_all(&ink(&bench), &[title, "Frequency", "K00S"]);
        assert_eq!(at_first(&bench, written), leads, "{title}");
    }
    let mut bench = listed(kind(WaypointKind::Vor));
    press(&mut bench, first.unwrap());
    let page = ink(&bench);
    assert_eq!(every(&page, "117.10").len(), 4, "three rows and the window");
}

// Fig. 12-20 and 12-22.
#[test]
fn a_centre_stands_with_its_name_and_is_no_key_itself() {
    for (filter, title) in [
        (Filter::Centres, "Nearest ARTCC"),
        (Filter::FlightServices, "Nearest FSS"),
    ] {
        let bench = listed(NearestKey::Stations(filter));
        says_all(&ink(&bench), &[title, "DIS / BRG", "Frequency"]);
    }
}
