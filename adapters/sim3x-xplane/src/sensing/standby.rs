//! The standby instrument: X-Plane's second system.
//!
//! X-Plane has a second attitude reference, and a second altimeter and airspeed indicator with
//! tubes and ports of their own. Each errs and fails by itself, so that a difference from the
//! first is a real one. In its Cessna with a glass cockpit the second altimeter is the standby
//! one on the panel.

use sim3x_avionics::sensed::{AirData, Attitude, Climb, Standby};

use super::{attitude, has_failed, standard_ft};
use crate::datarefs::{
    ADC_2_FAILED, AHRS_2_FAILED, AIRSPEED_2, ALTITUDE_2, ALTITUDE_2_SETTING, HEADING_2, PITCH_2,
    ROLL_2,
};
use crate::record::Record;

/// The altimeter follows a new setting with a lag. For so long after one the altitude is
/// reckoned on, or it would seem to be another, seconds.
const FOLLOWS_S: f64 = 2.0;
/// Settings nearer to each other than this are the same, inches of mercury.
const SAME_INHG: f64 = 0.001;

/// The instrument's memory between two frames.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Instrument {
    climb: Climb,
    /// The setting of its altimeter a frame ago, and for how long the needle still follows it.
    setting: Option<f64>,
    follows_s: f64,
}

impl Instrument {
    /// What it shows in the frame `record` tells of, `dt_s` after the one before. Nothing in an
    /// aircraft for which X-Plane has none.
    pub(super) fn read(&mut self, record: &Record, dt_s: f64) -> Option<Standby> {
        let air = self.air(record, dt_s);
        let attitude = attitude_of(record);
        let baro_inhg = record.number(ALTITUDE_2_SETTING).filter(|inhg| *inhg > 0.0);
        let is_there = air.is_some() || attitude.is_some();
        is_there.then_some(Standby {
            air,
            attitude,
            baro_inhg,
            bugs: None,
        })
    }

    fn air(&mut self, record: &Record, dt_s: f64) -> Option<AirData> {
        let setting = record.number(ALTITUDE_2_SETTING)?;
        // X-Plane says zero for what it does not have.
        let read_ft = record.number(ALTITUDE_2)? + standard_ft(setting)?;
        let ias_kt = record.number(AIRSPEED_2)?.max(0.0);
        let before = self.setting.replace(setting);
        if before.is_some_and(|before| (before - setting).abs() > SAME_INHG) {
            self.follows_s = FOLLOWS_S;
        }
        let follows = self.follows_s > 0.0;
        self.follows_s = (self.follows_s - dt_s).max(0.0);
        let reckoned = follows.then(|| self.climb.reckon(dt_s)).flatten();
        // It hears no satellites, so it measures for half a second first.
        let [pressure_alt_ft, vs_fpm] =
            reckoned.unwrap_or_else(|| [read_ft, self.climb.follow(read_ft, dt_s, None)]);
        (!has_failed(record, ADC_2_FAILED)).then_some(AirData {
            ias_kt,
            pressure_alt_ft,
            vs_fpm,
            oat_c: None,
            aoa: None,
        })
    }
}

fn attitude_of(record: &Record) -> Option<Attitude> {
    let paths = [PITCH_2, ROLL_2, HEADING_2];
    // Exactly level and exactly to the north is what a dataref says that is not there.
    let is_there = paths.iter().any(|path| record.flag(path));
    if !is_there || has_failed(record, AHRS_2_FAILED) {
        return None;
    }
    attitude(record, paths)
}
