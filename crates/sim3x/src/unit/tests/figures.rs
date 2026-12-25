//! Where the windows have their buttons, as the full size figures of the guide show them.

use sim_glass::{HitRegion, Rect, Theme, pt};

use sim3x_avionics::command::{AudioSwitch, Command, RadioCommand, Setting, TunerId};
use sim3x_avionics::suite::fms::PlanCommand;
use sim3x_avionics::suite::radios::{Isolation, TransponderMode};
use sim3x_avionics::suite::settings::{MapSetup, MapType};

use super::album::{keypad, show_page};
use super::checklists::{file, insert, ours};
use super::choosing::opens_list;
use super::crew::Crew;
use super::drawn::projection;
use super::ink::Ink;
use super::painted::Shape;
use crate::unit::act::{
    Act, Entry, HazardAct, KeyCap, MapAct, Page, PlanWindow, PointFor, Popup, RadioWindow, Setup,
    Tabs,
};
use crate::unit::level::Level;
use crate::unit::planning::Worked;
use crate::unit::{Key, popup};

mod areas;
mod bar;
mod databases;
mod fuel;
mod hazards;
mod info;
mod insets;
mod logs;
mod map;
mod menus;
mod options;
mod pages;
mod plans;
mod reaching;
mod setup;
mod strips;
mod tools;
mod traffic;
mod waypoint;
mod weather;

/// How far a place may be from where the figure has it, pixels.
const NEAR_PX: f32 = 1.0;

/// The window on top.
fn window(crew: &Crew) -> Rect {
    window_above(crew, 400.0)
}

/// The window on top that is higher than `least`.
fn window_above(crew: &Crew, least: f32) -> Rect {
    let mut hits = crew.unit.hits.iter().rev();
    let window = hits.find(|hit| hit.action == Act::Nothing && hit.rect.h > least);
    window.unwrap().rect
}

/// Where the button is that does what `wanted` accepts, from the corner of the window.
fn button(crew: &Crew, wanted: impl Fn(&Act) -> bool) -> [f32; 4] {
    placed(crew, window(crew), wanted)
}

/// The same from the corner of `area`.
fn placed(crew: &Crew, area: Rect, wanted: impl Fn(&Act) -> bool) -> [f32; 4] {
    let mut hits = crew.unit.hits.iter().rev();
    from(area, hits.find(|hit| wanted(&hit.action)).unwrap().rect)
}

fn from(area: Rect, rect: Rect) -> [f32; 4] {
    [rect.x - area.x, rect.y - area.y, rect.w, rect.h]
}

fn assert_near(what: &str, found: [f32; 4], figure: [f32; 4]) {
    let near = found.iter().zip(figure);
    let near = near.fold(true, |near, (a, b)| near && (a - b).abs() <= NEAR_PX);
    assert!(near, "{what}: {found:?} for {figure:?}");
}

/// Page 363: the page of 559 by 685 pixels with the map, three tabs and their settings.
#[test]
fn the_setup_of_the_map_is_laid_out_as_in_the_figure() {
    let mut crew = Crew::aboard();
    crew.open(Popup::Setup(Setup::Map));
    crew.tap(&Act::Tab(Tabs::MapSetup, 2));
    let page = window(&crew);
    assert_near("page", [0.0, 0.0, page.w, page.h], [0.0, 0.0, 560.0, 685.0]);
    for (index, left) in [(0, 33.0), (1, 203.0), (2, 373.0)] {
        let tab = |act: &Act| *act == Act::Tab(Tabs::MapSetup, index);
        assert_near("tab", button(&crew, tab), [left, 251.0, 160.0, 40.0]);
    }
    for (name, top) in [("Track Log", 333.0), ("Track Record Mode", 458.0)] {
        let setting = |act: &Act| opens_list(act, name);
        assert_near(name, button(&crew, setting), [286.0, top, 253.5, 76.0]);
    }
    // A light bar of four pixels beside them tells how much of the list is in sight.
    let mut bars = crew.painted();
    bars.retain(|mark| mark.shape == Shape::Filled && mark.colour == Theme::FRAME);
    let [bar] = bars.as_slice() else {
        panic!("{bars:?}");
    };
    let sides = [bar.at[0].x, bar.at[1].x].map(|x| x - page.x);
    assert_eq!(sides, [549.0, 553.0]);
    // The next row begins to show, but none of its buttons.
    let hidden = |hit: &&HitRegion<Act>| hit.rect.w <= 0.0 || hit.rect.h <= 0.0;
    assert_eq!(crew.unit.hits.iter().filter(hidden).count(), 0);
}

/// Page 363.
#[test]
fn the_options_of_the_map_lie_as_in_the_figure() {
    let mut crew = Crew::aboard();
    crew.key(Key::Menu);
    let window = window(&crew);
    assert_near(
        "window",
        [0.0, 0.0, window.w, window.h],
        [0.0, 0.0, 548.0, 481.0],
    );
    let now = crew.flier.suite.settings.map;
    let sets = |wanted: fn(&mut MapSetup)| {
        let mut then = now;
        wanted(&mut then);
        move |act: &Act| *act == Act::Send(Command::Set(Setting::Map(then)))
    };
    let vfr = sets(|map| map.map_type = MapType::Vfr);
    assert_near("VFR", button(&crew, vfr), [20.0, 55.0, 128.0, 79.0]);
    let terrain = sets(|map| map.layers.terrain = !map.layers.terrain);
    assert_near(
        "Terrain",
        button(&crew, terrain),
        [20.0, 153.0, 119.5, 79.0],
    );
    let animate = |act: &Act| *act == Act::Hazard(HazardAct::Animate);
    assert_near(
        "Animate",
        button(&crew, animate),
        [156.0, 251.0, 119.5, 79.0],
    );
    let set_up = |act: &Act| *act == Act::Instead(Popup::Setup(Setup::Map));
    assert_near("Set Up", button(&crew, set_up), [308.0, 55.0, 119.5, 79.0]);
    // There is nothing between that and the legend.
    let column = |hit: &&HitRegion<Act>| (hit.rect.x - window.x - 308.0).abs() <= NEAR_PX;
    let rows = crew.unit.hits.iter().filter(column);
    let rows: Vec<f32> = rows.map(|hit| (hit.rect.y - window.y).round()).collect();
    assert_eq!(rows, [55.0, 251.0, 349.0]);
    // The steps of the detail are the parts of its bar.
    for (step, top) in [(1, 134.5), (2, 223.5), (3, 312.0)] {
        let part = |act: &Act| *act == Act::Map(MapAct::Declutter(step));
        let mut hits = crew.unit.hits.iter();
        let rect = hits.find(|hit| part(&hit.action)).unwrap().rect;
        let found = [rect.x - window.x, rect.y - window.y, rect.w, rect.h];
        assert_near("detail", found, [452.0, top, 71.0, 88.5]);
    }
}

fn is_point(index: usize) -> impl Fn(&Act) -> bool {
    move |act| *act == Act::Open(Popup::Plan(PlanWindow::Point(index)))
}

/// Page 169, whose first row of pixels is the second beneath the data bar and whose first
/// column is the third of the page.
#[test]
fn the_page_of_the_flight_plan_lies_as_in_the_figure() {
    let mut crew = Crew::aboard();
    show_page(&mut crew, Page::Plan);
    let page = popup::area(&crew.flier.suite);
    let map = from(page, projection(&crew).rect);
    assert_near("map", map, [10.0, 9.0, 547.0, 229.0]);
    let first = placed(&crew, page, is_point(0));
    assert_near("the first point", first, [47.0, 330.0, 317.0, 77.0]);
    let second = placed(&crew, page, is_point(1));
    assert_near("the second point", second, [47.0, 427.0, 317.0, 77.0]);
    for (place, left) in [(0, 365.0), (1, 461.0)] {
        let column = |act: &Act| matches!(act, Act::Open(Popup::Choices(choices)) if choices.title == "Data Field");
        let columns = crew.unit.hits.iter().filter(|hit| column(&hit.action));
        let columns: Vec<Rect> = columns.map(|hit| hit.rect).collect();
        assert_near(
            "column",
            from(page, columns[place]),
            [left, 255.0, 91.0, 59.0],
        );
    }
}

#[test]
fn the_list_of_the_plan_follows_the_active_leg_and_stays_where_it_is_drawn() {
    let mut crew = Crew::aboard();
    let load = PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: "R09".to_owned(),
        transition: Some("ALPHA".to_owned()),
        activate: false,
    };
    crew.flier.send(Worked::Navigator.command(load));
    crew.look();
    let last = crew.flier.suite.fms.plan.legs.len() - 1;
    show_page(&mut crew, Page::Plan);
    assert!(crew.offers(is_point(0)) && !crew.offers(is_point(last)));
    let activate = PlanCommand::ActivateLeg(last);
    crew.flier.send(Worked::Navigator.command(activate));
    crew.look();
    assert!(crew.offers(is_point(last)) && crew.offers(is_point(last - 1)));
    // The pilot looks at the beginning, and the display leaves it there.
    let from = crew.place(is_point(last - 1)).unwrap();
    let down = |by: f32| pt(from.x, from.y + by);
    for _ in 0..4 {
        crew.finger(&[from, down(60.0), down(180.0)]);
    }
    crew.pass(1.0);
    assert!(crew.offers(is_point(0)));
}

/// A button is lit from above and has the colour of the window it is on: the installation
/// manual shows the display pixel by pixel, on its pages 567 and 615.
#[test]
fn a_button_is_of_the_colour_of_its_window_beneath_the_light_on_its_top() {
    let mut crew = Crew::aboard();
    crew.key(Key::Menu);
    let animate = |act: &Act| *act == Act::Hazard(HazardAct::Animate);
    let button = crew.place(animate).unwrap();
    let at = |down: f32| pt(button.x - 50.0, button.y - 39.5 + down);
    let colour = |down: f32| {
        let mut painted = crew.painted();
        painted.retain(|mark| mark.shape == Shape::Filled && mark.covers(at(down)));
        painted.pop().unwrap().colour
    };
    // As the pictures have them this far beneath the middle of the line round the button,
    // whose brightest row is three quarters of a pixel higher.
    for (down, grey) in [
        (1.5, 93.0),
        (77.5, 92.0),
        (8.0, 62.0),
        (12.0, 47.0),
        (18.0, 28.0),
        (26.0, 11.0),
        (30.0, 8.0),
        (60.0, 1.0),
    ] {
        let shown = f32::from(colour(down).r);
        assert!((shown - grey).abs() <= 5.0, "{down}: {shown} for {grey}");
    }
    assert_eq!(colour(60.0), Theme::WINDOW);
}

/// A keypad on the screen.
fn dialling(entry: Entry) -> Crew {
    let mut crew = Crew::aboard();
    keypad(&mut crew, entry);
    crew
}

/// Asserts that the keys lie where the figure has them.
fn assert_keys(crew: &Crew, size: [f32; 2], keys: &[(KeyCap, [f32; 4])]) {
    let window = window(crew);
    let [w, h] = size;
    assert_near("window", [0.0, 0.0, window.w, window.h], [0.0, 0.0, w, h]);
    for (cap, figure) in keys {
        let presses = |act: &Act| *act == Act::Key(*cap);
        assert_near(&format!("{cap:?}"), button(crew, presses), *figure);
    }
}

/// Page 26: the window of 579 by 572 pixels at 1.055 to one.
#[test]
fn the_keypad_with_letters_lies_as_in_the_figure() {
    let mut crew = dialling(Entry::Point(PointFor::Direct));
    crew.flier.suite.settings.display.alphabetical_keys = false;
    crew.look();
    let keys = [
        (KeyCap::Backspace, [460.0, 28.5, 82.0, 68.0]),
        (KeyCap::Type('1'), [8.6, 141.4, 50.0, 50.0]),
        (KeyCap::Type('0'), [490.1, 141.4, 50.0, 50.0]),
        (KeyCap::Type('Q'), [9.0, 208.5, 49.5, 68.0]),
        (KeyCap::Type('P'), [490.5, 208.5, 49.5, 68.0]),
        (KeyCap::Type('A'), [36.0, 286.5, 49.5, 68.0]),
        (KeyCap::Type('L'), [464.0, 286.5, 49.5, 68.0]),
        (KeyCap::Type('Z'), [63.0, 364.0, 49.5, 68.0]),
        (KeyCap::Type(' '), [438.0, 364.0, 102.0, 68.0]),
        (KeyCap::Enter, [440.0, 467.0, 101.0, 68.0]),
    ];
    assert_keys(&crew, [549.0, 542.0], &keys);
}

/// Pages 99 and 103: 355 and 307 pixels wide at 1 to 1.546.
#[test]
fn the_keypads_of_the_radios_lie_as_in_the_figures() {
    let com = [
        (KeyCap::Backspace, [396.0, 53.0, 112.0, 80.0]),
        (KeyCap::Type('1'), [146.5, 159.0, 78.0, 78.0]),
        (KeyCap::Type('9'), [324.5, 341.0, 78.0, 78.0]),
        (KeyCap::Type('0'), [235.5, 432.0, 78.0, 78.0]),
        (KeyCap::Transfer, [286.0, 537.0, 112.0, 80.0]),
        (KeyCap::Enter, [419.0, 537.0, 112.0, 80.0]),
    ];
    let crew = dialling(Entry::Frequency(TunerId::Com(0)));
    assert_keys(&crew, [549.0, 637.0], &com);
    let volume = Popup::Radio(RadioWindow::Volume(Level::Com(0)));
    let volume = |act: &Act| *act == Act::Open(volume.clone());
    assert_near("Volume", button(&crew, volume), [419.0, 437.0, 112.0, 80.0]);
    let nav = [
        (KeyCap::Backspace, [338.0, 53.0, 117.0, 80.0]),
        (KeyCap::Type('1'), [109.5, 159.0, 78.0, 78.0]),
        (KeyCap::Transfer, [182.0, 532.0, 117.0, 80.0]),
        (KeyCap::Enter, [319.0, 532.0, 117.0, 80.0]),
    ];
    let crew = dialling(Entry::Frequency(TunerId::Nav(0)));
    assert_keys(&crew, [475.0, 637.0], &nav);
    // The others have no figure: they are keypads like these.
    let crew = dialling(Entry::Altitude);
    assert_keys(&crew, [475.0, 637.0], &[nav[0], nav[1], nav[3]]);
}

/// Page 131: 253 pixels wide at 1 to 1.704.
#[test]
fn the_keypad_of_the_code_lies_as_in_the_figure() {
    let crew = dialling(Entry::Code);
    let standby = KeyCap::Mode(TransponderMode::Standby);
    let automatic = KeyCap::Mode(TransponderMode::Altitude);
    let keys = [
        (KeyCap::Backspace, [293.0, 48.0, 118.0, 80.0]),
        (KeyCap::Type('0'), [43.5, 146.0, 78.0, 78.0]),
        (KeyCap::Type('7'), [310.5, 237.0, 78.0, 78.0]),
        (standby, [37.5, 365.0, 119.0, 80.0]),
        (automatic, [275.5, 365.0, 119.0, 80.0]),
        (KeyCap::Enter, [293.0, 542.0, 118.0, 80.0]),
    ];
    assert_keys(&crew, [432.0, 637.0], &keys);
}

/// The audio panel with one of its tabs in front.
fn audio(tab: usize) -> Crew {
    let mut crew = Crew::aboard();
    crew.open(Popup::Audio);
    crew.tap(&Act::Tab(Tabs::Audio, tab));
    crew
}

fn sends(command: RadioCommand) -> impl Fn(&Act) -> bool {
    move |act| *act == Act::Send(Command::Radio(command.clone()))
}

fn switches(switch: AudioSwitch) -> impl Fn(&Act) -> bool {
    sends(RadioCommand::Audio(switch))
}

/// Pages 110 and 111, one to one.
#[test]
fn the_audio_panel_lies_as_in_the_figure() {
    const SHORT: [f32; 2] = [119.5, 79.0];
    let crew = audio(0);
    let window = window(&crew);
    assert_near(
        "window",
        [0.0, 0.0, window.w, window.h],
        [0.0, 0.0, 549.0, 631.0],
    );
    let lies = |name: &str, found: [f32; 4], [x, y]: [f32; 2]| {
        assert_near(name, found, [x, y, SHORT[0], SHORT[1]]);
    };
    for (tab, x) in [(0, 17.0), (1, 148.0)] {
        let tab = |act: &Act| *act == Act::Tab(Tabs::Audio, tab);
        assert_near("tab", button(&crew, tab), [x, 35.0, 121.0, 60.0]);
    }
    let talk = |index| sends(RadioCommand::Microphone(index));
    lies("COM 1 MIC", button(&crew, talk(0)), [53.0, 274.5]);
    lies("COM 2 MIC", button(&crew, talk(1)), [193.0, 274.5]);
    let split = switches(AudioSwitch::Split);
    lies("Split COM", button(&crew, split), [123.0, 374.5]);
    let marker = switches(AudioSwitch::Marker);
    lies("Marker", button(&crew, marker), [375.0, 394.5]);
    let play = sends(RadioCommand::PlayBack);
    lies("Play", button(&crew, play), [193.0, 507.5]);
    let more = Popup::Radio(RadioWindow::MoreRadios);
    let more = |act: &Act| *act == Act::Open(more.clone());
    lies("More", button(&crew, more), [375.0, 507.5]);
}

/// Pages 112, 115 and 116.
#[test]
fn the_other_windows_of_the_audio_panel_lie_as_in_the_figures() {
    let crew = audio(1);
    let volume = |who| {
        let volume = Popup::Radio(RadioWindow::Volume(Level::Intercom(who)));
        button(&crew, |act| *act == Act::Open(volume.clone()))
    };
    assert_near("Pilot", volume(0), [106.0, 151.0, 160.0, 80.0]);
    assert_near("Copilot", volume(1), [286.0, 151.0, 160.0, 80.0]);
    assert_near("Passengers", volume(2), [196.0, 251.0, 160.0, 80.0]);
    let isolate = sends(RadioCommand::Isolate(Isolation::Crew));
    let isolate = button(&crew, isolate);
    assert_near("Crew Isolate", isolate, [286.0, 406.0, 160.0, 80.0]);

    let mut crew = audio(1);
    crew.open(Popup::Radio(RadioWindow::MoreIntercom));
    let muting = button(&crew, switches(AudioSwitch::RadioMutesIntercom));
    assert_near("Radio Mutes ICS", muting, [130.0, 243.0, 160.0, 80.0]);
    let spoken = button(&crew, switches(AudioSwitch::Intercom3d));
    assert_near("ICS 3D Audio", spoken, [220.0, 83.0, 160.0, 80.0]);

    let mut crew = audio(0);
    crew.open(Popup::Radio(RadioWindow::MoreRadios));
    let popup = window_above(&crew, 200.0);
    assert_near(
        "window",
        [0.0, 0.0, popup.w, popup.h],
        [0.0, 0.0, 459.0, 256.0],
    );
    let mute = placed(&crew, popup, switches(AudioSwitch::MonitorMute));
    assert_near("Monitor Mute", mute, [239.0, 50.0, 199.5, 79.0]);
    let speaker = placed(&crew, popup, switches(AudioSwitch::Speaker));
    assert_near("Speaker", speaker, [239.0, 150.0, 119.5, 79.0]);
}

/// Page 28: the window of 563 by 464 pixels at 1.025 to one.
#[test]
fn the_pages_to_select_lie_as_in_the_figure() {
    let mut crew = Crew::aboard();
    crew.open(Popup::SelectPage);
    let window = window(&crew);
    assert_near(
        "window",
        [0.0, 0.0, window.w, window.h],
        [0.0, 0.0, 549.0, 453.0],
    );
    let pages = [
        (Page::Map, [19.5, 48.0]),
        (Page::Plan, [426.6, 48.0]),
        (Page::Weather, [19.5, 188.4]),
        (Page::Engine, [19.5, 328.8]),
    ];
    for (page, [x, y]) in pages {
        let shows = |act: &Act| *act == Act::Show(page);
        assert_near(
            &format!("{page:?}"),
            button(&crew, shows),
            [x, y, 104.0, 104.0],
        );
    }
}

/// Pages 99, 115, 145 and 177: the name is 16 pixels beneath the top of a button, what is
/// set 9 beneath its middle. Pages 145 and 363: a menu ends beneath its last row.
#[test]
fn a_button_has_its_name_at_the_top_and_a_menu_ends_with_its_rows() {
    let crew = audio(1);
    let volume = Popup::Radio(RadioWindow::Volume(Level::Intercom(1)));
    let mut hits = crew.unit.hits.iter().rev();
    let place = hits.find(|hit| hit.action == Act::Open(volume.clone()));
    let place = place.unwrap().rect;
    let ink = Ink::of(crew.frame());
    let words = ink
        .words_in(place)
        .map(|word| (word.text.as_str(), word.at.y - place.y));
    let [.., (name, at), (value, beneath)] = words.collect::<Vec<_>>()[..] else {
        panic!("{place:?}");
    };
    assert_eq!([name, value], ["Copilot", "60%"]);
    assert!((at - 16.5).abs() <= NEAR_PX, "{at}");
    assert!((beneath - 49.3).abs() <= NEAR_PX, "{beneath}");

    for (page, rows) in [(Page::Waypoint, 3.0), (Page::Checklists, 2.0)] {
        let mut crew = Crew::aboard();
        insert(&mut crew, file(&ours()));
        show_page(&mut crew, page);
        crew.key(Key::Menu);
        let menu = window_above(&crew, 100.0);
        assert!((menu.h - (rows * 48.0 + 78.0)).abs() <= NEAR_PX, "{menu:?}");
        assert!(crew.lettered("for Main Menu") > 0);
    }
}
