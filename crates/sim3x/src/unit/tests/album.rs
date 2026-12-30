//! Every page, window, annunciation and flag of the display, one frame of each, to compare
//! with the pilot's guide.
//!
//! `SIM3X_FRAMES` names the folder they go to; `sim3x-display` draws the pictures. A page whose
//! host has the ground ahead has a picture of it beside its frame. `SIM3X_MAPS` says how the maps
//! are: `night`, `white` for the white ground of a chart for flight by instruments, or both. Without
//! it they are as the aircraft comes.

use std::path::PathBuf;

use sim_glass::{FaceId, Faces, MapContent};
use sim3x_avionics::Command;
use sim3x_avionics::command::Setting;
use sim3x_avionics::suite::settings::{ColourMode, MapType, Settings};

use super::crew::Crew;
use super::ink::{Ink, Word};
use crate::unit::act::{Page, Popup, Setup};

mod autopilot;
mod configuring;
mod databases;
mod engine;
mod fitted;
pub(super) mod flying;
mod gliding;
mod ground;
mod hazards;
mod installed;
pub(super) mod instruments;
mod maps;
mod navigators;
mod pages;
mod plans;
mod published;
mod radios;
mod readouts;
mod tools;
mod waypoints;
mod weather;
mod windows;

pub(super) use windows::keypad;

/// A name, and how to get there from the map with the instruments beside it.
pub(super) type Shot = (&'static str, fn(&mut Crew));

/// Every frame of the album.
pub(super) const SHOTS: &[&[Shot]] = &[
    engine::SHOTS,
    fitted::SHOTS,
    flying::SHOTS,
    gliding::SHOTS,
    instruments::SHOTS,
    autopilot::SHOTS,
    configuring::SHOTS,
    databases::SHOTS,
    hazards::SHOTS,
    installed::SHOTS,
    maps::SHOTS,
    navigators::SHOTS,
    pages::SHOTS,
    plans::SHOTS,
    published::SHOTS,
    radios::SHOTS,
    readouts::SHOTS,
    tools::SHOTS,
    waypoints::SHOTS,
    weather::SHOTS,
    windows::SHOTS,
];

/// Takes `crew` to what the picture `name` shows.
pub(super) fn show(crew: &mut Crew, name: &str) {
    let mut shots = SHOTS.iter().copied().flatten();
    let (_, go) = shots.find(|(shot, _)| *shot == name).unwrap();
    go(crew);
}

/// Changes the flight display's setup.
fn set_pfd(crew: &mut Crew, change: impl FnOnce(&mut sim3x_avionics::suite::settings::PfdSetup)) {
    let mut pfd = settings(crew).pfd;
    change(&mut pfd);
    crew.flier.send(Command::Set(Setting::Pfd(pfd)));
}

/// Turns to `page` and gives it time to ask the database.
pub(super) fn show_page(crew: &mut Crew, page: Page) {
    crew.unit.state.show(page);
    crew.pass(0.5);
}

/// Changes the map's setup.
pub(super) fn set_map(
    crew: &mut Crew,
    change: impl FnOnce(&mut sim3x_avionics::suite::settings::MapSetup),
) {
    let mut map = settings(crew).map;
    change(&mut map);
    crew.flier.send(Command::Set(Setting::Map(map)));
}

/// Opens the setup of the map at `tab`.
pub(super) fn map_setup(crew: &mut Crew, tab: usize) {
    crew.open(Popup::Setup(Setup::Map));
    crew.turn_to_tab(tab);
    crew.pass(0.5);
}

/// Colours the maps for the night, or grounds them in white, where `ways` say so.
fn coloured(crew: &mut Crew, ways: &str) {
    if ways.contains("night") {
        let mut display = settings(crew).display;
        display.map_colours = ColourMode::Night;
        display.chart_colours = ColourMode::Night;
        crew.flier.send(Command::Set(Setting::Display(display)));
    }
    if ways.contains("white") {
        set_map(crew, |map| map.map_type = MapType::Ifr);
    }
    crew.look();
}

fn settings(crew: &Crew) -> Settings {
    crew.flier.suite.settings.clone()
}

/// The looks of the crew refuse a page that has letters without the rim they were to have.
#[test]
fn every_page_of_the_album_has_all_the_rims_it_asks_for() {
    for (_, act) in SHOTS.concat() {
        let mut crew = Crew::aboard();
        act(&mut crew);
        crew.look();
    }
}

/// So that no picture of the album is only thought to be one by night or on white.
#[test]
fn the_maps_of_the_album_can_be_by_night_and_on_white() {
    let detail = |ways| {
        let mut crew = Crew::aboard();
        coloured(&mut crew, ways);
        show(&mut crew, "20-map");
        crew.look();
        let mut maps = crew.frame().sheets.iter().flat_map(|sheet| &sheet.maps);
        let content = maps.find_map(|map| match &map.content {
            MapContent::TopDown(ground) => Some(ground.detail),
            _ => None,
        });
        content.map(|detail| (detail.night, detail.white)).unwrap()
    };
    assert_eq!(detail(""), (false, false));
    assert_eq!(detail("night"), (true, false));
    assert_eq!(detail("white"), (false, true));
    assert_eq!(detail("night white"), (true, true));
}

#[test]
#[ignore = "writes frames for pictures to look at"]
fn write_frames() {
    let folder = PathBuf::from(std::env::var_os("SIM3X_FRAMES").unwrap());
    let maps = std::env::var("SIM3X_MAPS").unwrap_or_default();
    for (name, act) in SHOTS.concat() {
        let mut crew = Crew::aboard();
        coloured(&mut crew, &maps);
        act(&mut crew);
        crew.look();
        let frame = postcard::to_stdvec(crew.frame()).unwrap();
        std::fs::write(folder.join(format!("{name}.frame")), frame).unwrap();
        if let Some(ground) = ground::of(&crew) {
            let ground = postcard::to_stdvec(&ground).unwrap();
            std::fs::write(folder.join(format!("{name}.ground")), ground).unwrap();
        }
    }
}

/// Below that size a 5 of the instruments could be taken for an S.
#[test]
fn no_instrument_letters_smaller_than_its_face_can_be_read() {
    let mut read = 0;
    for (name, act) in SHOTS.concat() {
        let mut crew = Crew::aboard();
        act(&mut crew);
        crew.look();
        let ink = Ink::of(crew.frame());
        let flight = |word: &&Word| word.face == FaceId::Flight.slot();
        for word in ink.words.iter().filter(flight) {
            assert!(word.size >= Faces::SMALLEST_FLIGHT, "{name}: {word:?}");
            let small = word.text.contains(|ch: char| ch.is_ascii_lowercase());
            assert!(!small, "{name}: a small letter is smaller still: {word:?}");
            read += 1;
        }
    }
    assert!(read > 0, "the instruments letter in their own face");
}
