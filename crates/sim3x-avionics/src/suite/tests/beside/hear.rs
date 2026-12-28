//! What units of their own tell of themselves, and what of it stands on the display.

use sim3x_lines::{
    Code, ComChannel, ComSpacing, ComState, FlightId, NavChannel, NavState, Radio, RadioState,
    Seconds, TransponderMode as Mode, TransponderState, Volume,
};

use super::*;
use crate::suite::radios::TransponderMode;

/// What a radio says that somebody has tuned at its own knobs.
fn tuned() -> RadioState {
    let com = |khz| ComChannel::new(khz).unwrap();
    let nav = |khz| NavChannel::new(khz).unwrap();
    RadioState {
        com: ComState {
            active: com(132_800),
            standby: com(121_500),
            spacing: ComSpacing::Wide,
            volume: Volume::new(0.25).unwrap(),
            squelch_open: true,
            monitoring: true,
            receiving: false,
            sending: false,
            pilot_key: None,
            copilot_key: None,
            fault: None,
        },
        nav: NavState {
            active: nav(112_900),
            standby: nav(109_100),
            volume: Volume::new(0.5).unwrap(),
            ident_audible: false,
            monitoring: false,
            signal: None,
            fault: None,
        },
    }
}

#[test]
fn a_radio_that_is_heard_brings_its_own_tuner_up_to_date_and_no_other() {
    for (radio, own, other) in [(Radio::First, 0, 1), (Radio::Second, 1, 0)] {
        let mut suite = Flier::touring().suite;
        let before = suite.radios.clone();
        suite.radios.view().hear_radio(radio, &tuned());
        let (com, nav) = (&suite.radios.com[own], &suite.radios.nav[own]);
        assert_eq!([com.active_khz, com.standby_khz], [132_800, 121_500]);
        assert_eq!([nav.active_khz, nav.standby_khz], [112_900, 109_100]);
        assert_eq!([com.volume, nav.volume], [0.25, 0.5]);
        assert!(com.squelch_open && com.monitoring);
        assert_eq!(com.recent_khz, before.com[own].recent_khz);
        assert_eq!(suite.radios.com[other], before.com[other]);
        assert_eq!(suite.radios.nav[other], before.nav[other]);
        assert_eq!(suite.radios.transponder, before.transponder);
    }
}

#[test]
fn a_transponder_that_is_heard_keeps_the_time_of_its_signs_itself() {
    let mut suite = Flier::touring().suite;
    let mut state = TransponderState {
        code: Code::new(DIALLED).unwrap(),
        mode: Mode::On,
        replied: true,
        ident_left: Seconds::new(7.5).unwrap(),
        fault: None,
        broadcast_failed: false,
        flight_id: FlightId::new("TEST12").unwrap(),
        broadcasts: false,
    };
    suite.radios.view().hear_transponder(&state);
    let heard = suite.radios.transponder.clone();
    assert_eq!((heard.code, heard.mode), (DIALLED, TransponderMode::On));
    assert_eq!(heard.flight_id, "TEST12");
    assert!(heard.replied() && !heard.broadcasts);
    assert_eq!(heard.ident_s, 7.5);
    state.replied = false;
    suite.radios.view().hear_transponder(&state);
    assert!(!suite.radios.transponder.replied(), "at once");
}
