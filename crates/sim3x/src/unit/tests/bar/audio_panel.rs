//! An aircraft's audio panel as the display has to do with it: worked from there, with keys of
//! its own, or none at all.

use sim_glass::Theme;

use sim3x_avionics::aircraft::{AudioPanelKind, n642sp};
use sim3x_avionics::command::{Command, RadioCommand, TunerId};
use sim3x_avionics::demo::Flier;
use sim3x_avionics::sensed::units::{ComFault, NavFault};

use super::super::crew::Crew;
use super::super::fitted::aboard;
use super::super::ink::Ink;
use super::super::setup::reach;
use super::super::windows::all_windows;
use super::{on_bar, order, send, shown_fields};
use crate::unit::act::{Act, Popup, RadioWindow, Setup};
use crate::unit::data_bar::HEIGHT;
use crate::unit::level::Level;

/// Under way in an aircraft with this kind of panel.
fn with(kind: AudioPanelKind) -> Crew {
    aboard(|aircraft| aircraft.fitted.audio_panel = kind)
}

/// Whether `popup` is the panel's page or one of its windows.
const fn is_its_window(popup: &Popup) -> bool {
    matches!(
        popup,
        Popup::Audio
            | Popup::Radio(
                RadioWindow::MoreRadios
                    | RadioWindow::MoreIntercom
                    | RadioWindow::Volume(Level::Intercom(_))
            )
    )
}

/// Whether `act` works the panel or leads to it.
const fn is_its(act: &Act) -> bool {
    match act {
        Act::Open(popup) | Act::Instead(popup) => is_its_window(popup),
        Act::Send(Command::Radio(command)) => matches!(
            command,
            RadioCommand::Hear(..)
                | RadioCommand::Microphone(_)
                | RadioCommand::Audio(_)
                | RadioCommand::Intercom(..)
                | RadioCommand::PlayBack
                | RadioCommand::Isolate(_)
        ),
        _ => false,
    }
}

/// The places from which the panel is worked or reached: the bar and the main menu.
fn ways(kind: AudioPanelKind) -> Vec<String> {
    let mut crew = with(kind);
    let mut ways = Vec::new();
    let mut look = |crew: &Crew, place: String| {
        if crew.unit.hits.iter().any(|hit| is_its(&hit.action)) {
            ways.push(place);
        }
    };
    look(&crew, "bar".to_owned());
    // The bar stays in reach over every window, and has been looked at.
    for popup in all_windows() {
        if is_its_window(&popup) {
            continue;
        }
        crew.open(popup.clone());
        crew.unit.hits.retain(|hit| hit.rect.y >= HEIGHT);
        look(&crew, format!("{popup:?}"));
        crew.unit.state.popups.clear();
        crew.look();
    }
    ways
}

/// 190-01115-01, section 31.4.26, and 190-02472-00, section 4.9.
#[test]
fn only_a_panel_that_is_worked_at_the_display_has_its_controls_there() {
    let [none, own_keys, remote] = [
        AudioPanelKind::None,
        AudioPanelKind::OwnKeys,
        AudioPanelKind::Remote,
    ]
    .map(ways);
    assert_eq!(remote, ["bar", "MainMenu"]);
    assert_eq!(own_keys, [""; 0]);
    assert_eq!(none, [""; 0]);
}

/// What there is no box of has no setup either.
#[test]
fn the_box_is_set_up_only_where_there_is_one() {
    for (kind, expected) in [
        (AudioPanelKind::None, false),
        (AudioPanelKind::OwnKeys, false),
        (AudioPanelKind::Remote, true),
    ] {
        let mut crew = with(kind);
        for row in [
            "Audio Panel Screen Side",
            "Audio Panel Controls",
            "Audio Panel Volume Shortcut",
        ] {
            let opens = |act: &Act| matches!(act, Act::Open(Popup::Choices(it)) if it.title == row);
            crew.open(Popup::Setup(Setup::DataBar));
            reach(&mut crew, opens);
            assert_eq!(crew.offers(opens), expected, "{kind:?}: {row}");
            crew.unit.state.popups.clear();
        }
    }
}

/// 190-02472-00, section 4.1: green is the frequency of the radio that is talked on, which a
/// panel has to tell the display.
#[test]
fn the_radio_that_is_talked_on_is_green_where_a_panel_selects_it() {
    let colours = |crew: &Crew| {
        let ink = Ink::of(crew.frame());
        [0, 1].map(|index| {
            let swap = send(RadioCommand::Swap(TunerId::Com(index)));
            let active = on_bar(crew, &swap).unwrap();
            let khz = crew.flier.suite.radios.com[usize::from(index)].active_khz;
            let shown = format!("{}.{:03}", khz / 1_000, khz % 1_000);
            let mut words = ink.words_in(active);
            words.find(|word| word.text == shown).unwrap().colour
        })
    };
    let (green, white) = (Theme::GREEN, Theme::WHITE);
    for (kind, first, second) in [
        (AudioPanelKind::None, [white; 2], [white; 2]),
        (AudioPanelKind::OwnKeys, [green, white], [white, green]),
        (AudioPanelKind::Remote, [green, white], [white, green]),
    ] {
        let mut crew = with(kind);
        assert_eq!(colours(&crew), first, "{kind:?}");
        let talk = Command::Radio(RadioCommand::Microphone(1));
        crew.flier.send(talk);
        crew.pass(0.1);
        assert_eq!(colours(&crew), second, "{kind:?}");
    }
}

/// 190-01115-01, section 31.4.26: the receiver of the markers is in the panel, and what it
/// hears stands on the flight display whoever works the panel.
#[test]
fn the_markers_are_told_whoever_works_the_panel() {
    for kind in [AudioPanelKind::OwnKeys, AudioPanelKind::Remote] {
        let mut crew = with(kind);
        assert!(!crew.reads("O", Theme::BLACK), "{kind:?}");
        crew.flier.fault = |sensed| sensed.marker = Some(0);
        let seen = (0..8).any(|_| {
            crew.pass(0.13);
            crew.reads("O", Theme::BLACK)
        });
        assert!(seen, "{kind:?}");
    }
}

/// As its power comes on, before the second radio with its receiver has said anything.
#[test]
fn the_bar_of_n642sp_has_seven_fields_and_nothing_of_its_audio_panel() {
    let mut crew = Crew::at_startup_of(Flier::touring_in(n642sp()));
    crew.unit.pass_startup();
    crew.look();
    let units = &mut crew.flier.suite.sensed.units;
    units.com[1] = Some(ComFault::Unheard);
    units.nav[1] = Some(NavFault::Unheard);
    crew.look();
    assert_eq!(
        order(&crew),
        ["COM 1", "transponder", "NAV 1", "field", "mode"]
    );
    assert_eq!(shown_fields(&crew), 7);
}
