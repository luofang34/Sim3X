//! The autopilot is disconnected, by the crew or by a failure.

use super::*;
use crate::navdata::Database;
use crate::refusal::Refusal;
use crate::suite::afcs::Afcs;
use crate::suite::alerts::Sound;

fn engaged() -> Flier {
    let mut flier = cruise();
    press(
        &mut flier,
        &[AfcsKey::Autopilot, AfcsKey::Heading, AfcsKey::Altitude],
    );
    flier.fly(0.1);
    flier
}

fn without_servos(flier: &mut Flier) {
    flier.servos.available = false;
    flier.fly(0.1);
}

fn without_air_data(flier: &mut Flier) {
    flier.fault = |sensed| sensed.air = None;
    flier.fly(0.1);
}

fn without_attitude(flier: &mut Flier) {
    flier.fault = |sensed| sensed.attitude = None;
    flier.fly(0.1);
}

/// The guide wants a valid navigation database for the modes of a receiver (p. 325). One out
/// of date is good enough, and the satellites need none.
#[test]
fn what_a_receiver_gives_is_flown_only_with_a_navigation_database() {
    let lose = |f: &mut Flier| {
        f.world.missing = [Database::Navigation].to_vec();
        f.fly(6.0);
    };
    let refused = Err(Refusal::NoDatabase);
    for (from, key) in [
        (on_radial as fn() -> Flier, AfcsKey::Navigation),
        (on_localizer, AfcsKey::Navigation),
        (on_localizer, AfcsKey::Approach),
    ] {
        let mut flier = from();
        lose(&mut flier);
        assert_eq!(flier.ask(Command::Afcs(key)), refused, "{key:?}");
        assert!(!flier.suite.afcs.director().is_some());
        let mut expired = from();
        for edition in &mut expired.world.editions {
            edition.expires_utc_s = Some(1_000_000_000);
        }
        expired.fly(6.0);
        assert_eq!(expired.ask(Command::Afcs(key)), Ok(()), "{key:?}");
    }
    let flown = |keys: &'static [AfcsKey]| {
        move |f: &mut Flier| {
            press(f, keys);
            f.fly(1.0);
        }
    };
    const NAV: &[AfcsKey] = &[AfcsKey::Autopilot, AfcsKey::Altitude, AfcsKey::Navigation];
    for (from, before, after) in [
        (
            on_course as fn() -> Flier,
            "AP | GPS | ALT",
            "AP | GPS | ALT",
        ),
        (on_radial, "AP | VOR | ALT", "AP | [VOR] VOR! ROL | ALT"),
        (on_localizer, "AP | LOC | ALT", "AP | LOC! ROL | ALT"),
    ] {
        let mut flier = from();
        flown(NAV)(&mut flier);
        assert_eq!(status_box(&flier).replace('*', ""), before);
        lose(&mut flier);
        assert_eq!(status_box(&flier), after);
    }
}

#[test]
fn the_crew_disconnects_the_autopilot() {
    check(&[
        row(
            "by its key",
            299,
            engaged,
            |f| press(f, &[AfcsKey::Autopilot]),
            "yellow AP | HDG | ALT",
        ),
        row(
            "by the button on the yoke",
            299,
            engaged,
            |f| press(f, &[AfcsKey::Disconnect]),
            "yellow AP | HDG | ALT",
        ),
        row(
            "by the electric trim switch",
            299,
            engaged,
            |f| {
                f.servos.trim_switch = true;
                f.fly(0.1);
            },
            "yellow AP | HDG | ALT",
        ),
        row(
            "acknowledged by the button",
            299,
            engaged,
            |f| press(f, &[AfcsKey::Disconnect, AfcsKey::Disconnect]),
            " | HDG | ALT",
        ),
        row(
            "not acknowledged by a key that is refused",
            299,
            engaged,
            |f| {
                without_servos(f);
                press(f, &[AfcsKey::Autopilot]);
            },
            "red AP | HDG | ALT",
        ),
        row(
            "acknowledged by a touch",
            299,
            engaged,
            |f| press(f, &[AfcsKey::Disconnect, AfcsKey::Acknowledge]),
            " | HDG | ALT",
        ),
        row(
            "five seconds later",
            299,
            engaged,
            |f| {
                press(f, &[AfcsKey::Disconnect]);
                f.fly(5.1);
            },
            " | HDG | ALT",
        ),
        row(
            "a touch that comes after it was engaged again",
            299,
            engaged,
            |f| {
                press(
                    f,
                    &[
                        AfcsKey::Disconnect,
                        AfcsKey::Autopilot,
                        AfcsKey::Autopilot,
                        AfcsKey::Acknowledge,
                    ],
                );
            },
            "AP | HDG | ALT",
        ),
    ]);
}

/// Who has disconnected it flies by hand and goes on doing so: the key that silences the alert of
/// that engages nothing (190-02472-00, "AFCS Aural Alert"; 190-02291-01, section 9.3). When it has
/// let go by itself the key asks for it again.
#[test]
fn the_autopilots_key_first_silences_the_alert_and_then_engages() {
    check(&[
        row(
            "after the button on the yoke",
            349,
            engaged,
            |f| press(f, &[AfcsKey::Disconnect, AfcsKey::Autopilot]),
            " | HDG | ALT",
        ),
        row(
            "after the key itself",
            349,
            engaged,
            |f| press(f, &[AfcsKey::Autopilot, AfcsKey::Autopilot]),
            " | HDG | ALT",
        ),
        row(
            "pressed once more",
            299,
            engaged,
            |f| {
                press(f, &[AfcsKey::Disconnect]);
                press(f, &[AfcsKey::Autopilot, AfcsKey::Autopilot]);
            },
            "AP | HDG | ALT",
        ),
        row(
            "after a failure that is over",
            349,
            engaged,
            |f| {
                without_servos(f);
                f.servos.available = true;
                f.fly(1.0);
                press(f, &[AfcsKey::Autopilot]);
            },
            "AP | HDG | ALT",
        ),
        row(
            "once the alert has ended by itself",
            299,
            engaged,
            |f| {
                press(f, &[AfcsKey::Disconnect]);
                f.fly(5.1);
                press(f, &[AfcsKey::Autopilot]);
            },
            "AP | HDG | ALT",
        ),
    ]);
    // The alert of the yaw damper alone is not the autopilot's to answer.
    let mut flier = cruise();
    flier.suite.aircraft.autopilot.fitted.yaw_damper = true;
    flier.suite.afcs = Afcs::tested(&flier.suite.aircraft);
    press(&mut flier, &[AfcsKey::YawDamper, AfcsKey::YawDamper]);
    assert!(flier.suite.afcs.shown().yaw_undamped.is_some());
    press(&mut flier, &[AfcsKey::Autopilot]);
    assert!(flier.suite.afcs.is_engaged() && flier.suite.afcs.shown().yaw_undamped.is_none());
}

#[test]
fn a_failure_disconnects_the_autopilot() {
    check(&[
        row("servos", 300, engaged, without_servos, "red AP | HDG | ALT"),
        row(
            "servos, a minute later",
            300,
            engaged,
            |f| {
                without_servos(f);
                f.fly(60.0);
            },
            "red AP | HDG | ALT",
        ),
        row(
            "servos, acknowledged",
            349,
            engaged,
            |f| {
                without_servos(f);
                press(f, &[AfcsKey::Acknowledge]);
            },
            "crossed AP | HDG | ALT",
        ),
        row(
            "air data",
            303,
            engaged,
            without_air_data,
            "red AP | HDG | ALT! PIT",
        ),
        row(
            "another mode of the axis ends the flashing",
            303,
            engaged,
            |f| {
                without_air_data(f);
                f.fault = |_| {};
                f.fly(1.0);
                press(f, &[AfcsKey::Acknowledge, AfcsKey::VerticalSpeed]);
            },
            " | HDG | VS [ALTS]",
        ),
        row(
            "a mode of the other axis does not",
            303,
            engaged,
            |f| {
                without_air_data(f);
                press(f, &[AfcsKey::Acknowledge, AfcsKey::Track]);
            },
            " | TRK | ALT! PIT",
        ),
        row(
            "air data back",
            303,
            engaged,
            |f| {
                without_air_data(f);
                f.fault = |_| {};
                press(f, &[AfcsKey::Acknowledge]);
                f.fly(11.0);
            },
            " | HDG | PIT [ALTS]",
        ),
        row("attitude", 303, engaged, without_attitude, "red AP"),
    ]);
}

#[test]
fn the_key_of_a_lost_vertical_mode_ends_its_flashing_without_air_data() {
    for key in [
        AfcsKey::Altitude,
        AfcsKey::VerticalSpeed,
        AfcsKey::Airspeed,
        AfcsKey::Level,
    ] {
        let mut flier = cruise();
        press(&mut flier, &[AfcsKey::Autopilot, key]);
        flier.fly(0.1);
        without_air_data(&mut flier);
        press(&mut flier, &[AfcsKey::Acknowledge]);
        let flashes = |flier: &Flier| {
            flier
                .suite
                .afcs
                .director()
                .is_some_and(|on| on.flashing.lost_vertical.is_some())
        };
        assert!(flashes(&flier), "{key:?}");
        press(&mut flier, &[AfcsKey::Descent]);
        assert!(flashes(&flier), "a key of another mode, dead too: {key:?}");
        press(&mut flier, &[key]);
        flier.fly(0.1);
        assert!(!flashes(&flier), "{key:?}");
        assert_eq!(
            flier.suite.afcs.vertical(),
            Some(Vertical::Pitch),
            "{key:?}"
        );
    }
}

#[test]
fn without_an_attitude_there_is_no_director() {
    check(&[
        row(
            "attitude, acknowledged",
            349,
            engaged,
            |f| {
                without_attitude(f);
                press(f, &[AfcsKey::Disconnect]);
            },
            "AFCS",
        ),
        row(
            "director key without an attitude",
            303,
            engaged,
            |f| {
                without_attitude(f);
                press(f, &[AfcsKey::Acknowledge, AfcsKey::Director]);
            },
            "AFCS",
        ),
        row(
            "autopilot key without air data",
            300,
            cruise,
            |f| {
                without_air_data(f);
                press(f, &[AfcsKey::Autopilot]);
            },
            "",
        ),
        row(
            "before the test of the servos is over",
            294,
            cruise,
            |f| {
                f.suite.afcs = Afcs::of(&f.suite.aircraft);
                f.uptime_s = 2.0;
                f.fly(0.1);
                press(f, &[AfcsKey::Autopilot]);
            },
            "PFT",
        ),
    ]);
}

/// The number of the newest tone of the yaw damper.
fn last_tone(flier: &Flier) -> Option<u32> {
    let sounds = flier.suite.alerts.sounds.iter();
    let tones = sounds.filter(|(_, sound)| *sound == Sound::YawDamper);
    tones.map(|(number, _)| *number).max()
}

#[test]
fn the_yaw_damper_outlives_the_autopilot() {
    use super::super::super::YawDamperStatus;
    let mut flier = cruise();
    flier.suite.aircraft.autopilot.fitted.yaw_damper = true;
    flier.suite.afcs = Afcs::tested(&flier.suite.aircraft);
    press(&mut flier, &[AfcsKey::Autopilot, AfcsKey::Autopilot]);
    assert_eq!(
        YawDamperStatus::from(&flier.suite.afcs.shown()),
        YawDamperStatus::Engaged
    );
    assert_eq!(last_tone(&flier), None);
    press(&mut flier, &[AfcsKey::YawDamper]);
    assert_eq!(
        YawDamperStatus::from(&flier.suite.afcs.shown()),
        YawDamperStatus::Disengaged
    );
    assert!(last_tone(&flier).is_some());
    flier.fly(5.1);
    assert_eq!(
        YawDamperStatus::from(&flier.suite.afcs.shown()),
        YawDamperStatus::Off
    );
    press(&mut flier, &[AfcsKey::YawDamper, AfcsKey::Disconnect]);
    assert!(!flier.suite.afcs.shown().is_yaw_damped);
    press(&mut flier, &[AfcsKey::YawDamper]);
    assert_eq!(
        YawDamperStatus::from(&flier.suite.afcs.shown()),
        YawDamperStatus::Engaged
    );
    let before = last_tone(&flier);
    without_servos(&mut flier);
    assert_eq!(
        flier
            .suite
            .afcs
            .shown()
            .yaw_undamped
            .map(|how| how.by_itself),
        Some(true)
    );
    assert!(last_tone(&flier) > before, "a failed damper is heard too");
}
