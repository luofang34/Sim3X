//! What the pages show and let the crew do.

use sim_glass::{Rect, Theme};

use super::checklists::{damaged, file, insert, ours};
use super::crew::Crew;
use super::painted::Shape;
use crate::unit::Key;
use crate::unit::act::waypoint_tab::{CHARTS, RUNWAYS};
use crate::unit::act::{Act, MapAct, Nearest, Page, PointFor, Popup, RadioWindow, Tabs};
use crate::unit::state::{main_pages, nearest_pages, page_names};
use sim3x_avionics::command::{Command, RadioCommand, Setting, TunerId};
use sim3x_avionics::suite::engine::EngineCommand;

/// Whether every region that is on top can be touched somewhere.
fn all_within_reach(crew: &Crew) -> Result<(), Box<Act>> {
    for hit in crew.unit.focusable() {
        let same = |act: &Act| *act == hit.action;
        if !crew.offers(same) {
            return Err(Box::new(hit.action.clone()));
        }
    }
    Ok(())
}

#[test]
fn every_page_is_drawn_and_all_it_offers_can_be_touched() {
    let mut crew = Crew::aboard();
    crew.flier.suite.settings.display.checklist_page = true;
    insert(&mut crew, file(&ours()));
    let mut pages = main_pages(&crew.flier.suite);
    pages.extend(nearest_pages(&crew.flier.suite));
    assert_eq!(pages.len(), 21);
    for page in pages {
        crew.unit.state.show(page);
        crew.look();
        assert_eq!(all_within_reach(&crew), Ok(()), "{page:?}");
        for tabs in [
            Tabs::Waypoint,
            Tabs::Weather,
            Tabs::Info,
            Tabs::Engine,
            Tabs::Chart,
        ] {
            for index in 1..=CHARTS {
                if crew.offers(|act| *act == Act::Tab(tabs, index)) {
                    crew.tap(&Act::Tab(tabs, index));
                    assert_eq!(all_within_reach(&crew), Ok(()), "{page:?} {index}");
                }
            }
        }
    }
}

#[test]
fn every_page_has_a_name_that_leads_to_it() {
    let mut crew = Crew::aboard();
    let pages = main_pages(&crew.flier.suite);
    for page in pages {
        crew.tap(&Act::Open(Popup::SelectPage));
        crew.tap(&Act::Show(page));
        assert_eq!(crew.unit.state.page, page);
    }
}

#[test]
fn a_nearest_airport_leads_to_its_page_and_its_channels_to_a_radio() {
    let mut crew = Crew::aboard();
    crew.unit.state.show(Page::Nearest(Nearest::Airport));
    crew.look();
    crew.tap_on(|act| matches!(act, Act::Open(Popup::Radio(RadioWindow::Choose(_)))));
    crew.tap_on(|act| {
        matches!(
            act,
            Act::SendClose(Command::Radio(RadioCommand::Standby(TunerId::Com(0), _)))
        )
    });
    let standby = crew.flier.suite.radios.com[0].standby_khz;
    let tuned = crew.unit.cache.airports.iter();
    let mut channels = tuned.flat_map(|airport| &airport.frequencies);
    assert!(channels.any(|channel| channel.khz == standby));
    crew.tap_on(|act| matches!(act, Act::Take(PointFor::Look, _)));
    assert_eq!(crew.unit.state.page, Page::Waypoint);
    assert!(crew.unit.state.looked_up.is_some());
}

#[test]
fn the_engine_strip_opens_its_page_and_the_fuel_is_set_there() {
    let mut crew = Crew::aboard();
    crew.tap(&Act::Show(Page::Engine));
    crew.tap_on(|act| {
        let lean = Command::Engine(EngineCommand::LeanAssist(true));
        *act == Act::Send(lean)
    });
    assert!(crew.flier.suite.engine.lean.is_some());
    crew.tap(&Act::Tab(Tabs::Engine, 1));
    crew.tap(&Act::Send(Command::Engine(EngineCommand::ResetUsed)));
    assert!(crew.flier.suite.engine.fuel_used().unwrap() < 0.05);
}

#[test]
fn the_page_menu_changes_the_map() {
    let mut crew = Crew::aboard();
    let traffic = crew.flier.suite.settings.map.layers.traffic;
    crew.key(crate::unit::Key::Menu);
    crew.tap_on(|act| {
        matches!(act, Act::Send(Command::Set(Setting::Map(map))) if map.layers.traffic != traffic)
    });
    assert_ne!(crew.flier.suite.settings.map.layers.traffic, traffic);
}

#[test]
fn the_waypoint_page_starts_with_an_airport_and_has_it_whole() {
    let mut crew = Crew::aboard();
    crew.unit.state.show(Page::Waypoint);
    crew.look();
    let shown = crew.unit.state.subject(&crew.flier.suite).unwrap();
    assert_eq!(shown.ident, "KTST");
    assert!(crew.unit.cache.detail("KTST").is_some());
    crew.tap(&Act::Tab(Tabs::Waypoint, RUNWAYS));
    assert!(!crew.offers(|act| *act == Act::Map(MapAct::Look)));
}

#[test]
fn the_checklists_are_offered_only_with_a_file_on_the_card() {
    let mut crew = Crew::aboard();
    let list = Act::Show(Page::Checklists);
    let mut setup = crew.flier.suite.settings.display;
    setup.checklist_page = true;
    crew.flier.send(Command::Set(Setting::Display(setup)));
    let offered = |crew: &mut Crew| {
        crew.unit.state.show(Page::Map);
        crew.open(Popup::MainMenu);
        let menu = crew.offers(|act| *act == list);
        crew.key(Key::Back);
        let turns = main_pages(&crew.flier.suite).contains(&Page::Checklists);
        assert_eq!(menu, turns);
        menu
    };
    assert!(!offered(&mut crew));
    insert(&mut crew, file(&ours()));
    assert!(offered(&mut crew));
    // The page says what is wrong with one that is damaged.
    insert(&mut crew, damaged());
    assert!(offered(&mut crew));
    insert(&mut crew, None);
    assert!(!offered(&mut crew));
}

/// Page 142, whose figure is a pixel of the display to a pixel. The names stand in one frame
/// while a knob turns the pages, and only then.
#[test]
fn the_bar_of_the_page_frames_the_names_and_lights_the_present_one() {
    let mut crew = Crew::aboard();
    let bar = Rect::new(720.0, 712.0, 560.0, 34.0);
    let frames = |crew: &Crew| {
        let marks = crew.painted_in(bar, Theme::FOCUS).into_iter();
        let frames = marks.filter(|mark| mark.shape == Shape::Outline);
        let edges = frames.map(|mark| [mark.at[0].x, mark.at[0].y, mark.at[2].x, mark.at[2].y]);
        edges.collect::<Vec<_>>()
    };
    let [[left, top, right, foot]] = frames(&crew)[..] else {
        panic!("one frame");
    };
    assert_eq!([top, right, foot], [715.0, 1_278.0, 743.0]);
    let named = |page: Page| page_names(page)[1];
    let place = |crew: &Crew, name: &str| {
        let mut words = crew.words(name).into_iter();
        words.find(|word| bar.contains(word.at[0]) && word.at[0].x > left)
    };
    let pages = main_pages(&crew.flier.suite);
    for present in &pages {
        crew.unit.state.show(*present);
        crew.look();
        let mut last = left;
        // The list moves: those at its ends may be out of sight.
        for page in &pages {
            let Some(word) = place(&crew, named(*page)) else {
                assert_ne!(page, present);
                continue;
            };
            assert!(word.at[0].x > last && word.at[0].x < right, "{page:?}");
            assert_eq!(word.colour == Theme::WHITE, page != present, "{page:?}");
            last = word.at[0].x;
        }
    }
    crew.open(Popup::SelectPage);
    assert!(frames(&crew).is_empty());
}
