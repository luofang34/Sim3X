//! What the display tells the navigator of the air.

use sim3x_avionics::Suite;
use sim3x_avionics::suite::flight::total_c;
use sim3x_navigator::Air;

use crate::Stack;

impl Stack {
    /// What `suite` tells the navigator of the air. Nothing without the unit.
    #[must_use]
    pub fn air(&self, suite: &Suite) -> Air {
        if self.navigator().is_none() {
            return Air::NONE;
        }
        let static_c = suite.sensed.air.and_then(|air| air.oat_c);
        let total_c =
            static_c.and_then(|static_c| Some(total_c(static_c, suite.flight.mach(static_c)?)));
        Air {
            static_c,
            total_c,
            true_kt: suite.flight.telling_tas_kt(),
            indicated_kt: suite.sensed.air.map(|air| air.ias_kt),
            altitude_ft: suite.flight.altitude_ft,
            setting_inhg: Some(suite.selections.baro_inhg),
        }
    }
}
