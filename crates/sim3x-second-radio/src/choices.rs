//! What the crew chooses for the unit as a whole.

use serde::{Deserialize, Serialize};
use sim3x_lines::Miles;

/// What distances are given in (190-02766-02, "Customize Unit Settings"). Angles stay magnetic:
/// for true ones the unit would have to know the variation, and nobody tells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DistanceUnit {
    /// Nautical miles. That they are so until it is changed is assumed.
    #[default]
    Nautical,
    /// Statute miles.
    Statute,
    /// Kilometres.
    Metric,
}

impl DistanceUnit {
    const ALL: [Self; 3] = [Self::Nautical, Self::Statute, Self::Metric];

    /// Its name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Nautical => "Nautical Miles",
            Self::Statute => "Statute Miles",
            Self::Metric => "Kilometers",
        }
    }

    /// Its sign behind a number.
    pub const fn sign(self) -> &'static str {
        match self {
            Self::Nautical => "NM",
            Self::Statute => "sm",
            Self::Metric => "km",
        }
    }

    /// `miles` in it.
    pub(crate) const fn of(self, miles: Miles) -> Distance {
        let metres = 1_852.0;
        let number = match self {
            Self::Nautical => miles.get(),
            Self::Statute => miles.get() * metres / 1_609.344,
            Self::Metric => miles.get() * metres / 1_000.0,
        };
        Distance { number, unit: self }
    }
}

/// A distance as it stands on the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Distance {
    /// The number.
    pub number: f64,
    /// What it is in.
    pub unit: DistanceUnit,
}

/// What a soft key does while no page and no function needs it (190-02766-02, "Assign Soft Key
/// Shortcuts").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Shortcut {
    /// Opens the search for the radio in use.
    #[default]
    Find,
    /// Opens the volume for navigation.
    NavVolume,
    /// Is a talk key.
    Talk,
    /// Nothing, and has no name.
    Blank,
}

impl Shortcut {
    /// Those that can be chosen. The intercom has one as well, on a unit that has one.
    const ALL: [Self; 4] = [Self::Find, Self::NavVolume, Self::Talk, Self::Blank];

    /// Its name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Find => "Find",
            Self::NavVolume => "NAV VOL",
            Self::Talk => "PTT",
            Self::Blank => "Blank",
        }
    }
}

/// How much lighter the screen is than the light in the cockpit asks for, percent. How far it
/// can be moved is assumed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(from = "i32")]
pub struct LightOffset(i8);

impl LightOffset {
    const MOST: i32 = 50;

    /// So many percent, or the nearest end.
    pub fn new(percent: i32) -> Self {
        let within = percent.clamp(-Self::MOST, Self::MOST);
        Self(i8::try_from(within).unwrap_or(0))
    }

    /// The number.
    pub const fn get(self) -> i8 {
        self.0
    }
}

impl From<i32> for LightOffset {
    fn from(percent: i32) -> Self {
        Self::new(percent)
    }
}

/// All of it. It is kept without power; the guide says so of the light alone, so of the others
/// it is assumed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choices {
    /// What distances are given in.
    pub distance: DistanceUnit,
    /// What the two soft keys do, the upper first.
    pub soft_keys: [Shortcut; 2],
    /// How light the screen is.
    pub light: LightOffset,
}

impl Default for Choices {
    fn default() -> Self {
        Self {
            distance: DistanceUnit::default(),
            soft_keys: [Shortcut::Find, Shortcut::NavVolume],
            light: LightOffset::default(),
        }
    }
}

/// `value` after `clicks` of the knob through `all`. That it stops at both ends is assumed, as
/// on every page.
fn moved<T: Copy + PartialEq>(value: T, all: &[T], clicks: i32) -> T {
    let at = all.iter().position(|one| *one == value).unwrap_or(0);
    let to = crate::place::moved(at, clicks, all.len());
    all.get(to).copied().unwrap_or(value)
}

impl Choices {
    pub(crate) fn turn_distance(&mut self, clicks: i32) {
        self.distance = moved(self.distance, &DistanceUnit::ALL, clicks);
    }

    /// Turns what the soft key does that is the upper one or not.
    pub(crate) fn turn_key(&mut self, is_upper: bool, clicks: i32) {
        let [upper, lower] = &mut self.soft_keys;
        let key = if is_upper { upper } else { lower };
        *key = moved(*key, &Shortcut::ALL, clicks);
    }

    pub(crate) fn turn_light(&mut self, clicks: i32) {
        self.light = LightOffset::new(i32::from(self.light.get()).saturating_add(clicks));
    }
}
