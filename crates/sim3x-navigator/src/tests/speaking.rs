use sim3x_lines::ComFault;

use super::*;

fn heard(bench: &Bench) -> Option<Heard> {
    bench.unit.com_sound().unwrap().heard
}

// NUN-013, NCM-006
#[test]
fn a_brief_press_of_the_volume_knob_opens_the_squelch_and_closes_it() {
    let mut speech = Bench::new();
    speech.press(Key::VolumeKnob).unwrap();
    speech.inputs.received.com = [Some(com(118_000)), None];
    speech.wait(STEP_S);
    let sound = speech.unit.com_sound().unwrap();
    assert!(!sound.has_noise, "somebody speaks");
    let mut bench = Bench::new();
    for is_open in [true, false] {
        bench.press(Key::VolumeKnob).unwrap();
        assert_eq!(bench.window().has_open_squelch, is_open);
        assert_eq!(bench.unit.com_sound().unwrap().has_noise, is_open);
        assert_eq!(bench.unit.state().unwrap().com.squelch_open, is_open);
    }
}

// NCM-007, NCM-008
#[test]
fn rx_and_tx_stand_beside_the_name_while_it_receives_or_sends() {
    let mut bench = Bench::new();
    let sign = |bench: &Bench| bench.window().sign.map(RadioSign::as_str);
    assert_eq!(sign(&bench), None);
    bench.inputs.received.com = [None, Some(com(118_000))];
    bench.wait(STEP_S);
    assert_eq!(sign(&bench), Some("RX"));
    bench.inputs.talks = true;
    bench.wait(STEP_S);
    assert_eq!(sign(&bench), Some("TX"));
    assert_eq!(heard(&bench), None, "it hears nothing while it sends");
    bench.press(Key::SmallKnob).unwrap();
    assert_eq!(sign(&bench), None, "the receiver has no such sign");
    bench.inputs = healthy();
    bench.inputs.received.com = [Some(com(124_850)), None];
    bench.wait(STEP_S);
    assert_eq!(heard(&bench), None, "nobody listens to the standby");
}

// NCM-009 to NCM-011, NUN-020
#[test]
fn mon_hears_the_standby_until_somebody_speaks_on_the_active_frequency() {
    let mut bench = Bench::new();
    let [active, standby] = [com(118_000), com(124_850)].map(Some);
    let bar = |bench: &Bench| match bench.page() {
        PageView::Dial(view) => view.monitor,
        other => panic!("{other:?}"),
    };
    bench.touch(Touch::StandbyWindow).unwrap();
    bench.touch(Touch::Monitor).unwrap();
    assert_eq!(bar(&bench), Some(true));
    assert!(bench.window().is_monitoring);
    assert_eq!(bench.unit.com_monitored(), standby);
    for (on_air, expected) in [
        ([standby, None], Some(Heard::Standby)),
        ([standby, active], Some(Heard::Active)),
        ([standby, None], Some(Heard::Standby)),
    ] {
        bench.inputs.received.com = on_air;
        bench.wait(STEP_S);
        assert_eq!(heard(&bench), expected);
    }
    let mut receiver = bench;
    receiver.touch(Touch::Back).unwrap();
    receiver.press(Key::SmallKnob).unwrap();
    assert!(!receiver.window().is_monitoring, "the receiver has no MON");
    let mut alone = bench;
    alone.inputs.faults.com.is_silent = true;
    alone.wait(STEP_S);
    assert_eq!(alone.unit.com_monitored(), None);
    bench.touch(Touch::Monitor).unwrap();
    assert_eq!((bar(&bench), heard(&bench)), (Some(false), None));
    assert!(!bench.window().is_monitoring);
    assert_eq!(bench.unit.com_monitored(), None);
}

// NCM-017, NCM-018, NFL-015, NMS-072
#[test]
fn it_stops_sending_after_thirty_seconds_until_the_talk_key_was_let_go() {
    let mut bench = Bench::new();
    bench.inputs.talks = true;
    bench.wait(30.0);
    assert!(bench.unit.transmission().is_some());
    assert_eq!(bench.unit.state().unwrap().com.pilot_key, None);
    bench.wait(STEP_S);
    assert_eq!(bench.unit.transmission(), None);
    let held = bench.unit.state().unwrap().com.pilot_key.unwrap().held;
    assert_eq!(held.map(Seconds::get), Some(30.0));
    assert_eq!(bench.messages(), [Message::TalkKeyStuck]);
    bench.inputs.talks = false;
    bench.wait(STEP_S);
    assert_eq!(bench.messages(), []);
    bench.inputs.talks = true;
    bench.wait(STEP_S);
    assert!(bench.unit.transmission().is_some());
}

// NFL-017
#[test]
fn a_hot_radio_or_a_low_supply_sends_with_less_power() {
    type Break = fn(&mut Faults);
    let faults: [(Break, Option<ComFault>); 3] = [
        (|_| {}, None),
        (|faults| faults.com.is_hot = true, Some(ComFault::Hot)),
        (|faults| faults.com.is_low = true, Some(ComFault::LowSupply)),
    ];
    for (put_in, fault) in faults {
        let mut bench = Bench::new();
        bench.inputs.talks = true;
        put_in(&mut bench.inputs.faults);
        bench.wait(STEP_S);
        let sent = bench.unit.transmission().unwrap();
        assert_eq!(sent.is_reduced, fault.is_some());
        assert_eq!(bench.unit.state().unwrap().com.fault, fault);
    }
}
