//! The options and the setup of the flight instruments, and the work of the knobs.

use std::time::Duration;

use sim_glass::{Knob, Rect, Theme, pt};

use sim3x_avionics::Command;
use sim3x_avionics::command::{NavCommand, RadioCommand, Select, Setting, TunerId};
use sim3x_avionics::demo::{Flier, LOCALIZER_KHZ};
use sim3x_avionics::suite::nav::BearingSource;
use sim3x_avionics::suite::settings::{Inset, KnobAction, PfdSetup};

use super::choosing::opens_list;
use super::crew::Crew;
use super::ink::Ink;
use super::instruments::layout;
use super::painted::Shape;
use super::setup::{choose, reach};
use crate::unit::Key;
use crate::unit::act::{Act, Entry, KeyCap, Nearest, Page, Popup, Setup};

fn set_up(crew: &mut Crew, change: impl FnOnce(&mut PfdSetup)) {
    let mut pfd = crew.flier.suite.settings.pfd;
    change(&mut pfd);
    crew.flier.send(Command::Set(Setting::Pfd(pfd)));
    crew.pass(0.1);
}

#[test]
fn a_touch_of_the_compass_opens_the_options_beside_the_map_and_without_it() {
    let mut crew = Crew::aboard();
    for split in [true, false] {
        assert_eq!(crew.unit.state.split, split);
        // The letters turn with the card, so one of them stands in its lower half.
        let marks = "NESW".chars().map(|letter| crew.words(&letter.to_string()));
        let lowest = marks.flatten().map(|mark| mark.middle());
        let lowest = lowest.reduce(|low, at| if at.y > low.y { at } else { low });
        crew.finger(&[lowest.unwrap()]);
        assert_eq!(crew.top(), Some(&Popup::PfdOptions), "split: {split}");
        let more = |act: &Act| *act == Act::Instead(Popup::Setup(Setup::Pfd));
        assert!(crew.is_called(more, "More"));
        crew.tap_on(more);
        assert_eq!(crew.top(), Some(&Popup::Setup(Setup::Pfd)));
        crew.key(Key::Back);
        crew.hold(Key::Back);
    }
}

#[test]
fn another_touch_of_the_compass_returns_from_the_options() {
    for split in [true, false] {
        let mut crew = Crew::aboard();
        if !split {
            crew.hold(Key::Back);
        }
        let hits = crew.unit.hits.iter();
        let compass = hits
            .rev()
            .find(|hit| hit.action == Act::Open(Popup::PfdOptions) && hit.rect.centre().y > 400.0);
        let compass = compass.unwrap().rect;
        // Its left side stays in sight beside the window on the whole screen as well.
        let at = pt(compass.x + 20.0, compass.centre().y);
        crew.finger(&[at]);
        assert_eq!(crew.unit.state.popups, [Popup::PfdOptions], "{split}");
        crew.finger(&[at]);
        assert!(crew.unit.state.popups.is_empty(), "{split}");
    }
}

#[test]
fn the_menu_key_goes_on_from_the_options_to_the_main_menu() {
    let mut crew = Crew::aboard();
    crew.hold(Key::Back);
    crew.key(Key::Menu);
    assert_eq!(crew.top(), Some(&Popup::PfdOptions));
    crew.key(Key::Menu);
    assert_eq!(crew.unit.state.popups, [Popup::MainMenu]);
    crew.key(Key::Menu);
    assert!(crew.unit.state.popups.is_empty());
}

#[test]
fn a_page_without_a_menu_says_there_are_no_options() {
    let mut crew = Crew::aboard();
    let mut told = |page: Page| {
        crew.unit.state.show(page);
        crew.look();
        crew.key(Key::Menu);
        assert_eq!(crew.top(), Some(&Popup::PageMenu));
        let told = crew.words("No Options").len();
        crew.key(Key::Back);
        told
    };
    assert_eq!(told(Page::Nearest(Nearest::Vor)), 1);
    assert_eq!(told(Page::Nearest(Nearest::Airport)), 0);
    assert_eq!(told(Page::Map), 0);
}

#[test]
fn the_minimums_are_in_amber_on_their_button_once_they_are_reached() {
    let mut crew = Crew::aboard();
    crew.open(Popup::PfdOptions);
    assert!(crew.is_called(|act| *act == Act::Enter(Entry::Minimums), "Set..."));
    crew.unit.state.popups.clear();
    crew.flier
        .send(Command::Select(Select::Minimums(Some(2_500.0))));
    crew.flier.fault = |sensed| {
        if let Some(air) = &mut sensed.air {
            air.vs_fpm = -500.0;
        }
    };
    crew.open(Popup::PfdOptions);
    for (altitude_ft, colour) in [
        (2_700.0, Theme::CYAN),
        (2_590.0, Theme::CYAN),
        (2_495.0, Theme::YELLOW),
        (2_700.0, Theme::CYAN),
    ] {
        crew.flier.altitude_ft = altitude_ft;
        crew.pass(0.3);
        let mut hits = crew.unit.hits.iter().rev();
        let button = hits.find(|hit| hit.action == Act::Enter(Entry::Minimums));
        let button = button.unwrap().rect;
        let ink = Ink::of(crew.frame());
        let mut words = ink.words_in(button);
        assert!(
            words.any(|word| word.text == "2500" && word.colour == colour),
            "{altitude_ft}"
        );
        assert_eq!(ink.measured("2500", "FT"), 1);
    }
}

#[test]
fn the_minimums_can_be_entered_and_turned_off_from_the_options() {
    let mut crew = Crew::aboard();
    crew.open(Popup::PfdOptions);
    crew.tap(&Act::Enter(Entry::Minimums));
    assert!(matches!(crew.top(), Some(Popup::Pad(_))));
    for digit in ['2', '5', '0', '0'] {
        crew.tap(&Act::Key(KeyCap::Type(digit)));
    }
    crew.tap(&Act::Key(KeyCap::Enter));
    assert_eq!(crew.flier.suite.selections.minimums_ft, Some(2_500.0));
    crew.tap(&Act::Enter(Entry::Minimums));
    crew.tap(&Act::SendClose(Command::Select(Select::Minimums(None))));
    assert_eq!(crew.flier.suite.selections.minimums_ft, None);
}

#[test]
fn the_setup_has_the_names_and_the_values_of_the_guide() {
    let mut crew = Crew::aboard();
    let pfd = |crew: &Crew| crew.flier.suite.settings.pfd;
    crew.open(Popup::Setup(Setup::Pfd));
    choose(&mut crew, "Press To Toggle Knob Action", "On");
    assert!(pfd(&crew).press_toggles_knob);
    for (name, shown) in [("Hide", false), ("Show", true)] {
        choose(&mut crew, "Standard Rate Turn Bank Angle Pointers", name);
        assert_eq!(pfd(&crew).standard_rate, shown);
    }
    // Synchronised as the power comes on.
    assert!(pfd(&crew).baro_sync);
    for (name, synced) in [("Disabled", false), ("Enabled", true)] {
        choose(&mut crew, "SFD Baro Sync", name);
        assert_eq!(pfd(&crew).baro_sync, synced);
    }
    crew.key(Key::Back);
    crew.open(Popup::Setup(Setup::Director));
    choose(&mut crew, "Indicator Type", "Dual Cue");
    assert!(pfd(&crew).dual_cue);
}

#[test]
fn the_page_and_the_layout_to_start_with_have_the_same_name() {
    let mut crew = Crew::aboard();
    crew.open(Popup::Setup(Setup::Display));
    assert_eq!(crew.words("Startup Page").len(), 2);
}

#[test]
fn a_name_too_long_for_its_half_of_the_row_takes_two_lines() {
    let mut crew = Crew::aboard();
    crew.open(Popup::Setup(Setup::Pfd));
    let name = "Standard Rate Turn Bank Angle Pointers";
    reach(&mut crew, |act| opens_list(act, name));
    let lines = ["Standard Rate Turn Bank", "Angle Pointers"];
    let [first, second] = lines.map(|line| crew.words(line)[0].at[0]);
    assert!((first.x - second.x).abs() < 0.1 && second.y - first.y > 10.0);
}

#[test]
fn a_press_gives_each_knob_the_work_of_the_other_for_ten_seconds() {
    let mut crew = Crew::aboard();
    crew.hold(Key::Back);
    set_up(&mut crew, |pfd| {
        pfd.press_toggles_knob = true;
        pfd.other_knob = KnobAction::DirectorBaro;
    });
    let legends = |crew: &Crew| {
        let foot = crate::unit::painter::SCREEN;
        let place = |word: &str| {
            let words = crew.words(word).into_iter();
            let mut low = words.filter(|mark| mark.at[0].y > foot.bottom() - 24.0);
            low.next().map(|mark| mark.at[0].x < foot.centre().x)
        };
        [place("Altitude"), place("Baro")]
    };
    let (at_rest, swapped) = ([Some(true), Some(false)], [Some(false), Some(true)]);
    assert_eq!(legends(&crew), at_rest);
    for knob in [Knob::Left, Knob::Right] {
        crew.press(knob);
        assert_eq!(legends(&crew), swapped, "{knob:?}");
        let baro = crew.flier.suite.selections.baro_inhg;
        crew.turn(Knob::Left, false, 3);
        let selected = crew.flier.suite.selections;
        assert!((selected.baro_inhg - baro - 0.03).abs() < 1e-6);
        crew.turn(Knob::Right, true, 4);
        let turned = crew.flier.suite.selections.heading_deg - selected.heading_deg;
        assert!((turned - 4.0).abs() < 1e-6);
        // Ten seconds after the last turn.
        crew.now += Duration::from_secs_f64(9.7);
        crew.look();
        assert_eq!(legends(&crew), swapped);
        crew.now += Duration::from_secs_f64(0.4);
        crew.look();
        assert_eq!(legends(&crew), at_rest);
        // Or at once with another press.
        crew.press(knob);
        crew.press(knob);
        assert_eq!(legends(&crew), at_rest);
    }
}

#[test]
fn beside_the_map_only_the_knob_of_the_instruments_changes_its_work() {
    let mut crew = Crew::aboard();
    set_up(&mut crew, |pfd| pfd.press_toggles_knob = true);
    crew.press(Knob::Left);
    let baro = crew.flier.suite.selections.baro_inhg;
    crew.turn(Knob::Left, false, 2);
    assert!((crew.flier.suite.selections.baro_inhg - baro - 0.02).abs() < 1e-6);
    crew.page_knob(1);
    assert_eq!(crew.unit.state.page, Page::Charts);
}

#[test]
fn a_touch_resets_the_accelerometer_in_its_small_window() {
    let mut crew = Crew::aboard();
    crew.hold(Key::Back);
    set_up(&mut crew, |pfd| pfd.insets = [Inset::GMeter, Inset::Off]);
    crew.flier.hands = Some([50.0, 0.0]);
    crew.flier.roll_deg = 50.0;
    crew.pass(1.0);
    crew.flier.hands = Some([0.0, 0.0]);
    crew.flier.roll_deg = 0.0;
    crew.pass(1.0);
    let most = |crew: &Crew| crew.flier.suite.flight.g_extremes.unwrap()[1];
    assert!(most(&crew) > 1.4, "{}", most(&crew));
    let title = crew.words("G Meter")[0].middle();
    // The dial lies on the window's black ground, not under it.
    let painted = crew.painted();
    let lies = |wanted: &dyn Fn(&super::painted::Mark) -> bool| painted.iter().position(wanted);
    let below = pt(title.x, title.y + 60.0);
    let ground = lies(&|mark| {
        mark.shape == Shape::Filled && mark.colour == Theme::BLACK && mark.covers(below)
    });
    let dial = lies(&|mark| mark.shape == Shape::Word("G UNITS".to_owned()));
    assert!(ground.is_some() && dial > ground, "{ground:?} {dial:?}");
    crew.finger(&[pt(title.x, title.y + 60.0)]);
    assert!(most(&crew) < 1.1, "{}", most(&crew));
}

#[test]
fn without_a_plan_the_satellites_give_a_bearing_pointer_nothing_to_point_at() {
    let mut crew = Crew::aboard();
    crew.hold(Key::Back);
    let pointer = |crew: &Crew| {
        let card = Rect::centred(layout().compass, 180.0, 180.0);
        let marks = crew.painted_in(card, Theme::CYAN);
        marks.iter().any(|mark| mark.shape == Shape::Stroke)
    };
    let gps = Command::Nav(NavCommand::Bearing(0, BearingSource::Gps));
    crew.flier.send(gps.clone());
    crew.pass(0.5);
    assert!(pointer(&crew) && crew.words("NO DATA").is_empty());
    crew.flier = Flier::at(270.0, 20.0, 90.0);
    crew.flier.send(gps);
    crew.pass(0.5);
    assert!(crew.flier.suite.fms.leg.is_none());
    assert!(!pointer(&crew) && crew.reads("NO DATA", Theme::CYAN));
}

#[test]
fn a_localizer_is_no_source_of_a_bearing() {
    let mut crew = Crew::aboard();
    crew.hold(Key::Back);
    for command in [
        Command::Radio(RadioCommand::Active(TunerId::Nav(0), LOCALIZER_KHZ)),
        Command::Nav(NavCommand::Bearing(0, BearingSource::Vloc(0))),
    ] {
        crew.flier.send(command);
    }
    crew.flier.fly(0.5);
    let near = crew.flier.suite.sensed.nav[0].is_some();
    crew.pass(0.1);
    assert_eq!(crew.words("ILS").len(), usize::from(near));
    assert!(near && crew.words("NAV1").is_empty());
    assert_eq!(crew.flier.suite.nav.bearings[0].bearing_deg, None);
}

/// Page 20 has the six of them, and a window beside the compass says which it is.
#[test]
fn each_window_beside_the_compass_is_the_one_that_was_chosen() {
    let mut crew = Crew::aboard();
    crew.hold(Key::Back);
    let list = |crew: &mut Crew, title: &str, name: &str| {
        crew.open(Popup::PfdOptions);
        crew.set(title, name);
        crew.unit.state.popups.clear();
        crew.pass(0.1);
    };
    for (index, side) in ["Left Inset Window", "Right Inset Window"]
        .into_iter()
        .enumerate()
    {
        for (name, inset) in [
            ("Map", Inset::Map),
            ("Traffic", Inset::Traffic),
            ("Flight Plan", Inset::FlightPlan),
            ("Nearest Airports", Inset::NearestAirports),
            ("G Meter", Inset::GMeter),
            ("Off", Inset::Off),
        ] {
            let left = |crew: &Crew| {
                if inset == Inset::Map {
                    let windows = layout().insets(&crew.flier.suite);
                    let map = crew.unit.hits.iter().find(|hit| {
                        hit.action == Act::Show(Page::Map) && windows.contains(&hit.rect)
                    });
                    return map.map(|hit| hit.rect.centre().x < layout().compass.x);
                }
                let title = if inset == Inset::FlightPlan {
                    "Active Flight Plan"
                } else {
                    name
                };
                let words = crew.words(title).into_iter();
                let mut beside = words.filter(|word| word.at[0].y > layout().compass.y - 150.0);
                beside.next().map(|word| word.at[0].x < layout().compass.x)
            };
            assert_eq!(left(&crew), None, "{name} before");
            list(&mut crew, side, name);
            assert_eq!(crew.flier.suite.settings.pfd.insets[index], inset);
            let shown = (inset != Inset::Off).then_some(index == 0);
            assert_eq!(left(&crew), shown, "{side} {name}");
        }
    }
}

/// Pages 22 and 23: each switch turns what its name says, and the knobs of the other side
/// have three kinds of work.
#[test]
fn each_row_of_the_setup_changes_what_it_names() {
    let mut crew = Crew::aboard();
    crew.hold(Key::Back);
    let pfd = |crew: &Crew| crew.flier.suite.settings.pfd;
    type Switch = (&'static str, fn(&PfdSetup) -> bool);
    let switches: [Switch; 5] = [
        ("Lateral Deviation", |pfd| pfd.lateral_deviation),
        ("Synthetic Vision", |pfd| pfd.synthetic_vision),
        ("Flt Path Marker", |pfd| pfd.flight_path_marker),
        ("Pathways", |pfd| pfd.pathways),
        ("Traffic", |pfd| pfd.traffic),
    ];
    crew.open(Popup::Setup(Setup::Pfd));
    for (name, _) in switches {
        for (word, on) in [("Off", false), ("On", true)] {
            choose(&mut crew, name, word);
            // The others stay as they were, which is on.
            for (other, value) in switches {
                assert_eq!(value(&pfd(&crew)), on || other != name, "{name} {other}");
            }
        }
    }
    for (name, work) in [
        ("FD Bug/Baro", KnobAction::DirectorBaro),
        ("Heading/Altitude", KnobAction::HeadingAltitude),
        ("Course/Baro", KnobAction::CourseBaro),
    ] {
        choose(&mut crew, "Right Side Knob Action", name);
        assert_eq!(pfd(&crew).other_knob, work);
    }
}

/// Page 22: tapes or round gauges, and an attitude over the whole screen or in a round gauge.
#[test]
fn the_instruments_are_tapes_or_round_gauges() {
    let mut crew = Crew::aboard();
    crew.hold(Key::Back);
    set_up(&mut crew, |pfd| pfd.synthetic_vision = false);
    let mut look = |title: &str, name: &str| {
        crew.open(Popup::Setup(Setup::Pfd));
        choose(&mut crew, title, name);
        crew.unit.state.popups.clear();
        crew.pass(0.1);
        let marks = crew.painted();
        let dials = marks
            .iter()
            .filter(|mark| matches!(mark.shape, Shape::Disc(radius) if radius > 90.0));
        // The line of the horizon goes on behind the tapes, or ends at the gauge.
        let wide = marks.iter().any(|mark| {
            mark.shape == Shape::Stroke
                && mark.colour == Theme::WHITE
                && mark.at.len() == 2
                && (mark.at[0].x - mark.at[1].x).abs() > 1_000.0
        });
        (dials.count(), wide)
    };
    assert_eq!(look("PFD Presentation", "Tapes"), (1, true), "the compass");
    let (dials, wide) = look("PFD Presentation", "Round Gauges");
    assert!(dials >= 4 && wide, "{dials}");
    let (round, wide) = look("Attitude Presentation", "Round Gauge");
    assert!(round >= dials && !wide, "{round}");
    assert_eq!(look("Attitude Presentation", "Full Screen"), (dials, true));
    assert_eq!(look("PFD Presentation", "Tapes"), (1, true));
}
