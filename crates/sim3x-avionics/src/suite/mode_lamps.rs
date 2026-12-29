//! The lamps of the mode controller, one beside each key that has a mode or a switch.

use super::Suite;
use super::afcs::{Afcs, AfcsKey, Flashing, Lateral, Vertical};
use super::lamps::{Lamps, dimmed_by, flashes};

/// The keys of the mode controller that have a lamp beside them.
pub const MODE_LAMPS: [AfcsKey; 12] = [
    AfcsKey::Autopilot,
    AfcsKey::Director,
    AfcsKey::Level,
    AfcsKey::Heading,
    AfcsKey::Track,
    AfcsKey::Nav,
    AfcsKey::Approach,
    AfcsKey::Altitude,
    AfcsKey::VerticalSpeed,
    AfcsKey::VerticalNav,
    AfcsKey::Airspeed,
    AfcsKey::YawDamper,
];

/// How the lamps of the mode controller are lit, each named by the key it is beside.
pub type ModeLamps = Lamps<AfcsKey, { MODE_LAMPS.len() }>;

/// Whether the light beside `key` is on: its mode flies or is armed, or what it switches is on.
/// That of a mode which lost what it followed flashes (190-02472-00, "AFCS System Alerts").
#[must_use]
pub fn is_lit(afcs: &Afcs, key: AfcsKey) -> bool {
    lost_for_s(afcs, key).map_or_else(|| works(afcs, key), flashes)
}

/// How long the mode of `key` still flashes because it lost its data, seconds.
fn lost_for_s(afcs: &Afcs, key: AfcsKey) -> Option<f64> {
    let Flashing {
        lost_lateral,
        lost_vertical,
        ..
    } = afcs.flashing;
    let lateral = lost_lateral.map(|(mode, left_s)| (mode.key(), left_s));
    let vertical = lost_vertical.map(|(mode, left_s)| (mode.key(), left_s));
    let mut lost = [lateral, vertical].into_iter().flatten();
    let of_key = lost.find(|(lost, _)| *lost == Some(key));
    of_key.map(|(_, left_s)| left_s)
}

/// Whether what `key` selects is on. Every mode needs the director.
fn works(afcs: &Afcs, key: AfcsKey) -> bool {
    match key {
        AfcsKey::Autopilot => afcs.engaged,
        AfcsKey::YawDamper => afcs.yaw_damper,
        _ if !afcs.director => false,
        AfcsKey::Director => true,
        AfcsKey::Level => afcs.lateral == Lateral::Level,
        AfcsKey::Heading => afcs.lateral == Lateral::Heading,
        AfcsKey::Track => afcs.lateral == Lateral::Track,
        AfcsKey::Nav => !has_approach_path(afcs) && has_course(afcs),
        AfcsKey::Approach => has_approach_path(afcs),
        AfcsKey::Altitude => afcs.vertical == Vertical::Altitude,
        AfcsKey::VerticalSpeed => afcs.vertical == Vertical::VerticalSpeed,
        AfcsKey::Airspeed => matches!(afcs.vertical, Vertical::Airspeed | Vertical::Glide),
        AfcsKey::VerticalNav => has_vertical(afcs, &[Vertical::Profile]),
        AfcsKey::TakeoffGoAround => {
            matches!(afcs.lateral, Lateral::Takeoff | Lateral::GoAround)
        }
        AfcsKey::Wheel(_)
        | AfcsKey::Bank(_)
        | AfcsKey::Disconnect
        | AfcsKey::Protection
        | AfcsKey::Acknowledge => false,
    }
}

/// Whether a course is flown or armed.
fn has_course(afcs: &Afcs) -> bool {
    afcs.lateral.navigates() || afcs.lateral_armed.is_some_and(Lateral::navigates)
}

/// Whether the path of an approach is flown or armed.
fn has_approach_path(afcs: &Afcs) -> bool {
    has_vertical(afcs, &[Vertical::Glidepath, Vertical::Glideslope])
}

/// Whether one of these vertical modes is flown or armed.
fn has_vertical(afcs: &Afcs, modes: &[Vertical]) -> bool {
    modes.contains(&afcs.vertical) || afcs.vertical_armed().any(|armed| modes.contains(&armed))
}

impl Suite {
    /// How the lamps of the mode controller are lit while the controller has power, dimmed by
    /// its own photocell (190-01115-01, section 24.10.4).
    #[must_use]
    pub fn mode_lamps(&self) -> ModeLamps {
        let lights = |key| is_lit(&self.afcs, key);
        Lamps::new(MODE_LAMPS, lights, dimmed_by(self.sensed.cockpit_lux))
    }
}
