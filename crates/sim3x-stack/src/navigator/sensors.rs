//! What the display tells the navigator of its sensors.

use sim3x_avionics::Suite;
use sim3x_avionics::suite::flight::total_c;
use sim3x_navigator::Sensors;

use crate::Stack;

impl Stack {
    /// What `suite` tells the navigator of its sensors. Nothing without the unit.
    #[must_use]
    pub fn sensors(&self, suite: &Suite) -> Sensors {
        if self.navigator().is_none() {
            return Sensors::NONE;
        }
        let static_c = suite.sensed.air.and_then(|air| air.oat_c);
        let total_c =
            static_c.and_then(|static_c| Some(total_c(static_c, suite.flight.mach(static_c)?)));
        let engine = &suite.sensed.engine;
        let tanks = engine.fuel_left_gal.zip(engine.fuel_right_gal);
        Sensors {
            static_c,
            total_c,
            true_kt: suite.flight.telling_tas_kt(),
            indicated_kt: suite.sensed.air.map(|air| air.ias_kt),
            altitude_ft: suite.flight.altitude_ft,
            setting_inhg: Some(suite.selections.baro_inhg),
            fuel_gal: tanks.map(|(left, right)| left + right),
            flow_gph: engine.fuel_flow_gph,
        }
    }
}
