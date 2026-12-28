//! The minimums: when the aircraft has descended to them, and when that is called.

use serde::{Deserialize, Serialize};

use super::{Alerts, Sound};

/// They are near from this far above them on the way down, feet.
const NEAR_FT: f64 = 100.0;
/// They are left again this far above them on the way up, feet.
const LEFT_FT: f64 = 50.0;
/// They are called anew after the aircraft has been this far above them, feet.
const AWAY_FT: f64 = 150.0;

/// Where the aircraft is about the minimums, which sets the colour of their bug.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MinimumsStage {
    /// Well above them, on the way up, or below them without having descended to them.
    #[default]
    Away,
    /// Close above them.
    Near,
    /// Descended to them, and not yet left again.
    Reached,
}

/// The descent to the minimums, as far as it was seen.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub(super) struct Descent {
    /// The minimums it is to.
    to_ft: Option<f64>,
    /// The aircraft was above them when it was last seen. Below them there is no descent to
    /// them any more.
    from_above: bool,
    /// They were called, and are not again until the aircraft has climbed away.
    called: bool,
}

impl Alerts {
    pub(in crate::suite) fn watch_minimums(
        &mut self,
        altitude_ft: Option<f64>,
        minimums_ft: Option<f64>,
        descending: bool,
        sounds: bool,
    ) {
        if self.descent.to_ft != minimums_ft {
            self.minimums = MinimumsStage::Away;
            self.descent = Descent {
                to_ft: minimums_ft,
                ..Descent::default()
            };
        }
        let Some((altitude, minimums)) = altitude_ft.zip(minimums_ft) else {
            // Where it goes meanwhile is not seen.
            self.descent.from_above = false;
            return;
        };
        let above = altitude - minimums;
        let descended = self.descent.from_above && above <= 0.0;
        self.minimums = match self.minimums {
            _ if above >= AWAY_FT => MinimumsStage::Away,
            MinimumsStage::Reached if above < LEFT_FT => MinimumsStage::Reached,
            _ if descended => MinimumsStage::Reached,
            _ if above <= 0.0 => MinimumsStage::Away,
            MinimumsStage::Away if !descending || above > NEAR_FT => MinimumsStage::Away,
            _ => MinimumsStage::Near,
        };
        self.descent.from_above = above > 0.0;
        match self.minimums {
            MinimumsStage::Away if above >= AWAY_FT => self.descent.called = false,
            MinimumsStage::Reached if !self.descent.called => {
                self.descent.called = true;
                if sounds {
                    self.play(Sound::Minimums);
                }
            }
            _ => {}
        }
    }
}
