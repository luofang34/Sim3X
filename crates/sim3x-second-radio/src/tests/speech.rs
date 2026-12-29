use sim3x_lines::{ComFault, ComRequest, ComSpacing, ComState, Radio, RadioRequest};

use super::*;

/// For how long the line says that each talk key is held, seconds.
fn stuck(bench: &Bench) -> [Option<f64>; 2] {
    let com = state(bench);
    [com.pilot_key, com.copilot_key].map(|key| key.map(|key| key.held.unwrap().get()))
}

fn state(bench: &Bench) -> ComState {
    bench.radio.state().unwrap().com
}

fn sound(bench: &Bench) -> ComSound {
    bench.radio.com_sound().unwrap()
}

/// The words in the active window and at the standby, each with its colour.
fn signs(bench: &Bench) -> [Option<(&'static str, Ink)>; 3] {
    let com = bench.view().com;
    [com.traffic, com.squelch, com.monitor].map(|sign| sign.map(|sign| (sign.value, sign.ink)))
}

/// Somebody sends on these channels, kilohertz.
fn hear(bench: &mut Bench, on: &[u32]) {
    let mut channels = on.iter().map(|khz| com(*khz));
    bench.inputs.com_heard = [channels.next(), channels.next()];
    bench.wait(STEP_S);
}

/// Everybody who can send on the two channels of the tests: nobody, one of them, both.
const ACTIVE: &[u32] = &[119_100];
const STANDBY: &[u32] = &[121_900];
const BOTH: &[u32] = &[121_900, 119_100];

fn standby_look(bench: &Bench) -> (Ink, Look) {
    let standby = bench.view().com.standby;
    (standby.channel.ink, standby.look)
}

// RCM-008, RCM-009
#[test]
fn a_standby_that_is_turned_is_filled_for_three_seconds_and_can_be_turned_on() {
    let mut bench = Bench::new();
    bench.act(Action::Inner(1)).unwrap();
    assert_eq!(standby_look(&bench), (Ink::Black, Look::Filled));
    bench.wait(2.75);
    assert_eq!(standby_look(&bench), (Ink::Black, Look::Filled));
    bench.wait(STEP_S);
    assert_eq!(standby_look(&bench), (Ink::Cyan, Look::Framed));
    bench.act(Action::Inner(1)).unwrap();
    assert_eq!(bench.com(), [119_100, 121_950]);
    bench.wait(2.0);
    bench.act(Action::Outer(1)).unwrap();
    bench.wait(2.75);
    assert_eq!(standby_look(&bench).1, Look::Filled, "from the last click");
}

// RCM-010
#[test]
fn a_standby_that_lost_the_knob_is_white_at_once() {
    let mut bench = Bench::new();
    bench.act(Action::Inner(1)).unwrap();
    bench.press(Key::DoubleKnob).unwrap();
    assert_eq!(standby_look(&bench), (Ink::White, Look::Plain));
    bench.press(Key::DoubleKnob).unwrap();
    assert_eq!(standby_look(&bench), (Ink::Cyan, Look::Framed));
}

// RCM-011
#[test]
fn an_exchange_there_and_back_leaves_everything_as_it_was() {
    let mut bench = Bench::new();
    bench.press(Key::Transfer).unwrap();
    assert_eq!(state(&bench).active.khz(), 121_900);
    assert_eq!(state(&bench).standby.khz(), 119_100);
    bench.press(Key::Transfer).unwrap();
    assert_eq!(bench.com(), [119_100, 121_900]);
}

// RCM-012
#[test]
fn it_receives_on_the_active_channel_only() {
    let mut bench = Bench::new();
    assert_eq!(signs(&bench), [None; 3]);
    hear(&mut bench, STANDBY);
    assert_eq!((signs(&bench), state(&bench).receiving), ([None; 3], false));
    hear(&mut bench, ACTIVE);
    assert_eq!(signs(&bench)[0], Some(("RX", Ink::Green)));
    assert!(state(&bench).receiving);
    // Exchanged between two steps, the old signal does not count for the new channel.
    bench.press(Key::Transfer).unwrap();
    assert_eq!((signs(&bench)[0], state(&bench).receiving), (None, false));
}

// RCM-013, RCM-036
#[test]
fn while_a_talk_key_is_held_it_sends_ten_watts_and_hears_nothing() {
    for talk in [[true, false], [false, true], [true, true]] {
        let mut bench = Bench::new();
        assert_eq!(bench.radio.transmission(), None);
        hear(&mut bench, ACTIVE);
        bench.inputs.talk = talk;
        bench.wait(STEP_S);
        let sent = bench.radio.transmission().unwrap();
        assert_eq!((sent.channel, sent.watts), (com(119_100), 10.0));
        assert_eq!(signs(&bench)[0], Some(("TX", Ink::Green)));
        let state = state(&bench);
        assert_eq!((state.sending, state.receiving), (true, false));
        assert_eq!(sound(&bench).heard, None);
        bench.inputs.talk = [false; 2];
        bench.wait(STEP_S);
        assert_eq!(bench.radio.transmission(), None);
        assert_eq!(signs(&bench)[0], Some(("RX", Ink::Green)));
    }
}

// RCM-037, RCM-047
#[test]
fn only_with_the_bought_feature_it_sends_sixteen_watts() {
    let setup = Setup {
        has_high_power: true,
        ..Setup::default()
    };
    assert!(!Setup::default().has_high_power);
    let mut bench = Bench::of(kept(), setup);
    bench.inputs.talk = [true, false];
    bench.wait(STEP_S);
    assert_eq!(bench.radio.transmission().unwrap().watts, 16.0);
}

// RCM-014, RCM-015, RCM-022, RCM-025
#[test]
fn while_the_standby_is_listened_to_its_sign_is_white_and_green_when_it_receives() {
    let mut bench = Bench::new();
    hear(&mut bench, STANDBY);
    assert_eq!(sound(&bench).heard, None);
    assert_eq!(bench.radio.tuning().unwrap().com_standby, None);
    bench.press(Key::Monitor).unwrap();
    assert_eq!(signs(&bench)[2], Some(("MON", Ink::Green)));
    assert_eq!(sound(&bench).heard, Some(Heard::Standby));
    assert_eq!(
        bench.radio.tuning().unwrap().com_standby,
        Some(com(121_900))
    );
    hear(&mut bench, &[]);
    assert_eq!(signs(&bench)[2], Some(("MON", Ink::White)));
    assert_eq!(sound(&bench).heard, None);
    assert!(state(&bench).monitoring);
    bench.press(Key::Monitor).unwrap();
    assert_eq!(signs(&bench)[2], None);
    assert!(!state(&bench).monitoring);
}

// RCM-023, RCM-024
#[test]
fn the_active_channel_goes_before_the_monitored_one_and_gives_way_again() {
    let mut bench = Bench::new();
    bench.press(Key::Monitor).unwrap();
    let heard = [STANDBY, BOTH, STANDBY, ACTIVE].map(|on| {
        hear(&mut bench, on);
        sound(&bench).heard
    });
    let [active, standby] = [Some(Heard::Active), Some(Heard::Standby)];
    assert_eq!(heard, [standby, active, standby, active]);
}

// RCM-016
#[test]
fn while_the_volume_is_turned_its_name_and_number_stand_in_the_window() {
    let mut bench = Bench::new();
    assert_eq!(bench.view().com.volume, None);
    bench.act(Action::Small(-8)).unwrap();
    let shown = bench.view().com.volume.unwrap();
    assert_eq!((shown.name, shown.percent.get()), ("COM VOL", 42));
    bench.wait(2.75);
    assert!(bench.view().com.volume.is_some());
    bench.wait(STEP_S);
    assert_eq!(bench.view().com.volume, None);
}

// RCM-017, RCM-018
#[test]
fn a_push_of_the_small_knob_opens_the_squelch_and_another_one_leaves_it_to_the_radio() {
    let mut bench = Bench::new();
    let squelch = |bench: &Bench| bench.radio.tuning().unwrap().squelch;
    assert_eq!(squelch(&bench), Squelch::Automatic);
    bench.press(Key::SmallKnob).unwrap();
    assert_eq!(signs(&bench)[1], Some(("SQ", Ink::Green)));
    assert_eq!(squelch(&bench), Squelch::Open);
    assert!(state(&bench).squelch_open);
    bench.press(Key::SmallKnob).unwrap();
    assert_eq!(signs(&bench)[1], None);
    assert_eq!(squelch(&bench), Squelch::Automatic);
}

// RCM-048
#[test]
fn with_the_squelch_open_the_noise_is_heard_until_somebody_sends() {
    let mut bench = Bench::new();
    assert!(!sound(&bench).has_noise);
    bench.press(Key::SmallKnob).unwrap();
    assert!(sound(&bench).has_noise);
    hear(&mut bench, ACTIVE);
    assert!(!sound(&bench).has_noise);
    hear(&mut bench, &[]);
    bench.inputs.talk = [true, false];
    bench.wait(STEP_S);
    assert!(!sound(&bench).has_noise, "while it sends");
}

// RCM-028, RGP-004
#[test]
fn the_emergency_frequency_can_be_tuned_from_every_page() {
    let open: [fn(&mut Bench); 5] = [
        |_| {},
        |bench| bench.press(Key::Menu).unwrap(),
        |bench| bench.press(Key::UpperSoft).unwrap(),
        |bench| bench.press(Key::LowerSoft).unwrap(),
        |bench| bench.act(Action::PastStop).unwrap(),
    ];
    for key in [Key::SmallKnob, Key::Transfer] {
        for (n, open) in open.iter().enumerate() {
            let mut bench = Bench::new();
            open(&mut bench);
            bench.act(Action::Down(key)).unwrap();
            bench.wait(1.5);
            assert_eq!(bench.com(), [121_500, 119_100], "{key:?} on page {n}");
        }
    }
}

// RCM-038, RCM-039, RCM-040
#[test]
fn a_talk_key_held_for_thirty_seconds_is_ignored_until_it_was_let_go() {
    let mut bench = Bench::new();
    bench.inputs.talk = [true, false];
    // The step in which the key goes down is no time of it.
    bench.wait(STEP_S + 29.75);
    assert!(state(&bench).sending);
    assert_eq!((bench.told().len(), stuck(&bench)), (0, [None; 2]));
    bench.wait(STEP_S);
    let first = [Message::FirstTalkKeyStuck];
    assert!(!state(&bench).sending);
    assert_eq!(bench.radio.transmission(), None);
    assert_eq!(bench.told(), first);
    assert_eq!(
        (stuck(&bench), state(&bench).fault),
        ([Some(30.0), None], None)
    );
    bench.wait(100.0);
    assert_eq!(bench.told(), first, "as long as the key is held");
    assert_eq!(stuck(&bench), [Some(130.0), None]);
    bench.inputs.talk = [false; 2];
    bench.wait(STEP_S);
    assert_eq!((bench.told().len(), stuck(&bench)), (0, [None; 2]));
    bench.inputs.talk = [true, false];
    bench.wait(STEP_S);
    assert!(state(&bench).sending);
}

// RCM-038, RCM-039
#[test]
fn of_two_talk_keys_the_one_that_is_stuck_is_named_and_the_other_still_sends() {
    let mut bench = Bench::new();
    bench.inputs.talk = [false, true];
    bench.wait(20.0);
    bench.inputs.talk = [true, true];
    bench.wait(10.25);
    assert_eq!(stuck(&bench), [None, Some(30.0)]);
    let words = Message::SecondTalkKeyStuck.as_str();
    assert_eq!(words, "Talk key 2 held too long, ignored.");
    assert_eq!(bench.told(), [Message::SecondTalkKeyStuck]);
    assert!(state(&bench).sending);
    bench.wait(20.0);
    assert_eq!(stuck(&bench), [Some(30.0), Some(50.0)]);
    assert!(!state(&bench).sending);
}

#[test]
fn a_key_that_is_let_go_in_time_begins_anew() {
    let mut bench = Bench::new();
    for _ in 0..3 {
        bench.inputs.talk = [true, false];
        bench.wait(29.0);
        assert!(state(&bench).sending);
        bench.inputs.talk = [false; 2];
        bench.wait(STEP_S);
        assert!(!state(&bench).sending);
    }
}

// RKN-021, RCM-039
#[test]
fn the_list_of_messages_has_the_stuck_key() {
    let mut bench = Bench::new();
    bench.press(Key::Menu).unwrap();
    bench.act(Action::Outer(2)).unwrap();
    bench.press(Key::DoubleKnob).unwrap();
    assert_eq!(bench.page(), Some(PageView::Messages([None; MESSAGES])));
    bench.inputs.talk = [true, false];
    bench.wait(31.0);
    let mut stuck = [None; MESSAGES];
    stuck[0] = Some(Message::FirstTalkKeyStuck);
    assert_eq!(bench.page(), Some(PageView::Messages(stuck)));
}

// RCM-041, RCM-042
#[test]
fn a_failed_radio_for_speech_neither_hears_nor_sends_and_says_so() {
    let mut bench = Bench::new();
    bench.press(Key::Monitor).unwrap();
    bench.press(Key::SmallKnob).unwrap();
    hear(&mut bench, BOTH);
    bench.inputs.com_failed = true;
    bench.inputs.talk = [true, false];
    bench.wait(STEP_S);
    assert_eq!(
        (bench.radio.transmission(), bench.radio.com_sound()),
        (None, None)
    );
    let state = bench.radio.state().unwrap();
    assert_eq!(state.com.fault, Some(ComFault::Failed));
    assert_eq!((state.com.receiving, state.com.sending), (false, false));
    assert_eq!(state.nav.fault, None);
    assert_eq!(bench.nav(), [117_400, 115_400]);
}

#[test]
fn without_supply_it_neither_hears_nor_sends() {
    let mut bench = Bench::new();
    bench.inputs.talk = [true, false];
    bench.wait(STEP_S);
    bench.inputs.is_fed = false;
    bench.wait(STEP_S);
    assert_eq!(
        (bench.radio.transmission(), bench.radio.com_sound()),
        (None, None)
    );
    assert_eq!((bench.radio.tuning(), bench.radio.state()), (None, None));
}

fn ask(bench: &mut Bench, request: ComRequest) -> Result<(), Refused> {
    bench.act(Action::Ask(RadioRequest::Com(Radio::Second, request)))
}

// RNV-032, for speech
#[test]
fn the_display_can_do_over_the_line_what_the_controls_do() {
    let mut bench = Bench::on_line();
    let quiet = Volume::new(0.1).unwrap();
    for request in [
        ComRequest::Active(com(118_300)),
        ComRequest::Standby(com(136_975)),
        ComRequest::Volume(quiet),
        ComRequest::Squelch(true),
        ComRequest::Monitor(true),
    ] {
        assert_eq!(ask(&mut bench, request), Ok(()), "{request:?}");
    }
    let com = state(&bench);
    assert_eq!(bench.com(), [118_300, 136_975]);
    assert_eq!(
        (com.volume, com.squelch_open, com.monitoring),
        (quiet, true, true)
    );
    ask(&mut bench, ComRequest::Swap).unwrap();
    assert_eq!(bench.com(), [136_975, 118_300]);
}

// RCM-003, RCM-004
#[test]
fn the_line_says_how_far_apart_the_channels_are() {
    let mut memory = kept();
    let told = |memory| state(&Bench::of(memory, Setup::default())).spacing;
    assert_eq!(told(memory), ComSpacing::Wide);
    memory.com.settings.spacing = Spacing::Narrow;
    assert_eq!(told(memory), ComSpacing::Narrow);
}

// RCM-003
#[test]
fn with_wide_channels_the_display_cannot_tune_a_narrow_one() {
    let mut bench = Bench::on_line();
    let before = bench;
    for khz in [118_005, 136_980, 136_990] {
        for request in [ComRequest::Active(com(khz)), ComRequest::Standby(com(khz))] {
            let refused = ask(&mut bench, request);
            assert_eq!(refused, Err(Refused::FrequencyOutOfRange), "{khz}");
            assert_eq!(bench, before);
        }
    }
}

// RNV-032
#[test]
fn a_unit_that_is_not_on_the_line_or_another_one_is_not_asked() {
    let mut alone = Bench::new();
    assert_eq!(ask(&mut alone, ComRequest::Swap), Err(Refused::UnitSilent));
    let mut bench = Bench::on_line();
    let first = RadioRequest::Com(Radio::First, ComRequest::Swap);
    assert_eq!(bench.act(Action::Ask(first)), Err(Refused::NoSuchRadio));
    bench.inputs.com_failed = true;
    bench.wait(STEP_S);
    assert_eq!(ask(&mut bench, ComRequest::Swap), Err(Refused::UnitFailed));
    assert_eq!(bench.com(), [119_100, 121_900]);
}
