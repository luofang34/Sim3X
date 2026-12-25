//! The words for how far the receiver of the satellites has come.

use super::*;
use crate::sensed::Satellite;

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
            signal: 0.7,
            used: prn <= moment.used,
            ..Satellite::default()
        });
        let gps = moment.corrected.map(|augmented| GpsFix {
            at: FIELD,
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
