//! Units of the radio stack that nothing is heard from.

use super::*;
use crate::command::AudioSwitch;
use crate::refusal::Refusal;
use crate::sensed::ReceiverState;
use crate::suite::radios::{AudioSource, Isolation, Radios};

fn ask(flier: &mut Flier, command: RadioCommand) -> Result<(), Refusal> {
    flier.ask(Command::Radio(command))
}

fn switch(flier: &mut Flier, name: &str, on: bool) {
    assert!(flier.failures.switch(name, on), "{name}");
    flier.fly(0.2);
}

/// The transponder is wired to the air data and attitude unit, which speaks for it to the
/// display and gives it the altitude. The traffic reaches the display another way.
#[test]
fn a_dead_attitude_unit_takes_the_transponder_with_it() {
    let mut flier = healthy();
    let reply = |flier: &Flier| {
        let suite = &flier.suite;
        suite.radios.transponder.reply(&suite.sensed).unwrap()
    };
    assert!(reply(&flier).altitude_ft.is_some());
    // What only its sensors lose leaves the unit speaking.
    for sensors in ["attitude", "air-data"] {
        switch(&mut flier, sensors, true);
        assert_eq!(flier.suite.sensed.units.transponder, None, "{sensors}");
        switch(&mut flier, sensors, false);
    }
    switch(&mut flier, "adahrs", true);
    let sensed = &flier.suite.sensed;
    assert_eq!(sensed.units.transponder, Some(TransponderFault::Silent));
    assert!(sensed.traffic.is_some());
    assert_eq!(sensed.data_link.state, ReceiverState::Operating);
    assert_eq!(reply(&flier).altitude_ft, None);
    let refused = ask(&mut flier, RadioCommand::Code(0o4321));
    assert_eq!(refused, Err(Refusal::UnitSilent));
    // It cannot tell of a fault of its own either, whichever came first.
    switch(&mut flier, "transponder", true);
    let told = flier.suite.sensed.units.transponder;
    assert_eq!(told, Some(TransponderFault::Silent));
}

/// Without power, and with its line broken, a radio cannot be tuned: it keeps what it was
/// tuned to.
#[test]
fn a_radio_that_is_not_heard_takes_no_command() {
    for (failure, com, nav) in [
        ("com1-power", true, false),
        ("nav1-power", false, true),
        ("radio1-link", true, true),
    ] {
        let mut flier = healthy();
        flier.fault = |sensed| {
            sensed.com_receiving = [true; 2];
            sensed.com_transmitting = [true; 2];
        };
        flier.fly(0.2);
        let before = flier.suite.radios.clone();
        switch(&mut flier, failure, true);
        let units = flier.suite.sensed.units;
        assert_eq!(units.com, [com.then_some(ComFault::Silent), None]);
        assert_eq!(units.nav, [nav.then_some(NavFault::Silent), None]);
        assert_eq!(flier.suite.sensed.com_receiving, [!com, true], "{failure}");
        assert_eq!(flier.suite.sensed.com_transmitting, [!com, true]);
        assert_eq!(flier.suite.sensed.nav[0].is_none(), nav, "{failure}");
        for (id, silent) in [(TunerId::Com(0), com), (TunerId::Nav(0), nav)] {
            for command in [
                RadioCommand::Swap(id),
                RadioCommand::Swap(id),
                RadioCommand::Volume(id, before.tuner(id).unwrap().volume),
            ] {
                let expected = if silent {
                    Err(Refusal::UnitSilent)
                } else {
                    Ok(())
                };
                assert_eq!(ask(&mut flier, command.clone()), expected, "{command:?}");
            }
        }
        switch(&mut flier, failure, false);
        let tuned = |radios: &Radios| {
            let first = [&radios.com[0], &radios.nav[0]];
            first.map(|tuner| [tuner.active_khz, tuner.standby_khz])
        };
        assert_eq!(tuned(&flier.suite.radios), tuned(&before), "{failure}");
        assert_eq!(ask(&mut flier, RadioCommand::Swap(TunerId::Com(0))), Ok(()));
    }
}

/// It leaves the pilot on the first radio, whether it has failed or has no power.
#[test]
fn an_audio_panel_without_power_connects_the_pilot_to_the_first_radio() {
    for failure in ["audio-panel", "audio-panel-power"] {
        let mut flier = healthy();
        flier.fault = |sensed| sensed.com_receiving = [true; 2];
        ask(&mut flier, RadioCommand::Hear(TunerId::Com(1), true)).unwrap();
        ask(&mut flier, RadioCommand::Microphone(1)).unwrap();
        flier.fly(0.2);
        assert!(flier.suite.sensed.audio_panel_works());
        switch(&mut flier, failure, true);
        assert!(!flier.suite.sensed.audio_panel_works(), "{failure}");
        let mix = flier.suite.audio_mix();
        assert_eq!(mix.headsets[0].talks_on, Some(0), "{failure}");
        assert!(
            mix.headsets[0].level(AudioSource::Com(1)) == 0.0,
            "{failure}"
        );
        for command in [
            RadioCommand::Microphone(0),
            RadioCommand::Hear(TunerId::Com(1), false),
            RadioCommand::Audio(AudioSwitch::Split),
            RadioCommand::Isolate(Isolation::Pilot),
            RadioCommand::Intercom(0, 0.1),
        ] {
            let refused = ask(&mut flier, command.clone());
            assert_eq!(refused, Err(Refusal::UnitSilent), "{command:?}");
        }
        // The radios themselves are tuned on the display.
        assert_eq!(ask(&mut flier, RadioCommand::Swap(TunerId::Com(0))), Ok(()));
    }
}
