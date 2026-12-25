//! The traffic page and the traffic on the map.

use sim_glass::{Knob, Rect, Rgba8, Theme};

use sim3x_avionics::command::{Command, Setting};
use sim3x_avionics::sensed::{DataLink, ReceiverState, Sensed, Traffic, TrafficService};
use sim3x_avionics::suite::hazards::Threat;
use sim3x_avionics::suite::settings::{AltitudeMode, Inset, MapSetup, Shown};

use super::super::crew::Crew;
use super::super::ink::{Fill, Ink, Word};
use super::super::painted::Shape;
use super::{among, other};
use crate::unit::act::{Act, HazardAct, Page, Popup, Setup};
use crate::unit::{Key, screen};

/// Four around: two that lie over each other, one high above, and one that taxies.
fn four(sensed: &mut Sensed) {
    let taxiing = Traffic {
        on_ground: true,
        ..other(sensed, "AB4", [3.0, 200.0, -2_900.0])
    };
    sensed.traffic = Some(vec![
        other(sensed, "AB1", [4.0, 60.0, 1_000.0]),
        other(sensed, "AB2", [4.05, 61.0, -1_100.0]),
        other(sensed, "AB3", [5.0, 300.0, 5_000.0]),
        taxiing,
    ]);
}

fn on_page() -> Crew {
    let mut crew = among(four);
    crew.unit.state.show(Page::Traffic);
    crew.look();
    crew
}

fn picks(ident: &str) -> Act {
    Act::Hazard(HazardAct::Choose(Some(ident.to_owned())))
}

fn set_map(crew: &mut Crew, change: impl FnOnce(&mut MapSetup)) {
    let mut map = crew.flier.suite.settings.map;
    change(&mut map);
    crew.flier.send(Command::Set(Setting::Map(map)));
    crew.pass(0.1);
}

#[test]
fn its_range_is_its_own_and_goes_through_four_settings() {
    let mut crew = on_page();
    let map = crew.unit.state.map.range_nm();
    assert_eq!(crew.unit.state.hazards.rings_nm(), [2.0, 6.0]);
    crew.tap(&Act::Hazard(HazardAct::ZoomTraffic(-1)));
    assert_eq!(crew.unit.state.hazards.rings_nm(), [6.0, 12.0]);
    // The compass rose has a 24 as well.
    let others = crew.lettered("24");
    crew.turn(Knob::Right, true, -5);
    assert_eq!(crew.unit.state.hazards.rings_nm(), [24.0, 40.0]);
    assert_eq!(crew.lettered("24"), others + 1, "the ring says how far");
    crew.turn(Knob::Right, true, 9);
    assert_eq!(crew.unit.state.hazards.rings_nm(), [0.5, 2.0]);
    assert_eq!(crew.unit.state.map.range_nm().to_bits(), map.to_bits());
}

#[test]
fn an_aircraft_is_picked_out_and_next_turns_to_the_one_behind_it() {
    let mut crew = on_page();
    let told = |crew: &Crew| {
        let ink = Ink::of(crew.frame());
        ["CR:", "TRK:", "GS:"].map(|name| ink.count(name))
    };
    assert_eq!(told(&crew), [0, 0, 0]);
    crew.tap_on(|act| *act == picks("AB1") || *act == picks("AB2"));
    let first = crew.unit.state.hazards.chosen.clone().unwrap();
    assert_eq!(told(&crew), [1, 1, 1]);
    assert_eq!(crew.lettered("Next"), 1);
    let behind = if first == "AB1" { "AB2" } else { "AB1" };
    // The button lies over the scope, so it is the topmost that picks out the other.
    crew.tap(&picks(behind));
    assert_eq!(crew.unit.state.hazards.chosen.as_deref(), Some(behind));
    crew.tap(&Act::Hazard(HazardAct::Choose(None)));
    assert_eq!(told(&crew), [0, 0, 0]);
}

#[test]
fn the_others_are_told_less_of_while_one_is_picked_out() {
    let mut crew = on_page();
    crew.flier.send(Command::Set(Setting::Hazards({
        let mut setup = crew.flier.suite.settings.hazards;
        setup.traffic.altitude = AltitudeMode::Unrestricted;
        setup
    })));
    crew.pass(0.1);
    assert_eq!(crew.lettered("+50"), 1);
    crew.unit
        .state
        .hazards
        .act(HazardAct::Choose(Some("AB1".to_owned())));
    crew.look();
    assert_eq!([crew.lettered("+50"), crew.lettered("+10")], [0, 1]);
}

/// How the box of the receiver says it is.
fn source(crew: &Crew) -> String {
    let ink = Ink::of(crew.frame());
    let name = ink.words.iter().find(|word| word.text == "ADS:").unwrap();
    let on_line = ink.words.iter().filter(|word| word.at.y == name.at.y);
    let right = on_line.filter(|word| word.at.x > name.at.x);
    right
        .min_by(|a, b| a.at.x.total_cmp(&b.at.x))
        .unwrap()
        .text
        .clone()
}

#[test]
fn the_box_says_how_the_receiver_is_and_which_heights_are_shown() {
    let mut crew = on_page();
    assert_eq!([crew.lettered("OPER"), crew.lettered("NORM")], [1, 1]);
    assert_eq!(
        crew.lettered("AB3"),
        0,
        "five thousand feet above is left out"
    );
    crew.key(Key::Menu);
    crew.tap_on(|act| matches!(act, Act::Open(Popup::Choices(c)) if c.title == "Alt Mode"));
    crew.tap_on(|act| {
        matches!(act, Act::SendClose(Command::Set(Setting::Hazards(setup)))
            if setup.traffic.altitude == AltitudeMode::Above)
    });
    crew.key(Key::Back);
    assert_eq!([crew.lettered("ABV"), crew.lettered("AB3")], [1, 1]);
    for (fault, word) in [
        (standby as fn(&mut Sensed), "STBY"),
        (without_place, "UNAVL"),
        (failed, "FAIL"),
    ] {
        crew.flier.fault = fault;
        crew.pass(0.2);
        assert_eq!(source(&crew), word);
        assert_eq!(crew.flier.suite.sensed.traffic, None);
    }
}

/// The marks at the quarters of the two rings, and the aircraft in their middle, on the page.
fn rings_and_own(crew: &Crew) -> [usize; 2] {
    let page = screen::panes(&crew.flier.suite, true).page.unwrap();
    let marks = crew.painted_in(page, Theme::WHITE);
    let filled = marks.iter().filter(|mark| mark.shape == Shape::Filled);
    let filled: Vec<_> = filled.collect();
    let quarters = filled.iter().filter(|mark| {
        let [across, down] = [mark.at[0].x - mark.at[2].x, mark.at[0].y - mark.at[2].y];
        mark.at.len() == 4 && (across.abs() - 7.0).abs() < 0.1 && (down.abs() - 7.0).abs() < 0.1
    });
    let own = filled.iter().filter(|mark| mark.at.len() > 12);
    [quarters.count(), own.count()]
}

#[test]
fn without_a_position_the_page_cannot_be_taken_for_an_empty_sky() {
    let mut crew = on_page();
    assert_eq!(rings_and_own(&crew), [8, 1]);
    assert!(crew.words("NO DATA").is_empty());
    // The receiver goes on hearing the others and says that it works.
    crew.flier.fault = |sensed| {
        four(sensed);
        sensed.gps = None;
    };
    crew.pass(0.2);
    let sensed = &crew.flier.suite.sensed;
    assert_eq!(sensed.data_link.state, ReceiverState::Operating);
    assert_eq!(sensed.traffic.as_ref().map(Vec::len), Some(4));
    assert_eq!(told_at_the_aircraft(&crew), ["NO DATA"]);
    assert_eq!(source(&crew), "UNAVL");
    assert!(crew.reads("UNAVL", Theme::YELLOW) && crew.words("OPER").is_empty());
    // Nor can its window beside the compass.
    crew.flier.suite.settings.pfd.insets = [Inset::Traffic, Inset::GMeter];
    crew.hold(Key::Back);
    assert!(crew.words("ADS:").is_empty(), "the page is gone");
    assert_eq!(told_at_the_aircraft(&crew), ["NO DATA"]);
}

/// What stands in yellow just beneath the aircraft in the middle of the rings.
fn told_at_the_aircraft(crew: &Crew) -> Vec<String> {
    let ink = Ink::of(crew.frame());
    let words = ink.words.iter().filter(|word| word.colour == Theme::YELLOW);
    let under = |word: &&Word| {
        let mut fills = ink.fills.iter().filter(|fill| fill.colour == Theme::WHITE);
        fills.any(|own| {
            let [right, down] = [word.at.x - own.at.x, word.at.y - own.at.y];
            own.corners > 12 && right.abs() < 1.0 && (0.0..45.0).contains(&down)
        })
    };
    words.filter(under).map(|word| word.text.clone()).collect()
}

/// Empty rings would say that nobody is near, on the page and in the window beside the compass.
#[test]
fn a_receiver_that_gives_nothing_is_told_of_at_the_aircraft() {
    let mut crew = on_page();
    crew.flier.suite.settings.pfd.insets = [Inset::Traffic, Inset::GMeter];
    let none_given: fn(&mut Sensed) = |sensed| sensed.traffic = None;
    for whole in [false, true] {
        if whole {
            crew.hold(Key::Back);
            assert!(crew.words("ADS:").is_empty(), "the page is gone");
        }
        for (fault, word) in [
            (four as fn(&mut Sensed), None),
            (standby, Some("NO DATA")),
            (without_place, Some("NO DATA")),
            (none_given, Some("NO DATA")),
            (failed, Some("TRAFFIC FAIL")),
        ] {
            crew.flier.fault = fault;
            crew.pass(0.2);
            let told = told_at_the_aircraft(&crew);
            assert_eq!(told, Vec::from_iter(word), "{whole}");
        }
    }
}

fn state(sensed: &mut Sensed, state: ReceiverState) {
    four(sensed);
    sensed.data_link.state = state;
}

fn standby(sensed: &mut Sensed) {
    state(sensed, ReceiverState::Standby);
}

fn without_place(sensed: &mut Sensed) {
    state(sensed, ReceiverState::Unavailable);
}

fn failed(sensed: &mut Sensed) {
    sensed.data_link = DataLink::default();
}

#[test]
fn a_page_taken_out_is_passed_over_and_its_filters_are_off() {
    let mut crew = on_page();
    crew.key(Key::Menu);
    crew.tap_on(|act| {
        matches!(act, Act::Send(Command::Set(Setting::Hazards(setup))) if !setup.traffic.page)
    });
    crew.key(Key::Back);
    // In sight it can still be put back; left, it is gone.
    assert_eq!(crew.unit.state.page, Page::Traffic);
    crew.unit.state.show(Page::Terrain);
    crew.look();
    crew.page_knob(1);
    assert_eq!(crew.unit.state.page, Page::Info);
    crew.open(Popup::Setup(Setup::Map));
    crew.turn_to_tab(6);
    crew.set("Traffic Page", "Show");
    crew.key(Key::Back);
    crew.page_knob(-1);
    assert_eq!(crew.unit.state.page, Page::Traffic);
}

#[test]
fn the_map_shows_symbols_labels_and_names_up_to_ranges_of_their_own() {
    let mut crew = among(four);
    let shown = |crew: &Crew| [crew.lettered("+10"), crew.lettered("AB1")];
    assert_eq!(shown(&crew), [1, 1], "at three miles all can be read");
    set_map(&mut crew, |map| map.traffic.idents = Shown::UpTo(2));
    assert_eq!(shown(&crew), [1, 0]);
    set_map(&mut crew, |map| map.traffic.labels = Shown::Off);
    assert_eq!(shown(&crew), [0, 0]);
    let with = crew.scene_bytes();
    set_map(&mut crew, |map| map.traffic.symbols = Shown::UpTo(2));
    assert!(crew.scene_bytes() < with, "nor the symbols");
}

#[test]
fn what_taxies_is_on_the_map_only_when_the_aircraft_is_near_the_ground() {
    let mut crew = among(four);
    set_map(&mut crew, |map| map.traffic.labels = Shown::Off);
    assert_eq!(crew.lettered("AB4"), 0);
    for (above_ground_ft, on_ground, shown) in [
        (Some(1_600.0), false, 0),
        (Some(1_400.0), false, 1),
        (None, false, 0),
        (None, true, 1),
    ] {
        crew.flier.suite.flight.above_ground_ft = above_ground_ft;
        crew.flier.suite.sensed.on_ground = on_ground;
        crew.look();
        assert_eq!(
            crew.lettered("AB4"),
            shown,
            "{above_ground_ft:?} {on_ground}"
        );
    }
    crew.flier.suite.sensed.on_ground = false;
    crew.unit.state.show(Page::Traffic);
    crew.flier.suite.flight.above_ground_ft = Some(5_000.0);
    crew.look();
    assert_eq!(crew.lettered("AB4"), 1, "always on its own page");
}

#[test]
fn the_signs_say_what_is_received() {
    let mut crew = among(|sensed| {
        four(sensed);
        sensed.data_link.uplink = false;
    });
    assert_eq!(
        crew.flier.suite.sensed.traffic_service(),
        TrafficService::AirToAir
    );
    let limited = crew.scene_bytes();
    crew.flier.fault = |sensed| {
        four(sensed);
        sensed.data_link.uplink = true;
    };
    crew.pass(0.1);
    assert_eq!(
        crew.flier.suite.sensed.traffic_service(),
        TrafficService::Full
    );
    assert_ne!(
        crew.scene_bytes(),
        limited,
        "the cross over the dish is gone"
    );
}

/// The two signs of what is received, and in which colours the dish on the second is drawn.
fn signs(crew: &Crew) -> ([Rect; 2], Vec<Rgba8>) {
    let ink = Ink::of(crew.frame());
    let dark = Rgba8::rgb(38, 41, 46);
    let plates = ink.fills.iter().filter(|fill| fill.colour == dark);
    let plates: Vec<Rect> = plates
        .map(|fill| fill.over)
        .filter(|over| over.w == 24.0)
        .collect();
    let [aircraft, station] = plates[..] else {
        panic!("{plates:?}");
    };
    let bowl = |fill: &&Fill| fill.corners == 11 && station.contains(fill.at);
    let dish = ink.fills.iter().filter(bowl).map(|fill| fill.colour);
    ([aircraft, station], dish.collect())
}

/// On the page they stand beneath the box that names the receiver, on the map one above the
/// other in its upper right corner.
#[test]
fn a_station_that_is_not_heard_has_a_gray_dish_on_the_page_and_on_the_map() {
    let gray = Rgba8::rgb(144, 149, 153);
    let mut crew = among(|sensed| {
        four(sensed);
        sensed.data_link.uplink = false;
    });
    let ([aircraft, station], dish) = signs(&crew);
    assert_eq!([aircraft.x, aircraft.y + 25.0], [station.x, station.y]);
    assert_eq!(dish, [gray]);
    crew.unit.state.show(Page::Traffic);
    crew.look();
    let ([aircraft, station], dish) = signs(&crew);
    assert_eq!([aircraft.x + 28.0, aircraft.y], [station.x, station.y]);
    assert_eq!(dish, [gray]);
    let ink = Ink::of(crew.frame());
    let last = ink.words.iter().find(|word| word.text == "ALT:").unwrap();
    let below = aircraft.y - last.at.y;
    assert!((0.0..40.0).contains(&below), "{below}: under the box");
    // They stay there when an aircraft is picked out.
    crew.tap_on(|act| *act == picks("AB1") || *act == picks("AB2"));
    assert_eq!(signs(&crew).0, [aircraft, station]);
}

#[test]
fn the_page_names_the_aircraft_until_the_names_are_switched_off() {
    let mut crew = on_page();
    assert_eq!(crew.lettered("AB1"), 1);
    crew.key(Key::Menu);
    crew.tap_on(|act| {
        matches!(act, Act::Send(Command::Set(Setting::Hazards(setup))) if !setup.traffic.idents)
    });
    crew.key(Key::Back);
    assert_eq!([crew.lettered("AB1"), crew.lettered("+10")], [0, 1]);
}

#[test]
fn alerts_that_were_switched_off_are_on_again_at_power_up() {
    let mut crew = on_page();
    crew.key(Key::Menu);
    crew.tap_on(|act| {
        matches!(act, Act::Send(Command::Set(Setting::Hazards(setup))) if !setup.traffic.alerts)
    });
    let suite = &crew.flier.suite;
    assert!(!suite.settings.hazards.traffic.alerts);
    let after = sim3x_avionics::Suite::new(suite.aircraft.clone());
    assert!(after.settings.hazards.traffic.alerts);
}

#[test]
fn an_aircraft_touched_on_the_map_tells_how_far_and_how_high_it_is() {
    let mut crew = among(four);
    let at = crew.flier.suite.hazards.traffic[0].traffic.at;
    let map = crew.unit.projection.unwrap();
    crew.finger(&[map.project(at.lat_deg, at.lon_deg)]);
    let ink = Ink::of(crew.frame());
    assert_eq!(ink.count("Traffic"), 2, "in its box and on the strip");
    assert_eq!(ink.count("1000ft Above") + ink.count("1100ft Below"), 1);
    // The strip along the foot has its range.
    assert!(ink.count("4.0") + ink.count("4.1") > 0);
    // The aircraft stands on a white disc.
    let place = map.project(at.lat_deg, at.lon_deg);
    let ground = ink.fills.iter().filter(|fill| fill.corners == 0);
    let mut ground = ground.filter(|fill| (fill.at.x - place.x).hypot(fill.at.y - place.y) < 4.0);
    assert!(ground.any(|fill| fill.colour == Theme::WHITE && fill.over.w > 28.0));
}

#[test]
fn an_alert_that_is_touched_on_the_map_says_that_it_is_one() {
    let mut crew = among(|sensed| {
        let toward = other(sensed, "AB1", [1.0, 0.0, 300.0]);
        sensed.traffic = Some(vec![Traffic {
            track_deg: toward.track_deg.map(|deg| deg + 180.0),
            ..toward
        }]);
    });
    let track = &crew.flier.suite.hazards.traffic[0];
    assert_eq!(track.threat, Threat::Alert);
    let at = track.traffic.at;
    let map = crew.unit.projection.unwrap();
    crew.finger(&[map.project(at.lat_deg, at.lon_deg)]);
    let ink = Ink::of(crew.frame());
    assert_eq!(
        [ink.count("Traffic Alert"), ink.count("300ft Above")],
        [1, 1]
    );
}

#[test]
fn the_maps_menu_switches_the_traffic_and_the_terrain() {
    let mut crew = among(four);
    assert_eq!(crew.lettered("AB1"), 1);
    crew.key(Key::Menu);
    crew.tap_on(
        |act| matches!(act, Act::Send(Command::Set(Setting::Map(map))) if !map.layers.traffic),
    );
    crew.tap_on(
        |act| matches!(act, Act::Send(Command::Set(Setting::Map(map))) if map.layers.terrain),
    );
    crew.key(Key::Back);
    assert_eq!(crew.lettered("AB1"), 0);
    assert!(crew.flier.suite.settings.map.layers.terrain);
}

/// Pages 237 and 246, and 248 for the map. The edge breaks the lines and rings beneath.
#[test]
fn the_letters_beside_traffic_have_an_edge_and_are_a_step_smaller_on_a_map() {
    let told = |crew: &Crew| {
        let ink = Ink::of(crew.frame());
        ["+10", "AB1"].map(|text| {
            let mut words = ink.words.iter();
            let word = words.find(|word| word.text == text).unwrap();
            (word.size, word.edge)
        })
    };
    let mut crew = among(four);
    assert_eq!(
        told(&crew),
        [(10.2, Some(Theme::BLACK)), (8.0, Some(Theme::BLACK))]
    );
    crew.unit.state.show(Page::Traffic);
    crew.flier.suite.settings.hazards.traffic.idents = true;
    crew.look();
    assert_eq!(
        told(&crew),
        [(12.2, Some(Theme::BLACK)), (10.2, Some(Theme::BLACK))]
    );
    // The number of a ring, with its unit on its side.
    let ink = Ink::of(crew.frame());
    let mut words = ink.words.iter();
    let ring = words.find(|word| word.text == "6" && word.size == 12.2);
    let ring = ring.unwrap().at;
    let unit = ink.words.iter().find(|word| {
        let far = (word.at.x - ring.x).hypot(word.at.y - ring.y);
        word.text == "n" && far < 14.0
    });
    assert_eq!(unit.map(|word| word.size), Some(6.5));
}
