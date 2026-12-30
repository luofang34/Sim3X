use sim3x_lines::{ComRequest, NavRequest, Radio, RadioRequest, TransponderRequest};

use super::*;

const COM: Side = Side::Com;
const NAV: Side = Side::Nav;

fn dial(bench: &Bench) -> DialView {
    match bench.page() {
        PageView::Dial(view) => view,
        other => panic!("{other:?}"),
    }
}

fn in_field(bench: &Bench) -> Option<u32> {
    dial(bench).entry.frequency().map(Frequency::khz)
}

// NTN-001 to NTN-003, NTN-005, NTN-006, NUN-008, NUN-009
#[test]
fn the_small_knob_changes_between_the_two_radios() {
    let mut bench = Bench::new();
    let words = |bench: &Bench| (bench.window().side, bench.view().knobs);
    let com = KnobWords {
        volume: ["Com Vol", "Psh Sq"],
        double: ["Com Freq", "Psh Nav"],
    };
    let nav = KnobWords {
        volume: ["Nav Vol", "Psh ID"],
        double: ["Nav Freq", "Psh Com"],
    };
    assert_eq!(words(&bench), (COM, com));
    bench.press(Key::SmallKnob).unwrap();
    assert_eq!(words(&bench), (NAV, nav));
    assert!(bench.window().is_highlighted);
    let shown = bench.window().frequencies;
    let written = [shown.active.to_string(), shown.standby.to_string()];
    assert_eq!(written, ["110.30", "113.00"]);
    bench.wait(2.0);
    assert!(!bench.window().is_highlighted);
    bench.press(Key::SmallKnob).unwrap();
    assert_eq!(words(&bench), (COM, com));
}

// NTN-004
#[test]
fn the_knobs_go_back_to_the_radio_for_speech_thirty_seconds_after_the_last_use() {
    let mut bench = Bench::new();
    bench.press(Key::SmallKnob).unwrap();
    bench.wait(29.0);
    bench.turn(Knob::Large, 1).unwrap();
    bench.wait(29.75);
    assert_eq!(bench.window().side, NAV);
    bench.wait(0.25);
    assert_eq!(bench.window().side, COM);
}

#[test]
fn an_open_keypad_of_the_receiver_keeps_the_knobs() {
    let mut bench = Bench::new();
    bench.press(Key::SmallKnob).unwrap();
    bench.touch(Touch::StandbyWindow).unwrap();
    bench.wait(100.0);
    assert_eq!(bench.window().side, NAV);
    bench.touch(Touch::Back).unwrap();
    bench.wait(29.5);
    assert_eq!(bench.window().side, NAV);
    bench.wait(1.0);
    assert_eq!(bench.window().side, COM);
}

// NTN-007 to NTN-009, NNV-001, NCM-001, NCM-002
#[test]
fn the_knobs_turn_the_standby_and_go_round_at_the_ends() {
    let mut bench = Bench::new();
    let turns = [
        (Knob::Large, 1, 125_850),
        (Knob::Small, 1, 125_875),
        (Knob::Small, 5, 125_000),
        (Knob::Small, -1, 125_975),
        (Knob::Large, 11, 136_975),
        (Knob::Large, 1, 118_975),
        (Knob::Large, -1, 136_975),
        (Knob::Small, 0, 136_975),
        (Knob::Large, 19, 136_975),
    ];
    for (knob, clicks, standby) in turns {
        bench.turn(knob, clicks).unwrap();
        assert_eq!(bench.khz(COM), [118_000, standby], "{knob:?} {clicks}");
    }
    for clicks in [i32::MAX, i32::MIN] {
        bench.turn(Knob::Large, clicks).unwrap();
        bench.turn(Knob::Small, clicks).unwrap();
    }
    bench.press(Key::SmallKnob).unwrap();
    for (knob, clicks, standby) in [
        (Knob::Small, -1, 113_950),
        (Knob::Large, 4, 117_950),
        (Knob::Large, 1, 108_950),
        (Knob::Small, 1, 108_000),
    ] {
        bench.turn(knob, clicks).unwrap();
        assert_eq!(bench.khz(NAV), [110_300, standby]);
    }
}

// NCM-002
#[test]
fn narrow_channels_come_only_when_they_were_chosen() {
    let mut memory = memory();
    memory.settings.spacing = ComSpacing::Narrow;
    memory.radios.com.channels.standby = com(136_975);
    let mut bench = Bench::of(memory, setup());
    let mut seen = Vec::new();
    for _ in 0..4 {
        bench.turn(Knob::Small, 1).unwrap();
        seen.push(bench.khz(COM)[1]);
    }
    assert_eq!(seen, [136_980, 136_985, 136_990, 136_000]);
    bench.turn(Knob::Small, -5).unwrap();
    assert_eq!(bench.khz(COM)[1], 136_965);
    assert_eq!(bench.window().frequencies.standby.to_string(), "136.965");
}

// NCM-003
#[test]
fn a_narrow_channel_stays_when_the_spacing_becomes_wide() {
    let mut memory = memory();
    memory.radios.com.channels.active = com(132_010);
    memory.radios.com.channels.standby = com(132_015);
    let mut bench = Bench::of(memory, setup());
    bench.wait(60.0);
    assert_eq!(bench.khz(COM), [132_010, 132_015]);
    // Two decimals, and the third is left out.
    assert_eq!(bench.window().frequencies.standby.to_string(), "132.01");
    bench.turn(Knob::Large, 1).unwrap();
    assert_eq!(bench.khz(COM)[1], 133_015);
    bench.turn(Knob::Small, 1).unwrap();
    assert_eq!(bench.khz(COM)[1], 133_025);
}

// NTN-010 to NTN-012
#[test]
fn a_touch_on_the_active_window_and_the_held_knob_exchange_the_frequencies() {
    let mut bench = Bench::new();
    bench.touch(Touch::ActiveWindow).unwrap();
    assert_eq!(bench.khz(COM), [124_850, 118_000]);
    bench.down(Key::SmallKnob);
    assert_eq!(bench.view().knobs.double[0], "Hold for Flip-Flop");
    bench.wait(5.0);
    assert_eq!(bench.khz(COM), [118_000, 124_850]);
    bench.up(Key::SmallKnob).unwrap();
    assert_eq!(bench.window().side, COM);
    assert_eq!(bench.khz(NAV), [110_300, 113_000]);
}

// NTN-013
#[test]
fn what_was_turned_is_the_standby_already_when_the_knob_is_pressed() {
    let mut bench = Bench::new();
    bench.turn(Knob::Large, 3).unwrap();
    bench.press(Key::SmallKnob).unwrap();
    assert_eq!(bench.khz(COM), [118_000, 127_850]);
}

// NTN-014 to NTN-016, NUN-006
#[test]
fn the_standby_window_opens_the_keypad_with_its_frequency() {
    let mut bench = Bench::new();
    for (standby, monitor, title) in [
        (124_850, Some(false), "COM Standby"),
        (113_000, None, "NAV Standby"),
    ] {
        bench.touch(Touch::StandbyWindow).unwrap();
        let page = dial(&bench);
        assert_eq!(in_field(&bench), Some(standby));
        assert_eq!((page.has_transfer, page.monitor), (true, monitor));
        assert_eq!((page.title(), page.entry.is_changed()), (title, false));
        assert_eq!(bench.view().left.key, Some(LeftKey::Find));
        assert_eq!(bench.view().right, Right::Enter);
        assert_eq!(bench.view().knobs.double[1], "Psh Enter");
        let again = bench.touch(Touch::StandbyWindow);
        assert_eq!(again, Err(Refused::KeyInhibited));
        bench.touch(Touch::Back).unwrap();
        bench.press(Key::SmallKnob).unwrap();
    }
}

impl Bench {
    /// On a keypad for a number that is no frequency: what is turned there tunes no radio, and
    /// what stands beside the knobs says what they are for (NUN-010).
    pub(super) fn has_knobs_for_a_number(&mut self) {
        assert_eq!(self.view().knobs.double, ["Num Entry", "Psh Enter"]);
        let before = [COM, NAV].map(|side| self.khz(side));
        for knob in [Knob::Large, Knob::Small] {
            assert_eq!(self.turn(knob, 3), Err(Refused::KeyInhibited), "{knob:?}");
        }
        assert_eq!([COM, NAV].map(|side| self.khz(side)), before);
    }
}

#[test]
fn on_the_keypads_of_the_utilities_no_radio_is_tuned() {
    let keypads: [&[UtilityTouch]; 2] = [
        &[UtilityTouch::Key(UtilityKey::Timers), UtilityTouch::Preset],
        &[
            UtilityTouch::Key(UtilityKey::AirData),
            UtilityTouch::Air(AirTouch::Sensors),
            UtilityTouch::Air(AirTouch::Input(AirInput::Airspeed)),
        ],
    ];
    for touches in keypads {
        let mut bench = Bench::new();
        bench.touch(Touch::Home(HomeKey::Utilities)).unwrap();
        for touch in touches {
            bench.touch(Touch::Utility(*touch)).unwrap();
        }
        bench.has_knobs_for_a_number();
    }
}

#[test]
fn the_keypad_tells_which_figures_the_crew_has_typed() {
    let filled = |bench: &Bench| dial(bench).entry.filled();
    let mut bench = Bench::new();
    bench.touch(Touch::StandbyWindow).unwrap();
    assert_eq!(filled(&bench), None);
    // The 1 that was left out counts as typed.
    for (digit, count) in [(2, 2), (7, 3), (2, 4), (5, 5)] {
        bench.digits(&[digit]);
        assert_eq!(filled(&bench), Some(count), "{digit}");
    }
    for count in [4, 3, 2, 0] {
        bench.touch(Touch::Erase).unwrap();
        assert_eq!(filled(&bench), Some(count));
    }
    bench.digits(&[1]);
    assert_eq!(filled(&bench), Some(1));
}

// NTN-020, NTN-021
#[test]
fn the_leading_one_and_zeros_at_the_end_may_be_left_out() {
    let typed: [(&[u8], u32); 12] = [
        (&[2], 120_000),
        (&[2, 7], 127_000),
        (&[2, 7, 2], 127_200),
        (&[2, 1, 5], 121_500),
        (&[1, 2, 1, 5], 121_500),
        (&[1, 8], 118_000),
        (&[1, 1, 8, 3], 118_300),
        (&[3, 6, 9, 7], 136_975),
        (&[1, 3, 6, 9, 7, 5], 136_975),
        (&[2, 1, 7, 2], 121_725),
        (&[1], 118_000),
        (&[1, 1], 118_000),
    ];
    for (digits, khz) in typed {
        let mut bench = Bench::new();
        bench.touch(Touch::StandbyWindow).unwrap();
        bench.digits(digits);
        assert_eq!(in_field(&bench), Some(khz), "{digits:?}");
        bench.touch(Touch::Enter).unwrap();
        assert_eq!(bench.khz(COM), [118_000, khz]);
        assert!(bench.is_home());
    }
    let typed: [(&[u8], u32); 4] = [
        (&[1, 0, 3], 110_300),
        (&[1, 1, 0, 3], 110_300),
        (&[0, 9, 0, 5], 109_050),
        (&[1, 5], 115_000),
    ];
    for (digits, khz) in typed {
        let mut bench = Bench::new();
        bench.press(Key::SmallKnob).unwrap();
        bench.touch(Touch::StandbyWindow).unwrap();
        bench.digits(digits);
        assert_eq!(in_field(&bench), Some(khz), "{digits:?}");
    }
}

// NTN-018, NTN-019
#[test]
fn xfer_makes_the_entered_frequency_the_active_one() {
    let mut bench = Bench::new();
    bench.touch(Touch::StandbyWindow).unwrap();
    bench.digits(&[2, 7, 2]);
    bench.touch(Touch::Transfer).unwrap();
    assert_eq!(bench.khz(COM), [127_200, 118_000]);
    assert!(bench.is_home());
}

// NTN-022
#[test]
fn a_figure_that_is_not_possible_asks_before_anything_is_tuned() {
    for (key, after) in [
        (Touch::Enter, [118_000, 120_000]),
        (Touch::Transfer, [120_000, 118_000]),
    ] {
        let mut bench = Bench::new();
        bench.touch(Touch::StandbyWindow).unwrap();
        bench.digits(&[2]);
        assert!(!dial(&bench).entry.is_doubtful());
        // The megahertz end at 136.
        bench.touch(Touch::Erase).unwrap();
        bench.digits(&[3, 9]);
        assert!(dial(&bench).entry.is_doubtful());
        assert_eq!(in_field(&bench), Some(130_000));
        bench.touch(key).unwrap();
        assert!(dial(&bench).asks);
        assert_eq!(bench.khz(COM), [118_000, 124_850]);
        assert_eq!(bench.touch(Touch::Digit(1)), Err(Refused::KeyInhibited));
        bench.touch(Touch::Decline).unwrap();
        assert_eq!(bench.touch(Touch::Confirm), Err(Refused::KeyInhibited));
        // The figure that was left out goes first, and the one before it stays.
        bench.touch(Touch::Erase).unwrap();
        assert!(!dial(&bench).entry.is_doubtful());
        assert_eq!(in_field(&bench), Some(130_000));
        bench.touch(Touch::Erase).unwrap();
        bench.digits(&[2, 0, 0, 0, 0, 0]);
        bench.touch(key).unwrap();
        bench.touch(Touch::Confirm).unwrap();
        assert_eq!(bench.khz(COM), after);
    }
}

#[test]
fn an_erased_field_tunes_nothing() {
    let mut bench = Bench::new();
    bench.touch(Touch::StandbyWindow).unwrap();
    bench.touch(Touch::Erase).unwrap();
    assert_eq!(in_field(&bench), None);
    for key in [Touch::Enter, Touch::Transfer] {
        assert_eq!(bench.touch(key), Err(Refused::KeyInhibited));
    }
    assert_eq!(bench.touch(Touch::Digit(10)), Err(Refused::ValueOutOfRange));
    assert_eq!(bench.khz(COM), [118_000, 124_850]);
}

// NTN-023
#[test]
fn cancel_leaves_the_standby_as_it_was() {
    let mut bench = Bench::new();
    bench.touch(Touch::StandbyWindow).unwrap();
    bench.digits(&[2, 7]);
    assert_eq!(bench.view().left.back, Some(BackKey::Cancel));
    bench.touch(Touch::Back).unwrap();
    assert_eq!(bench.khz(COM), [118_000, 124_850]);
}

// NUN-010, NTN-017
#[test]
fn on_the_keypad_page_the_knobs_turn_the_entry_and_a_press_is_enter() {
    let mut bench = Bench::new();
    bench.touch(Touch::StandbyWindow).unwrap();
    bench.turn(Knob::Large, 1).unwrap();
    assert_eq!(in_field(&bench), Some(125_850));
    assert_eq!(bench.khz(COM)[1], 124_850);
    bench.press(Key::SmallKnob).unwrap();
    assert_eq!(bench.khz(COM)[1], 125_850);
    assert_eq!(bench.window().side, COM);
}

// NUN-011, NUN-012, NNV-006, NCM-004, NCM-005
#[test]
fn the_volume_knob_works_the_radio_that_is_selected_and_shows_percent_for_a_while() {
    let mut bench = Bench::new();
    let volumes = |bench: &Bench| {
        let radios = bench.unit.memory().radios;
        [radios.com.volume.get(), radios.nav.volume.get()]
    };
    assert_eq!(bench.window().volume, None);
    bench.turn(Knob::Volume, 2).unwrap();
    assert_eq!(volumes(&bench), [0.6, 0.5]);
    assert_eq!(bench.window().volume, Some(60));
    bench.wait(2.75);
    assert_eq!(bench.window().volume, Some(60));
    bench.wait(0.25);
    assert_eq!(bench.window().volume, None);
    bench.press(Key::SmallKnob).unwrap();
    bench.turn(Knob::Volume, i32::MIN).unwrap();
    assert_eq!(volumes(&bench), [0.6, 0.0]);
    bench.turn(Knob::Volume, i32::MAX).unwrap();
    assert_eq!(volumes(&bench), [0.6, 1.0]);
}

// NPW-030 to NPW-032
#[test]
fn frequencies_and_volume_outlast_the_supply_and_the_switches_do_not() {
    let mut bench = Bench::new();
    bench.turn(Knob::Volume, 4).unwrap();
    bench.touch(Touch::ActiveWindow).unwrap();
    bench.press(Key::VolumeKnob).unwrap();
    bench.touch(Touch::StandbyWindow).unwrap();
    bench.touch(Touch::Monitor).unwrap();
    let before = bench.unit.memory();
    bench.lose_supply();
    assert_eq!(bench.unit.memory(), before);
    let state = bench.unit.state().unwrap();
    assert_eq!(state.com.active, com(124_850));
    assert_eq!(state.com.volume.get(), 0.7);
    assert!(!state.com.squelch_open && !state.com.monitoring && !state.nav.ident_audible);
}

// NPW-015
#[test]
fn the_radios_can_be_worked_on_the_start_pages() {
    let mut bench = Bench::testing();
    bench.turn(Knob::Large, 1).unwrap();
    bench.touch(Touch::ActiveWindow).unwrap();
    assert_eq!(bench.khz(COM), [125_850, 118_000]);
    bench.touch(Touch::StandbyWindow).unwrap();
    // Finding a frequency needs the databases (NPW-016).
    assert_eq!(bench.view().left.key, None);
    assert_eq!(bench.touch(Touch::Find), Err(Refused::KeyInhibited));
    bench.touch(Touch::Back).unwrap();
    assert!(matches!(bench.page(), PageView::SelfTest(_)));
    let mut first = Bench::starting(memory(), None);
    for touch in [Touch::ActiveWindow, Touch::StandbyWindow] {
        assert_eq!(first.touch(touch), Err(Refused::KeyInhibited));
    }
}

#[test]
fn the_display_works_the_radios_over_its_line() {
    let mut bench = Bench::new();
    let mut ask = |request| bench.unit.act(Action::Ask(request));
    let quiet = Volume::new(0.1).unwrap();
    let to_com = |request| RadioRequest::Com(Radio::First, request);
    let to_nav = |request| RadioRequest::Nav(Radio::First, request);
    for request in [
        to_com(ComRequest::Standby(com(121_900))),
        to_com(ComRequest::Swap),
        to_com(ComRequest::Active(com(122_800))),
        to_com(ComRequest::Volume(quiet)),
        to_com(ComRequest::Squelch(true)),
        to_com(ComRequest::Monitor(true)),
        to_nav(NavRequest::Standby(nav(109_500))),
        to_nav(NavRequest::Swap),
        to_nav(NavRequest::Active(nav(117_950))),
        to_nav(NavRequest::Volume(quiet)),
    ] {
        assert_eq!(ask(request), Ok(()), "{request:?}");
    }
    let narrow = to_com(ComRequest::Active(com(122_805)));
    assert_eq!(ask(narrow), Err(Refused::FrequencyOutOfRange));
    let above = to_com(ComRequest::Standby(com(136_990)));
    assert_eq!(ask(above), Err(Refused::FrequencyOutOfRange));
    for other in [
        RadioRequest::Com(Radio::Second, ComRequest::Swap),
        RadioRequest::Nav(Radio::Second, NavRequest::Swap),
        RadioRequest::Transponder(TransponderRequest::Ident),
    ] {
        assert_eq!(ask(other), Err(Refused::NoSuchRadio));
    }
    assert_eq!(bench.khz(COM), [122_800, 121_900]);
    assert_eq!(bench.khz(NAV), [117_950, 109_500]);
    let state = bench.unit.state().unwrap();
    assert!(state.com.squelch_open && state.com.monitoring);
    assert_eq!([state.com.volume, state.nav.volume], [quiet, quiet]);
    for request in [ComRequest::Squelch(false), ComRequest::Monitor(false)] {
        bench.unit.act(Action::Ask(to_com(request))).unwrap();
    }
    let state = bench.unit.state().unwrap();
    assert!(!state.com.squelch_open && !state.com.monitoring);
}
