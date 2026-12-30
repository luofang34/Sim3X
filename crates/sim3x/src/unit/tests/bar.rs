//! The bar along the top, and the audio panel it leads to.

mod audio_panel;
mod fields;
mod foot;

use sim_glass::{Knob, Rect, Theme};

use super::crew::Crew;
use crate::unit::act::{Act, Entry, FieldPlace, Popup, RadioWindow, Setup, Slider, Tabs};
use crate::unit::level::Level;
use sim3x_avionics::command::{AudioSwitch, Command, RadioCommand, Setting, TunerId};
use sim3x_avionics::sensed::Sensed;
use sim3x_avionics::sensed::units::{ComFault, NavFault, RadioUnits, TransponderFault};
use sim3x_avionics::suite::radios::{AudioPanel, Isolation};
use sim3x_avionics::suite::settings::DataBarSetup;
use sim3x_avionics::suite::timers::TimerCommand;

const COM: TunerId = TunerId::Com(0);

/// Asks a radio for something, as a button does.
fn send(command: RadioCommand) -> Act {
    Act::Send(Command::Radio(command))
}

fn switch(switch: AudioSwitch) -> Act {
    send(RadioCommand::Audio(switch))
}

fn audio(crew: &Crew) -> &AudioPanel {
    &crew.flier.suite.radios.audio
}

fn set_bar(crew: &mut Crew, change: impl FnOnce(&mut DataBarSetup)) {
    let mut bar = crew.flier.suite.settings.data_bar.clone();
    change(&mut bar);
    crew.flier.send(Command::Set(Setting::DataBar(bar)));
    crew.look();
}

/// Where on the bar `act` is worked.
fn on_bar(crew: &Crew, act: &Act) -> Option<Rect> {
    let mut hits = crew.unit.hits.iter();
    hits.find(|hit| hit.rect.y < 10.0 && hit.action == *act)
        .map(|hit| hit.rect)
}

/// The boxes of the bar from left to right.
fn order(crew: &Crew) -> Vec<&'static str> {
    let boxes = [
        ("COM 1", Act::Enter(Entry::Frequency(COM))),
        ("COM 2", Act::Enter(Entry::Frequency(TunerId::Com(1)))),
        ("NAV 1", Act::Enter(Entry::Frequency(TunerId::Nav(0)))),
        ("NAV 2", Act::Enter(Entry::Frequency(TunerId::Nav(1)))),
        ("audio", Act::Open(Popup::Audio)),
        ("transponder", Act::Enter(Entry::Code)),
        ("timer", Act::Open(Popup::Timer)),
        ("field", Act::Open(Popup::Field(FieldPlace::Bar(0)))),
        ("mode", Act::ToggleSplit),
    ];
    let mut placed: Vec<(f32, &str)> = boxes
        .iter()
        .filter_map(|(name, act)| Some((on_bar(crew, act)?.x, *name)))
        .collect();
    placed.sort_by(|a, b| a.0.total_cmp(&b.0));
    placed.into_iter().map(|(_, name)| name).collect()
}

fn shown_fields(crew: &Crew) -> usize {
    let all = 0..8;
    all.filter(|index| on_bar(crew, &Act::Open(Popup::Field(FieldPlace::Bar(*index)))).is_some())
        .count()
}

#[test]
fn the_boxes_stand_in_the_order_of_the_guide() {
    let crew = Crew::aboard();
    // The guide's figure has three fields and is of an aircraft without navigation receivers.
    // Beside three there is room for one; the menu has both.
    let wanted = [
        "COM 1",
        "audio",
        "transponder",
        "NAV 1",
        "field",
        "COM 2",
        "mode",
    ];
    assert_eq!(order(&crew), wanted);
    assert_eq!(shown_fields(&crew), 3);
}

/// Takes the choice `name` of the setup row `row`, as shown.
fn choose(crew: &mut Crew, row: &str, index: usize) {
    crew.open(Popup::Setup(Setup::DataBar));
    let offered = |act: &Act| matches!(act, Act::Open(Popup::Choices(one)) if one.title == row);
    super::setup::reach(crew, offered);
    crew.tap_on(offered);
    let Some(Popup::Choices(choices)) = crew.top() else {
        panic!("no choices");
    };
    let act = choices.options[index].1.clone();
    crew.tap(&act);
    crew.unit.state.popups.clear();
    crew.look();
}

#[test]
fn the_boxes_change_sides_as_they_are_set_up() {
    let mut crew = Crew::aboard();
    choose(&mut crew, "Mode Button Screen Side", 1);
    choose(&mut crew, "Transponder Screen Side", 1);
    choose(&mut crew, "Audio Panel Screen Side", 1);
    choose(&mut crew, "User Timer Button", 1);
    let wanted = [
        "mode",
        "COM 1",
        "timer",
        "NAV 1",
        "field",
        "transponder",
        "audio",
        "COM 2",
    ];
    assert_eq!(order(&crew), wanted);
    choose(&mut crew, "User Timer Button", 2);
    let after = order(&crew);
    let at = |name| after.iter().position(|one| *one == name);
    assert!(at("field") < at("timer") && at("timer") < at("transponder"));
}

#[test]
fn the_audio_box_selects_the_microphone_and_what_is_heard() {
    let mut crew = Crew::aboard();
    crew.tap(&send(RadioCommand::Microphone(1)));
    assert_eq!(audio(&crew).com_selected(), [false, true]);
    crew.tap(&send(RadioCommand::Hear(COM, true)));
    assert_eq!(audio(&crew).com_selected(), [true, true]);
    crew.tap(&send(RadioCommand::Hear(COM, false)));
    assert_eq!(audio(&crew).com_selected(), [false, true]);
    // The small one is only read; all of it leads to the panel.
    choose(&mut crew, "Audio Panel Controls", 1);
    assert_eq!(on_bar(&crew, &send(RadioCommand::Microphone(0))), None);
    assert_eq!(crew.lettered("MIC"), 1);
    crew.tap(&Act::Open(Popup::Audio));
    assert_eq!(crew.top(), Some(&Popup::Audio));
    crew.tap(&Act::Open(Popup::Audio));
    assert_eq!(crew.top(), None);
}

#[test]
fn the_audio_panel_selects_splits_and_listens() {
    let mut crew = Crew::aboard();
    crew.tap(&Act::Open(Popup::Audio));
    crew.tap(&Act::Tab(Tabs::Audio, 0));
    crew.tap(&send(RadioCommand::Hear(TunerId::Nav(1), true)));
    assert_eq!(audio(&crew).nav_heard, [false, true]);
    let split = switch(AudioSwitch::Split);
    assert!(crew.is_called(|act| *act == split, "Split COM"));
    crew.tap(&split);
    assert_eq!(crew.lettered("1 / 2"), 1, "the bar tells of it");
    assert!(audio(&crew).keys(0) && audio(&crew).keys(1));
    crew.tap(&switch(AudioSwitch::Split));
    assert!(!audio(&crew).keys(1));
    crew.tap(&send(RadioCommand::PlayBack));
    let recorder = &audio(&crew).recorder;
    assert_eq!(recorder.beeps, 1, "it is asked for, and has nothing");
    crew.tap(&switch(AudioSwitch::Marker));
    crew.tap(&Act::Open(Popup::Radio(RadioWindow::MoreRadios)));
    for one in [
        AudioSwitch::MarkerHigh,
        AudioSwitch::MonitorMute,
        AudioSwitch::Speaker,
    ] {
        crew.tap(&switch(one));
    }
    let panel = audio(&crew);
    assert!(panel.marker_heard && panel.marker_high && panel.monitor_mute && panel.speaker);
    crew.tap(&Act::Close);
    crew.tap(&Act::Close);
    assert_eq!(crew.top(), None);
}

#[test]
fn the_intercom_has_a_volume_for_everybody_and_keeps_some_apart() {
    let mut crew = Crew::aboard();
    crew.tap(&Act::Open(Popup::Audio));
    crew.tap(&Act::Tab(Tabs::Audio, 1));
    for who in 0..3_u8 {
        let before = audio(&crew).intercom_volume;
        crew.tap(&Act::Open(Popup::Radio(RadioWindow::Volume(
            Level::Intercom(who),
        ))));
        crew.turn(Knob::Right, false, 1);
        crew.press(Knob::Right);
        for (index, (was, is)) in before.iter().zip(audio(&crew).intercom_volume).enumerate() {
            let turned = if index == usize::from(who) { 0.05 } else { 0.0 };
            assert!((is - was - turned).abs() < 1e-3, "seat {index}");
        }
    }
    for (who, shown) in [(Isolation::Pilot, "PILOT"), (Isolation::Crew, "CREW")] {
        crew.tap(&send(RadioCommand::Isolate(who)));
        assert_eq!(audio(&crew).isolation, who);
        assert_eq!(crew.lettered(shown), 1);
    }
    crew.tap(&send(RadioCommand::Isolate(Isolation::None)));
    assert_eq!(crew.lettered("CREW"), 0);
    crew.tap(&Act::Open(Popup::Radio(RadioWindow::MoreIntercom)));
    for one in [
        AudioSwitch::Radio3d,
        AudioSwitch::Intercom3d,
        AudioSwitch::RadioMutesIntercom,
    ] {
        crew.tap(&switch(one));
    }
    let panel = audio(&crew);
    assert!(panel.radio_3d && panel.intercom_3d && panel.radio_mutes_intercom);
}

#[test]
fn the_free_knob_works_the_intercom_when_it_is_set_up_to() {
    let mut crew = Crew::aboard();
    choose(&mut crew, "Audio Panel Volume Shortcut", 0);
    let [pilot, copilot, _] = audio(&crew).intercom_volume;
    crew.tap(&Act::Open(Popup::Audio));
    crew.turn(Knob::Left, true, 1);
    crew.turn(Knob::Left, false, 2);
    let after = audio(&crew).intercom_volume;
    assert!((after[0] - pilot - 0.05).abs() < 1e-3);
    assert!((after[1] - copilot - 0.1).abs() < 1e-3);
    let slider = Act::Slide(Slider::Volume(Level::Intercom(1)));
    let at = crew.place(|act| *act == slider).unwrap();
    crew.finger(&[at]);
    assert!((audio(&crew).intercom_volume[1] - 0.5).abs() < 0.02);
}

#[test]
fn a_volume_is_shown_on_the_bar_while_it_changes() {
    let mut crew = Crew::aboard();
    let shown = |crew: &Crew| crew.lettered("47%") + crew.lettered("80%");
    assert_eq!(shown(&crew), 0);
    let quieter = Command::Radio(RadioCommand::Volume(COM, 0.47));
    crew.flier.send(quieter);
    crew.pass(0.2);
    assert_eq!(crew.lettered("47%"), 1);
    crew.pass(4.0);
    assert_eq!(shown(&crew), 0);
    choose(&mut crew, "COM Radio Volume Indicator", 1);
    crew.flier
        .send(Command::Radio(RadioCommand::Volume(COM, 0.8)));
    crew.pass(0.2);
    assert_eq!(shown(&crew), 0, "it was hidden");
}

#[test]
fn the_bar_marks_what_the_radios_do() {
    let mut crew = Crew::aboard();
    let marks = |crew: &Crew| [crew.marked("TX"), crew.marked("RX")];
    assert_eq!(marks(&crew), [0, 0]);
    crew.flier.fault = |sensed| {
        sensed.com_transmitting = [true, false];
        sensed.com_receiving = [false, true];
    };
    crew.pass(0.2);
    assert_eq!(marks(&crew), [1, 1]);
}

/// What a radio does stands beside its own name.
#[test]
fn the_marks_of_a_radio_are_in_its_own_box() {
    for (index, faults) in [
        (0, [first_sends as fn(&mut Sensed), first_hears]),
        (1, [second_sends, second_hears]),
    ] {
        for (fault, mark) in faults.into_iter().zip(["TX", "RX"]) {
            let mut crew = Crew::aboard();
            crew.flier.fault = fault;
            crew.pass(0.2);
            let swap = send(RadioCommand::Swap(TunerId::Com(index)));
            let own = on_bar(&crew, &swap).unwrap();
            let words = crew.words(mark);
            let [word] = &words[..] else {
                panic!("{mark} of radio {index}: {words:?}");
            };
            assert!(own.contains(word.middle()), "{mark} of radio {index}");
        }
    }
}

fn first_sends(sensed: &mut Sensed) {
    sensed.com_transmitting = [true, false];
}

fn second_sends(sensed: &mut Sensed) {
    sensed.com_transmitting = [false, true];
}

fn first_hears(sensed: &mut Sensed) {
    sensed.com_receiving = [true, false];
}

fn second_hears(sensed: &mut Sensed) {
    sensed.com_receiving = [false, true];
}

#[test]
fn a_radio_that_needs_attention_says_so() {
    let mut crew = Crew::aboard();
    set_bar(&mut crew, |bar| bar.most_fields = 1);
    crew.flier.fault = |sensed| {
        let units = &mut sensed.units;
        units.com = [Some(ComFault::PilotKeyStuck), Some(ComFault::Hot)];
        units.nav[0] = Some(NavFault::GlideslopeFailed);
        units.transponder = Some(TransponderFault::Failed);
    };
    crew.pass(0.2);
    let messages = [
        ComFault::PilotKeyStuck.message(),
        ComFault::Hot.message(),
        NavFault::GlideslopeFailed.message(),
        TransponderFault::Failed.message(),
    ];
    for message in messages {
        assert_eq!(crew.lettered(message), 1, "{message}");
    }
    crew.flier.fault = |_| {};
    crew.pass(0.2);
    assert_eq!(crew.lettered(ComFault::Hot.message()), 0);
}

/// The words of the guide. The longest of them are as wide as the boxes, which have no other
/// place for them.
#[test]
fn whatever_is_wrong_with_a_radio_is_read_to_its_end_in_its_own_box() {
    let com = [
        (ComFault::PilotKeyStuck, "PILOT PTT STUCK"),
        (ComFault::CopilotKeyStuck, "COPILOT PTT STUCK"),
        (ComFault::BothKeysStuck, "BOTH PTT STUCK"),
        (ComFault::Transmitter, "TX HARDWARE FAULT"),
        (ComFault::Hot, "TEMP TOO HIGH"),
        (ComFault::LowSupply, "SUPPLY VOLTAGE LOW"),
    ];
    let nav = [
        (NavFault::NeedsService, "VLOC NEEDS SERVICE"),
        (NavFault::Failed, "VLOC FAIL"),
        (NavFault::GlideslopeNeedsService, "GS NEEDS SERVICE"),
        (NavFault::GlideslopeFailed, "GS FAIL"),
        (NavFault::TransferKeyStuck, "RMT TRANSFER STUCK"),
    ];
    let transponder = [
        (TransponderFault::Failed, "XPDR FAULT"),
        (TransponderFault::Misconfigured, "XPDR CONFIG ERROR"),
    ];
    for index in [0, 1] {
        let place = usize::from(index);
        let whole = |units: RadioUnits, radio: TunerId, words: &str| {
            let mut crew = Crew::aboard();
            set_bar(&mut crew, |bar| bar.most_fields = 1);
            crew.flier.suite.sensed.units = units;
            crew.look();
            let active = on_bar(&crew, &send(RadioCommand::Swap(radio))).unwrap();
            let standby = on_bar(&crew, &Act::Enter(Entry::Frequency(radio))).unwrap();
            let read = crew.words(words);
            let [word] = &read[..] else {
                panic!("{words} once: {read:?}");
            };
            // It stands across both halves of the box.
            let across = active.x..standby.right();
            assert!(across.contains(&word.middle().x), "{words} of {radio:?}");
        };
        for (fault, words) in com {
            let mut units = RadioUnits::default();
            units.com[place] = Some(fault);
            whole(units, TunerId::Com(index), words);
        }
        for (fault, words) in nav {
            let mut units = RadioUnits::default();
            units.nav[place] = Some(fault);
            whole(units, TunerId::Nav(index), words);
        }
    }
    for (fault, words) in transponder {
        let mut crew = Crew::aboard();
        set_bar(&mut crew, |bar| bar.most_fields = 1);
        crew.flier.suite.sensed.units.transponder = Some(fault);
        crew.look();
        assert_eq!(crew.lettered(words), 1, "{words}");
    }
}

#[test]
fn a_silent_transponder_is_crossed_out() {
    for failure in ["transponder-link", "transponder-power"] {
        let mut crew = Crew::aboard();
        let code = format!("{:04o}", crew.flier.suite.radios.transponder.code);
        let ident = |act: &Act| *act == send(RadioCommand::Ident);
        assert!(crew.marked(&code) == 1 && crew.offers(ident));
        assert!(crew.flier.failures.switch(failure, true));
        crew.pass(0.2);
        // Nothing of what it last said stands, and there is nothing to identify with.
        assert_eq!([crew.marked("XPDR"), crew.marked(&code)], [1, 0]);
        assert!(!crew.offers(ident), "{failure}");
        assert!(crew.flier.failures.switch(failure, false));
        crew.pass(0.2);
        assert_eq!([crew.marked("XPDR"), crew.marked(&code)], [0, 1]);
    }
}

#[test]
fn the_transponder_shows_its_mode_and_its_replies() {
    let mut crew = Crew::aboard();
    assert_eq!([crew.marked("GND"), crew.marked("R")], [0, 0]);
    crew.flier.fault = |sensed| {
        sensed.on_ground = true;
        sensed.units.replying = true;
    };
    assert!(crew.flier.failures.switch("navigator-position", true));
    crew.pass(0.2);
    assert_eq!([crew.marked("GND"), crew.marked("R")], [1, 1]);
    let place = on_bar(&crew, &Act::Enter(Entry::Code)).unwrap();
    let mut replies = crew.words("R");
    replies.retain(|word| place.contains(word.middle()));
    assert_eq!(replies.len(), 1, "in the box of the transponder");
    assert_eq!(replies[0].colour, Theme::GREEN);
    assert_eq!(crew.lettered("NO ADSB"), 1, "without a position");
    assert!(crew.flier.suite.radios.transponder.replied());
}

#[test]
fn the_timer_is_reached_from_both_bars() {
    let mut crew = Crew::aboard();
    assert_eq!(on_bar(&crew, &Act::Open(Popup::Timer)), None);
    crew.tap(&Act::Open(Popup::Timer));
    crew.tap(&Act::Send(Command::Timer(TimerCommand::Start)));
    crew.pass(5.0);
    assert!(crew.flier.suite.timers.user.elapsed_s > 4.0);
    crew.tap(&Act::Send(Command::Timer(TimerCommand::Stop)));
    crew.unit.state.popups.clear();
    crew.look();
    choose(&mut crew, "User Timer Button", 1);
    let place = on_bar(&crew, &Act::Open(Popup::Timer)).unwrap();
    crew.finger(&[place.centre()]);
    crew.tap(&Act::Send(Command::Timer(TimerCommand::Reset)));
    assert!(crew.flier.suite.timers.user.elapsed_s < 0.01);
}

#[test]
fn the_mode_button_stands_over_the_page_unless_it_is_told_otherwise() {
    let mut crew = Crew::aboard();
    let left = |crew: &Crew| on_bar(crew, &Act::ToggleSplit).unwrap().x < 100.0;
    assert!(!left(&crew));
    choose(&mut crew, "Mode Button Screen Side", 1);
    assert!(left(&crew));
    choose(&mut crew, "Mode Button Screen Side", 2);
    assert!(!left(&crew));
}

#[test]
fn two_fields_leave_room_for_the_full_radio_boxes_and_the_first_receiver() {
    let mut crew = Crew::aboard();
    set_bar(&mut crew, |bar| bar.most_fields = 2);
    assert_eq!(shown_fields(&crew), 2);
    let width = |act| on_bar(&crew, &act).unwrap().w;
    for id in [COM, TunerId::Com(1), TunerId::Nav(0)] {
        let active = width(send(RadioCommand::Swap(id)));
        let standby = width(Act::Enter(Entry::Frequency(id)));
        assert_eq!(active + standby, 240.0);
    }
    let code = width(Act::Enter(Entry::Code));
    assert_eq!(code + width(send(RadioCommand::Ident)), 213.0);
    // The hit target includes three pixels on either side of the split button.
    assert_eq!(width(Act::ToggleSplit) - 6.0, 78.0);
}
