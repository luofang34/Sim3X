//! What the Waypoint page has of an airport besides its map.

mod charts;

use sim_glass::{Rgba8, Theme, pt};

use sim3x_avionics::navdata::AirportService;

use super::album::show_page;
use super::crew::Crew;
use super::ink::{Ink, Word};
use crate::unit::act::waypoint_tab::{DIRECTORY, NOTICES};
use crate::unit::act::{Act, Page, Tabs};

/// Whether the page has a tab with the number `index`.
fn has_tab(crew: &Crew, index: usize) -> bool {
    crew.offers(|act| *act == Act::Tab(Tabs::Waypoint, index))
}

fn words(crew: &Crew) -> Vec<Word> {
    // The page beside the flight instruments.
    let words = Ink::of(crew.frame()).words;
    words.into_iter().filter(|word| word.at.x > 720.0).collect()
}

fn is_lettered(crew: &Crew, text: &str) -> bool {
    words(crew).iter().any(|word| word.text.contains(text))
}

#[test]
fn the_directory_tells_of_the_airport_and_scrolls() {
    let mut crew = Crew::aboard();
    show_page(&mut crew, Page::Waypoint);
    crew.tap(&Act::Tab(Tabs::Waypoint, DIRECTORY));
    assert!(is_lettered(&crew, "TEST MUNI (KTST)"));
    let all = words(&crew);
    let of = |text: &str| all.iter().find(|word| word.text.starts_with(text)).unwrap();
    // Headings are cyan, what stands beside or beneath them white.
    let heading = of("Control Tower Hours:");
    assert_eq!(heading.colour, Theme::CYAN);
    let hours = of("0700-2100");
    assert_eq!(hours.colour, Theme::WHITE);
    assert!((hours.at.y - heading.at.y).abs() < 0.5);
    assert!(of("09-27 6076 x 100").at.y > of("Runways:").at.y + 10.0);
    let last = "CTC APCH.";
    assert!(!is_lettered(&crew, last));
    crew.finger(&[pt(960.0, 500.0), pt(960.0, 440.0), pt(960.0, 100.0)]);
    assert!(is_lettered(&crew, last) && !is_lettered(&crew, "Control Tower Hours:"));
    assert!(is_lettered(&crew, "TEST MUNI (KTST)"), "the name stays");
}

#[test]
fn signs_mark_the_services_the_directory_knows_of() {
    let mut crew = Crew::aboard();
    show_page(&mut crew, Page::Waypoint);
    crew.tap(&Act::Tab(Tabs::Waypoint, DIRECTORY));
    let signs = [
        Rgba8::rgb(70, 160, 176),
        Rgba8::rgb(140, 196, 236),
        Rgba8::rgb(56, 120, 224),
    ];
    let ink = Ink::of(crew.frame());
    let places = signs.map(|colour| ink.fills.iter().find(|fill| fill.colour == colour));
    let places = places.map(|fill| fill.unwrap().at.x);
    assert!(places.is_sorted(), "{places:?}");
    // A field that only has fuel to sell has only the sign for that.
    let detail = crew.unit.cache.details.get_mut("KTST").unwrap();
    let entry = detail.as_mut().unwrap().directory.as_mut().unwrap();
    entry.services = vec![AirportService::SelfServeFuel];
    crew.look();
    let ink = Ink::of(crew.frame());
    let shown = signs.map(|colour| ink.fills.iter().any(|fill| fill.colour == colour));
    assert_eq!(shown, [false, true, false]);
}

#[test]
fn the_directory_has_a_tab_only_when_there_is_one() {
    let mut crew = Crew::aboard();
    show_page(&mut crew, Page::Waypoint);
    crew.tap(&Act::Tab(Tabs::Waypoint, DIRECTORY));
    crew.flier.world.directory = false;
    crew.pass(0.5);
    assert!(!has_tab(&crew, DIRECTORY) && has_tab(&crew, NOTICES));
    // The page goes back to its first tab, the map round the airport.
    assert!(crew.unit.projection.is_some());
}

#[test]
fn an_airport_the_directory_does_not_have_says_so() {
    let mut crew = Crew::aboard();
    use sim3x_avionics::navdata::NavDb;
    let other = crew.flier.world.named("KABL", sim3x_avionics::demo::FIELD);
    crew.unit.state.looked_up = other.into_iter().next();
    show_page(&mut crew, Page::Waypoint);
    crew.tap(&Act::Tab(Tabs::Waypoint, DIRECTORY));
    assert!(is_lettered(&crew, "No Directory Information"));
}
