//! The light of the screen.

use crate::radio::SecondRadio;

/// The least there is, so that the screen can still be read. The guide says only that there is
/// such a limit (190-02766-02, "Adjust Display Brightness"), so the number is assumed.
const LEAST: f64 = 0.05;

impl SecondRadio {
    /// How light the screen is, as a share of the full light: what suits the light in the
    /// cockpit, moved by what the crew has chosen. There is none while the screen is dark, and
    /// none when nobody tells how light it is there.
    pub fn light(&self) -> Option<f64> {
        let is_on = self.is_working() || self.start_picture().is_some();
        let by_sensor = self.inputs.cockpit_light.filter(|_| is_on)?;
        let offset = f64::from(self.memory.choices.light.get()) / 100.0;
        let light = by_sensor + offset;
        light.is_finite().then(|| light.clamp(LEAST, 1.0))
    }
}
