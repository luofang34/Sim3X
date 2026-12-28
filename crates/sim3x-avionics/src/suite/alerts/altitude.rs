//! The alerter of the selected altitude: when it calls, and what a display needs to show it.

use core::time::Duration;

use avionics_base::readings::{Feet, Quantity};
use avionics_base::time::Time;
use avionics_systems::selected::{self, Clicks, SelectedAltitude};
use libm::round;
use serde::{Deserialize, Serialize};

/// The altitude alerter. When it calls is the rule of every deck; the tone is of this one.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(from = "Sent", into = "Sent")]
pub struct AltitudeAlerter {
    watched: SelectedAltitude,
    /// The aircraft has been seen since the altitude was selected.
    is_seen: bool,
    /// When it last called, while that is still shown.
    called: Option<Time>,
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
            self.watched = selected_ft.map(at).unwrap_or_default();
        }
        let before = self.watched.stage();
        let altitude = altitude_ft.map(Feet).filter(|ft| Feet::exists(ft.0));
        self.watched.step(self.now, altitude);
        self.is_seen = altitude.is_some() && selected_ft.is_some();
        let calls = self.watched.flashes() && self.watched.stage() != before;
        self.called = if calls { Some(self.now) } else { self.called };
        self.called = self.called.filter(|_| self.watched.flashes());
        calls
    }
}

/// The alerter of the altitude `ft`, just selected.
fn at(ft: i32) -> SelectedAltitude {
    let mut watched = SelectedAltitude::default();
    let by = Clicks {
        clicks: 1,
        each_ft: ft,
    };
    watched.turn(by, [ft, ft], None);
    watched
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

/// The alerter as it is sent. The rule itself has no form to be sent in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Sent {
    selected_ft: Option<i32>,
    stands: Stands,
    called_us: Option<u64>,
    now_us: u64,
}

impl From<AltitudeAlerter> for Sent {
    fn from(alerter: AltitudeAlerter) -> Self {
        let stands = match alerter.watched.stage() {
            _ if !alerter.is_seen => Stands::Unseen,
            selected::Stage::Far => Stands::Far,
            selected::Stage::Approaching => Stands::Approaching,
            selected::Stage::Reached => Stands::Reached,
            selected::Stage::Left => Stands::Left,
        };
        Self {
            selected_ft: alerter.watched.feet(),
            stands,
            called_us: alerter.called.map(Time::micros),
            now_us: alerter.now.micros(),
        }
    }
}

/// Far from the selected altitude, and near it without being there, feet above it.
const FAR_FT: f64 = 5_000.0;
const NEAR_FT: f64 = 500.0;

impl From<Sent> for AltitudeAlerter {
    /// Flies the rule to where it stood, by a way on which it called if it had.
    fn from(sent: Sent) -> Self {
        let called = sent.called_us.map(Time::from_micros);
        let way: &[f64] = match (sent.stands, called) {
            (Stands::Unseen, _) => &[],
            (Stands::Far, _) => &[FAR_FT],
            (Stands::Approaching, None) => &[NEAR_FT],
            (Stands::Approaching, Some(_)) => &[FAR_FT, NEAR_FT],
            (Stands::Reached, None) => &[0.0],
            (Stands::Reached, Some(_)) => &[NEAR_FT, 0.0],
            (Stands::Left, _) => &[0.0, NEAR_FT],
        };
        let selected_ft = sent.selected_ft.map_or(0.0, f64::from);
        let mut watched = sent.selected_ft.map(at).unwrap_or_default();
        for above_ft in way {
            let altitude = Feet(selected_ft + above_ft);
            watched.step(called.unwrap_or_default(), Some(altitude));
        }
        if let (None, Some(above_ft)) = (called, way.last()) {
            // The call on this way is long over.
            let later = Time::START.after(Duration::from_secs(60));
            watched.step(later, Some(Feet(selected_ft + above_ft)));
        }
        Self {
            watched,
            is_seen: sent.selected_ft.is_some() && sent.stands != Stands::Unseen,
            called,
            now: Time::from_micros(sent.now_us),
        }
    }
}
