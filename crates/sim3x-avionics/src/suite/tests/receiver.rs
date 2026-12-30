//! The words for how far the receiver of the satellites has come.

use super::*;
use crate::sensed::{Reception, Satellite};

/// What the receiver has at one moment, and the words of the guide for it.
struct Moment {
    heard: u8,
    used: u8,
    corrected: Option<bool>,
    words: &'static str,
}

const fn moment(heard: u8, used: u8, corrected: Option<bool>, words: &'static str) -> Moment {
    Moment {
        heard,
        used,
        corrected,
        words,
    }
}

/// Three satellites give a place, a fourth the height as well.
#[test]
fn the_receiver_says_how_far_it_has_come_in_the_words_of_the_guide() {
    let mut suite = Suite::new(c172s("N12345"));
    for moment in [
        moment(0, 0, None, "Autolocate"),
        moment(3, 0, None, "Acquiring Satellites"),
        moment(3, 3, Some(false), "2D GPS Location"),
        moment(4, 3, Some(true), "2D Differential"),
        moment(4, 4, Some(false), "3D GPS Location"),
        moment(5, 5, Some(true), "3D Differential"),
        moment(0, 0, None, "Lost Satellite Reception"),
    ] {
        let satellites = (1..=moment.heard).map(|prn| Satellite {
            prn,
            elevation_deg: 40.0,
            signal_db_hz: Some(35.0),
            reception: if prn <= moment.used {
                Reception::Used
            } else {
                Reception::Collecting
            },
            ..Satellite::default()
        });
        let gps = moment.corrected.map(|augmented| GpsFix {
            at: FIELD,
            altitude_ft: Some(3_000.0),
            accuracy_ft: 30.0,
            augmented,
            ..GpsFix::default()
        });
        let sensed = Sensed {
            satellites: satellites.collect(),
            gps,
            ..Sensed::default()
        };
        suite.step(sensed, STEP_S, &EmptyNavDb);
        assert_eq!(suite.receiver.state.text(), moment.words);
    }
}

/// What a host says beside three satellites is not what a receiver could have found. One that sends
/// corrections is no fourth.
#[test]
fn three_satellites_give_no_altitude_whatever_the_host_says() {
    for (used, senders, high) in [(0, 0, true), (3, 0, false), (3, 1, false), (4, 0, true)] {
        let mut flier = Flier::at(270.0, 20.0, 90.0);
        flier.fly(1.0);
        let mut sensed = flier.suite.sensed.clone();
        let seen = |prn| Satellite {
            prn,
            signal_db_hz: Some(35.0),
            reception: Reception::Used,
            ..Satellite::default()
        };
        sensed.satellites = (1..=used).chain(46..46 + senders).map(seen).collect();
        flier.suite.step(sensed, STEP_S, &flier.world);
        let fix = flier.suite.sensed.gps.unwrap();
        let known = [fix.altitude_ft.is_some(), fix.vertical_fpm.is_some()];
        assert_eq!(known, [high; 2], "{used} satellites");
        let above = flier.suite.flight.above_ground_ft;
        assert_eq!(above.is_some(), high, "{used} satellites");
    }
}
