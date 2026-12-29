//! The lamps of the mode controller, one beside each key that has a mode or a switch.

use super::{Afcs, AfcsKey, Flashing, Lateral, Vertical};
use crate::suite::Suite;
use crate::suite::lamps::{Lamps, dimmed_by, flashes};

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

impl Afcs {
    /// Whether the light beside `key` is on: its mode flies or is armed, or what it switches is
    /// on. That of a mode which lost what it followed flashes (190-02472-00, "AFCS System
    /// Alerts").
    #[must_use]
    pub fn lights(&self, key: AfcsKey) -> bool {
        self.lost_for_s(key)
            .map_or_else(|| self.works(key), flashes)
    }

    /// How long the mode of `key` still flashes because it lost its data, seconds.
    fn lost_for_s(&self, key: AfcsKey) -> Option<f64> {
        let Flashing {
            lost_lateral,
            lost_vertical,
            ..
        } = self.flashing;
        let lateral = lost_lateral.map(|(mode, left_s)| (mode.key(), left_s));
        let vertical = lost_vertical.map(|(mode, left_s)| (mode.key(), left_s));
        let mut lost = [lateral, vertical].into_iter().flatten();
        let of_key = lost.find(|(lost, _)| *lost == Some(key));
        of_key.map(|(_, left_s)| left_s)
    }

    /// Whether what `key` selects is on. Every mode needs the director.
    fn works(&self, key: AfcsKey) -> bool {
        match key {
            AfcsKey::Autopilot => self.engaged,
            AfcsKey::YawDamper => self.yaw_damper,
            _ if !self.director => false,
            AfcsKey::Director => true,
            AfcsKey::Level => self.lateral == Lateral::Level,
            AfcsKey::Heading => self.lateral == Lateral::Heading,
            AfcsKey::Track => self.lateral == Lateral::Track,
            AfcsKey::Nav => !self.has_approach_path() && self.has_course(),
            AfcsKey::Approach => self.has_approach_path(),
            AfcsKey::Altitude => self.vertical == Vertical::Altitude,
            AfcsKey::VerticalSpeed => self.vertical == Vertical::VerticalSpeed,
            AfcsKey::Airspeed => matches!(self.vertical, Vertical::Airspeed | Vertical::Glide),
            AfcsKey::VerticalNav => self.has_vertical(&[Vertical::Profile]),
            AfcsKey::TakeoffGoAround => {
                matches!(self.lateral, Lateral::Takeoff | Lateral::GoAround)
            }
            AfcsKey::Wheel(_)
            | AfcsKey::Bank(_)
            | AfcsKey::Disconnect
            | AfcsKey::Protection
            | AfcsKey::Acknowledge => false,
        }
    }

    /// Whether a course is flown or armed.
    fn has_course(&self) -> bool {
        let is_course = |mode: Lateral| {
            matches!(
                mode,
                Lateral::Gps | Lateral::Vor | Lateral::Localizer | Lateral::BackCourse
            )
        };
        is_course(self.lateral) || self.lateral_armed.is_some_and(is_course)
    }

    /// Whether the path of an approach is flown or armed.
    fn has_approach_path(&self) -> bool {
        self.has_vertical(&[Vertical::Glidepath, Vertical::Glideslope])
    }

    /// Whether one of these vertical modes is flown or armed.
    fn has_vertical(&self, modes: &[Vertical]) -> bool {
        modes.contains(&self.vertical) || self.vertical_armed().any(|armed| modes.contains(&armed))
    }
}

impl Suite {
    /// How the lamps of the mode controller are lit while the controller has power, dimmed by
    /// its own photocell (190-01115-01, section 24.10.4).
    #[must_use]
    pub fn mode_lamps(&self) -> ModeLamps {
        let lights = |key| self.afcs.lights(key);
        Lamps::new(MODE_LAMPS, lights, dimmed_by(self.sensed.cockpit_lux))
    }
}
