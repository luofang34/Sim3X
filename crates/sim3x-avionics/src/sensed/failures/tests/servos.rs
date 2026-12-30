//! What goes wrong with the servos of the autopilot and with the switch that disconnects them.

use super::*;
use crate::refusal::Refusal;
use crate::sensed::Yoke;
use crate::suite::alerts::Sound;

const PRESSED: Yoke = Yoke {
    disconnect: true,
    trim: 0,
};

fn switch(flier: &mut Flier, name: &str, on: bool) {
    assert!(flier.failures.switch(name, on), "{name}");
    flier.fly(0.2);
}

fn engage(flier: &mut Flier) -> bool {
    flier.send(Command::Afcs(AfcsKey::Autopilot));
    flier.fly(0.2);
    flier.suite.afcs.is_engaged()
}

/// The words are all that is written of these faults: what a stuck clutch does to the
/// autopilot is not known, and it goes on.
#[test]
fn a_servo_that_reports_a_fault_goes_on_flying() {
    for servo in ["roll-servo", "pitch-servo", "trim-servo"] {
        for trouble in ["hot", "supply", "clutch"] {
            let failure = Failure::named(&format!("{servo}-{trouble}")).unwrap();
            assert!(flies_on(failure, false), "{servo}: {trouble}");
        }
    }
    assert!(flies_on(
        Failure::Autopilot(AutopilotFailure::TrimInput),
        false
    ));
}

/// The message about a clutch names no servo.
#[test]
fn two_stuck_clutches_are_one_message() {
    let mut flier = healthy();
    let told = |flier: &Flier| {
        let messages = flier.suite.alerts.messages.iter();
        messages
            .filter(|message| message.text == "Servo Clutch Fault")
            .count()
    };
    switch(&mut flier, "roll-servo-clutch", true);
    switch(&mut flier, "pitch-servo-clutch", true);
    assert_eq!(told(&flier), 1);
    switch(&mut flier, "roll-servo-clutch", false);
    assert_eq!(told(&flier), 1, "the other is still stuck");
    switch(&mut flier, "pitch-servo-clutch", false);
    assert_eq!(told(&flier), 0);
}

/// 02291-01r11#s5-2-1-1: a disconnect switch that is shorted reads as pressed.
#[test]
fn a_shorted_disconnect_switch_keeps_the_autopilot_off() {
    let mut flier = healthy();
    assert!(engage(&mut flier));
    switch(&mut flier, "disconnect-shorted", true);
    assert!(!flier.suite.afcs.is_engaged());
    assert!(flier.suite.afcs.disconnected().is_some());
    flier.send(Command::Afcs(AfcsKey::Disconnect));
    let alerts = flier.suite.afcs.disconnected().is_some();
    assert!(alerts, "nobody can press what reads as pressed");
    // The first press answers the alert of the disconnection, and engages nothing.
    assert!(!engage(&mut flier));
    for key in [AfcsKey::Autopilot, AfcsKey::Level] {
        let refused = flier.ask(Command::Afcs(key));
        assert_eq!(refused, Err(Refusal::ServosUnavailable), "{key:?}");
        flier.fly(0.2);
        assert!(!flier.suite.afcs.is_engaged(), "{key:?}");
    }
    switch(&mut flier, "disconnect-shorted", false);
    assert!(engage(&mut flier));
}

/// 190-02472-00, "AFCS Aural Alert": with the breaker out neither the switch on the yoke nor the
/// autopilot's key is heard, and the annunciation on the display is what is left.
#[test]
fn without_power_the_alert_is_silenced_on_the_display_alone() {
    let mut flier = healthy();
    assert!(engage(&mut flier));
    switch(&mut flier, "autopilot-power", true);
    assert!(!flier.suite.afcs.is_engaged());
    let alerts = |flier: &Flier| flier.suite.afcs.disconnected().is_some();
    assert!(alerts(&flier));
    flier.send(Command::Afcs(AfcsKey::Disconnect));
    flier.fly(0.2);
    assert!(alerts(&flier), "the switch on the yoke");
    let refused = flier.ask(Command::Afcs(AfcsKey::Autopilot));
    assert_eq!(refused, Err(Refusal::ServosUnavailable));
    flier.fly(0.2);
    assert!(alerts(&flier), "the autopilot's key");
    flier.send(Command::Afcs(AfcsKey::Acknowledge));
    flier.fly(0.2);
    assert!(!alerts(&flier), "the annunciation");
    switch(&mut flier, "autopilot-power", false);
    // The servos test themselves first, as whenever they get power.
    let refused = flier.ask(Command::Afcs(AfcsKey::Autopilot));
    assert_eq!(refused, Err(Refusal::PreflightTest));
    flier.fly(8.1);
    assert!(engage(&mut flier));
}

/// 02291-02r11#tab-messages: the voices come from the controller, and the tones do not. The one
/// that says that it engages is that of the protection.
#[test]
fn a_controller_without_its_voices_engages_in_silence() {
    let voice = Sound::EngagingAutopilot;
    for missing in [false, true] {
        let mut flier = healthy();
        switch(&mut flier, "autopilot-voices", missing);
        flier.hands = Some([55.0, 3.0]);
        assert!(flier.fly_until(30.0, |flier| flier.suite.afcs.is_engaged()));
        let given = |flier: &Flier, sound: Sound| {
            let mut sounds = flier.suite.alerts.sounds.iter();
            sounds.any(|(_, given)| *given == sound)
        };
        assert_eq!(given(&flier, voice), !missing);
        assert_eq!(flier.suite.standing().any(|sound| sound == voice), !missing);
        flier.hands = None;
        flier.send(Command::Afcs(AfcsKey::Disconnect));
        flier.fly(0.2);
        assert!(given(&flier, Sound::Disconnect));
    }
}

/// That the autopilot's own key and the trim switch still disconnect is assumed: they do not
/// go through this switch.
#[test]
fn a_dead_disconnect_switch_leaves_the_other_ways_to_disconnect() {
    let mut flier = healthy();
    switch(&mut flier, "disconnect-dead", true);
    assert!(engage(&mut flier));
    flier.servos.disconnect_held = true;
    flier.fly(0.5);
    flier.send(Command::Afcs(AfcsKey::Disconnect));
    flier.fly(0.5);
    assert!(flier.suite.afcs.is_engaged(), "nothing comes through");
    flier.servos.disconnect_held = false;

    flier.send(Command::Afcs(AfcsKey::Autopilot));
    flier.fly(0.2);
    assert!(!flier.suite.afcs.is_engaged(), "the key");
    flier.send(Command::Afcs(AfcsKey::Acknowledge));
    assert!(engage(&mut flier));
    flier.servos.trim_switch = true;
    flier.fly(0.2);
    assert!(!flier.suite.afcs.is_engaged(), "the trim switch");
}

/// The servos are wired to the switch past the display, and a short passes a dead contact.
#[test]
fn the_servos_get_what_comes_through_the_disconnect_switch() {
    let [shorted, dead] =
        [DisconnectFailure::Shorted, DisconnectFailure::Dead].map(Failure::DisconnectSwitch);
    let free = Yoke {
        disconnect: false,
        trim: 1,
    };
    for (failed, from_free, from_pressed) in [
        (&[][..], false, true),
        (&[shorted], true, true),
        (&[dead], false, false),
        (&[shorted, dead], true, true),
        (&[dead, shorted], true, true),
    ] {
        let mut failures = Failures::default();
        for failure in failed {
            failures.fail_at(*failure, 5.0);
        }
        assert_eq!(failures.yoke(free, 4.0), free, "{failed:?} to come");
        assert_eq!(failures.yoke(PRESSED, 4.0), PRESSED, "{failed:?} to come");
        let through = failures.yoke(free, 5.0);
        assert_eq!(through.disconnect, from_free, "{failed:?}");
        assert_eq!(through.trim, 1, "the trim switch is another");
        let through = failures.yoke(PRESSED, 5.0);
        assert_eq!(through.disconnect, from_pressed, "{failed:?}");
    }
}
