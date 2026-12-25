//! The health of the sensors, and the crew alerts it causes.

mod display;
mod engine;
mod heading;

use alloc::borrow::ToOwned;
use alloc::string::String;
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

use crate::aircraft::EngineLimits;
use crate::earth::wrap_180;
use crate::sensed::{Sensed, Standby};

use super::alerts::AlertLevel;

pub use display::DisplayPower;
use heading::DisturbedHeading;

/// Whether the standby instrument stands in for a primary sensor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Reversion {
    /// The primary sensor works.
    #[default]
    Primary,
    /// The standby stands in.
    Standby,
    /// Neither works.
    Failed,
}

/// What the attitude and heading reference works with besides its own sensors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AhrsInput {
    /// The satellite receiver's velocity.
    Gps,
    /// Airspeed.
    AirData,
    /// The magnetometer's field.
    Magnetometer,
}

/// The health of the sensors.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Status {
    /// Air data.
    pub air: Reversion,
    /// Attitude and heading.
    pub attitude: Reversion,
    /// Quantities the primary sensors and the standby disagree about.
    pub miscompares: Vec<String>,
    /// Quantities that cannot be compared, because one of the two does not give them.
    pub uncompared: Vec<String>,
    /// The primary attitude reference is finding its level.
    pub aligning: bool,
    /// What the attitude reference does not receive.
    pub lacking: Vec<AhrsInput>,
    /// The display itself.
    pub display: DisplayPower,
    /// What the unit remembers cannot be saved.
    pub memory_full: bool,
    disturbed: DisturbedHeading,
    /// A standby instrument is fitted: it has been heard since the power came on.
    has_standby: bool,
    /// A probe for the angle of attack is fitted: it has been heard since the power came on.
    has_incidence: bool,
}

fn choose<T>(primary: &mut Option<T>, standby: Option<T>) -> Reversion {
    if primary.is_some() {
        return Reversion::Primary;
    }
    *primary = standby;
    if primary.is_some() {
        Reversion::Standby
    } else {
        Reversion::Failed
    }
}

impl Status {
    /// Lets the standby stand in for what the primary sensors do not give, and compares
    /// the two where both do.
    pub(super) fn stand_in(&mut self, sensed: &mut Sensed, dt_s: f64) {
        self.aligning = sensed.aligning.is_some();
        self.depend(sensed);
        self.disturbed.step(sensed, dt_s);
        self.has_standby |= sensed.standby.is_some();
        self.has_incidence |= sensed.air.is_some_and(|air| air.aoa.is_some());
        let standby = sensed.standby.unwrap_or_default();
        self.compare(sensed, &standby);
        self.air = choose(&mut sensed.air, standby.air);
        self.attitude = choose(&mut sensed.attitude, standby.attitude);
    }

    /// The attitude reference corrects its gyroscopes with the satellite receiver, or with
    /// airspeed and the magnetometer together. Without either it has no attitude.
    fn depend(&mut self, sensed: &mut Sensed) {
        self.lacking.clear();
        let Some(attitude) = sensed.attitude else {
            return;
        };
        let inputs = [
            (AhrsInput::Gps, sensed.gps.is_some()),
            (AhrsInput::AirData, sensed.air.is_some()),
            (AhrsInput::Magnetometer, attitude.heading_deg.is_some()),
        ];
        let lacking = inputs.into_iter().filter(|(_, given)| !given);
        self.lacking.extend(lacking.map(|(input, _)| input));
        if self.lacking.contains(&AhrsInput::Gps) && self.lacking.len() > 1 {
            sensed.attitude = None;
        }
    }

    fn compare(&mut self, sensed: &Sensed, standby: &Standby) {
        self.miscompares.clear();
        self.uncompared.clear();
        if !self.has_standby {
            return;
        }
        let (a, b) = (sensed.attitude, standby.attitude);
        let level = a.zip(b).map(|(a, b)| {
            let bank = wrap_180(a.roll_deg - b.roll_deg).abs();
            (a.pitch_deg - b.pitch_deg).abs().max(bank)
        });
        let headings = [a, b].map(|attitude| attitude.and_then(|a| a.heading_deg));
        let [heading, other] = headings;
        let air = sensed.air.zip(standby.air);
        let apart = [
            ("ATT", level, 6.0),
            (
                "HDG",
                heading.zip(other).map(|(a, b)| wrap_180(a - b)),
                10.0,
            ),
            ("IAS", air.map(|(a, b)| a.ias_kt - b.ias_kt), 10.0),
            (
                "ALT",
                air.map(|(a, b)| a.pressure_alt_ft - b.pressure_alt_ft),
                200.0,
            ),
        ];
        for (name, apart, limit) in apart {
            match apart {
                None => self.uncompared.push(name.to_owned()),
                Some(apart) if apart.abs() > limit => self.miscompares.push(name.to_owned()),
                Some(_) => {}
            }
        }
    }

    /// The crew alerts whose causes hold now.
    pub(super) fn causes(
        &self,
        sensed: &Sensed,
        limits: &EngineLimits,
        protected: bool,
    ) -> Vec<(&'static str, AlertLevel)> {
        use AlertLevel::{Advisory, Caution};
        let mut causes = engine::causes(&sensed.engine, limits);
        // A reference that is still finding its level has not failed: the attitude indicator
        // itself tells how far it is.
        if !self.aligning && self.attitude != Reversion::Primary {
            causes.push(("AHRS FAIL", Caution));
        }
        if self.attitude == Reversion::Standby {
            causes.push(("AHRS REVERT", Caution));
        }
        if self.air != Reversion::Primary {
            causes.push(("ADC FAIL", Caution));
        }
        if self.air == Reversion::Standby {
            causes.push(("ADC REVERT", Caution));
        }
        if engine::is_silent(&sensed.engine) {
            causes.push(("EIS FAIL", Caution));
        }
        // The standby measures no angle of attack: it goes with the air data of the primary.
        if self.has_incidence && sensed.air.and_then(|air| air.aoa).is_none() {
            causes.push(("AOA FAIL", Caution));
        }
        if !protected {
            causes.push(("ESP OFF", Advisory));
        }
        causes
    }
}
