//! The lamps of the mode controller, one beside each key that has a mode or a switch.

use core::time::Duration;

use super::Suite;
use super::afcs::{AfcsKey, Director, Lateral, Shown, Vertical};
use super::lamps::{Lamps, dimmed_by, flashes};

/// The keys of the mode controller that have a lamp beside them.
pub const MODE_LAMPS: [AfcsKey; 12] = [
    AfcsKey::Autopilot,
    AfcsKey::Director,
    AfcsKey::Level,
    AfcsKey::Heading,
    AfcsKey::Track,
    AfcsKey::Navigation,
    AfcsKey::Approach,
    AfcsKey::Altitude,
    AfcsKey::VerticalSpeed,
    AfcsKey::Descent,
    AfcsKey::Airspeed,
    AfcsKey::YawDamper,
];

/// How long a mode flashes that has lost its data.
const LOST_FOR: Duration = Duration::from_secs(10);

/// How the lamps of the mode controller are lit, each named by the key it is beside.
pub type ModeLamps = Lamps<AfcsKey, { MODE_LAMPS.len() }>;

/// Whether the light beside `key` is on: its mode flies or is armed, or what it switches is on.
/// That of a mode which lost what it followed flashes (190-02472-00, "AFCS System Alerts").
#[must_use]
pub fn is_lit(shown: &Shown, key: AfcsKey) -> bool {
    lost_for_s(shown, key).map_or_else(|| works(shown, key), flashes)
}

/// How long the mode of `key` still flashes because it lost its data, seconds.
fn lost_for_s(shown: &Shown, key: AfcsKey) -> Option<f64> {
    let flashing = shown.director?.flashing;
    let lateral = flashing.lost_lateral;
    let lateral = lateral.filter(|lost| lost.mode.is_chosen_by(key));
    let vertical = flashing.lost_vertical;
    let vertical = vertical.filter(|lost| lost.mode.is_chosen_by(key));
    let since = lateral
        .map(|lost| lost.since)
        .or_else(|| vertical.map(|lost| lost.since));
    since.map(|since| LOST_FOR.saturating_sub(since).as_secs_f64())
}

/// Whether what `key` selects is on. Every mode needs the director.
fn works(shown: &Shown, key: AfcsKey) -> bool {
    match key {
        AfcsKey::Autopilot => shown.is_engaged,
        AfcsKey::YawDamper => shown.is_yaw_damped,
        _ => (shown.director.as_ref()).is_some_and(|director| directs(director, key)),
    }
}

/// Whether what `key` selects of the director is on.
fn directs(director: &Director, key: AfcsKey) -> bool {
    let (lateral, vertical) = (director.lateral, director.vertical);
    match key {
        AfcsKey::Director => true,
        AfcsKey::Level | AfcsKey::Heading | AfcsKey::Track | AfcsKey::TakeoffGoAround => {
            lateral.is_chosen_by(key)
        }
        AfcsKey::Navigation => !has_approach_path(director) && has_course(director),
        AfcsKey::Approach => has_approach_path(director),
        AfcsKey::Altitude | AfcsKey::VerticalSpeed | AfcsKey::Airspeed => {
            vertical.is_chosen_by(key)
        }
        AfcsKey::Descent => has_vertical(director, &[Vertical::Descent]),
        AfcsKey::Autopilot
        | AfcsKey::YawDamper
        | AfcsKey::BackCourse
        | AfcsKey::Wheel(_)
        | AfcsKey::Bank(_)
        | AfcsKey::Disconnect
        | AfcsKey::Protection(_)
        | AfcsKey::Acknowledge
        | AfcsKey::Silence => false,
    }
}

/// Whether a course is flown or armed.
fn has_course(director: &Director) -> bool {
    let armed = director.lateral_armed;
    director.lateral.navigates() || armed.is_some_and(Lateral::navigates)
}

/// Whether the path of an approach is flown or armed.
fn has_approach_path(director: &Director) -> bool {
    has_vertical(director, &[Vertical::Glidepath, Vertical::Glideslope])
}

/// Whether one of these vertical modes is flown or armed.
fn has_vertical(director: &Director, modes: &[Vertical]) -> bool {
    let mut armed = director.vertical_armed.modes();
    modes.contains(&director.vertical) || armed.any(|armed| modes.contains(&armed))
}

impl Suite {
    /// How the lamps of the mode controller are lit while the controller has power, dimmed by
    /// its own photocell (190-01115-01, section 24.10.4).
    #[must_use]
    pub fn mode_lamps(&self) -> ModeLamps {
        let shown = self.afcs.shown();
        let lights = |key| is_lit(&shown, key);
        Lamps::new(MODE_LAMPS, lights, dimmed_by(self.sensed.cockpit_lux))
    }
}
