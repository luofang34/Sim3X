//! The alerter of the selected altitude: when it calls, and what a display needs to show it.

use core::time::Duration;

use avionics_base::readings::{Feet, Quantity};
use avionics_base::time::Time;
use avionics_systems::selected::{self, KeptAltitude, SelectedAltitude};
use libm::round;
use serde::{Deserialize, Serialize};

/// The altitude alerter. When it calls is the rule of every deck; the tone is of this one.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(from = "Sent", into = "Sent")]
pub struct AltitudeAlerter {
    watched: SelectedAltitude,
    /// The time that it goes by.
    now: Time,
}

impl AltitudeAlerter {
    /// The selected altitude flashes, as it does after each call.
    #[must_use]
    pub const fn flashes(&self) -> bool {
        self.watched.flashes()
    }

    /// The aircraft has left the altitude it had reached.
    #[must_use]
    pub fn deviated(&self) -> bool {
        self.watched.stage() == selected::Stage::Left
    }

    /// What its last tone told of is still so: the selected altitude is near, was reached just
    /// now, or was left.
    pub(in crate::suite) fn is_told(&self) -> bool {
        use selected::Stage::{Approaching, Left};
        self.flashes() || matches!(self.watched.stage(), Approaching | Left)
    }

    /// Follows the altitude; true when the tone is due.
    pub(super) fn step(
        &mut self,
        altitude_ft: Option<f64>,
        selected_ft: Option<f64>,
        dt_s: f64,
    ) -> bool {
        let elapsed = Duration::try_from_secs_f64(dt_s).unwrap_or_default();
        self.now = self.now.after(elapsed);
        let selected_ft = selected_ft.map(|ft| round(ft) as i32);
        if self.watched.feet() != selected_ft {
            self.watched = SelectedAltitude::from(KeptAltitude {
                feet: selected_ft,
                ..KeptAltitude::default()
            });
        }
        let before = self.watched.stage();
        let altitude = altitude_ft.map(Feet).filter(|ft| Feet::exists(ft.0));
        self.watched.step(self.now, altitude);
        self.watched.flashes() && self.watched.stage() != before
    }
}

/// How the aircraft stands to the selected altitude, as it is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Stands {
    Unseen,
    Far,
    Approaching,
    Reached,
    Left,
}

/// The alerter as it is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Sent {
    selected_ft: Option<i32>,
    stands: Stands,
    called_us: Option<u64>,
    now_us: u64,
}

impl From<AltitudeAlerter> for Sent {
    fn from(alerter: AltitudeAlerter) -> Self {
        let kept = KeptAltitude::from(alerter.watched);
        let stands = match kept.stage {
            None => Stands::Unseen,
            Some(selected::Stage::Far) => Stands::Far,
            Some(selected::Stage::Approaching) => Stands::Approaching,
            Some(selected::Stage::Reached) => Stands::Reached,
            Some(selected::Stage::Left) => Stands::Left,
        };
        Self {
            selected_ft: kept.feet,
            stands,
            called_us: kept.called.map(Time::micros),
            now_us: alerter.now.micros(),
        }
    }
}

impl From<Sent> for AltitudeAlerter {
    fn from(sent: Sent) -> Self {
        let stage = match sent.stands {
            Stands::Unseen => None,
            Stands::Far => Some(selected::Stage::Far),
            Stands::Approaching => Some(selected::Stage::Approaching),
            Stands::Reached => Some(selected::Stage::Reached),
            Stands::Left => Some(selected::Stage::Left),
        };
        let kept = KeptAltitude {
            feet: sent.selected_ft,
            stage,
            called: sent.called_us.map(Time::from_micros),
        };
        Self {
            watched: kept.into(),
            now: Time::from_micros(sent.now_us),
        }
    }
}
