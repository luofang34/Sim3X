//! The lamps on the units of a panel, for whoever has some to show: a cockpit, a screen or a real
//! panel. Nothing in the avionics depends on them.

use libm::fmod;

use super::settings::DisplaySetup;

/// How the `N` lamps of a unit are lit; `L` names one of them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lamps<L, const N: usize> {
    lit: [(L, bool); N],
    brightness: f32,
}

impl<L: Copy + PartialEq, const N: usize> Lamps<L, N> {
    /// The lamps of a unit on which so much light falls, lux. That light alone dims them, and
    /// they stay bright enough to be seen. They are at their brightest where nobody tells of it.
    pub(super) fn new(all: [L; N], is_lit: impl Fn(L) -> bool, lux: Option<f32>) -> Self {
        Self {
            lit: all.map(|lamp| (lamp, is_lit(lamp))),
            brightness: lux.map_or(1.0, DisplaySetup::by_photocell),
        }
    }

    /// The same lamps on a unit without power.
    #[must_use]
    pub const fn dark(self) -> Self {
        Self {
            brightness: 0.0,
            ..self
        }
    }

    /// The share of its full brightness that `lamp` has, zero to one. One that is dark has none,
    /// nor has one that the unit lacks.
    #[must_use]
    pub fn brightness(&self, lamp: L) -> f32 {
        if self.lit.contains(&(lamp, true)) {
            self.brightness
        } else {
            0.0
        }
    }

    /// Those that give light, in the order of the unit.
    pub fn lit(&self) -> impl Iterator<Item = L> + '_ {
        let lamps = self.lit.iter().filter(|(_, is_lit)| *is_lit);
        let has_light = self.brightness > 0.0;
        lamps.map(|(lamp, _)| *lamp).filter(move |_| has_light)
    }
}

/// Whether something that flashes is lit `at_s` seconds: half a second on, half off.
pub(super) fn flashes(at_s: f64) -> bool {
    fmod(at_s, 1.0) < 0.5
}
