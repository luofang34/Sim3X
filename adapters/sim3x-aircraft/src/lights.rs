//! The dimmed lines to the lights of the cockpit, and how light the units become that are wired to
//! one.

use avionics_base::readings::Volts;
use avionics_simulate::Electrics;
use sim3x_avionics::suite::light::{DIMMEST, by_dimmer};

/// A line to lights in the cockpit, behind a dimmer of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightLine {
    /// That to the lights in the radios.
    Radios,
    /// That to the lights in the instruments and the panel.
    Panel,
}

impl LightLine {
    /// Its voltage among the `electrics`. None in an aircraft that tells of no such line.
    fn of(self, electrics: &Electrics) -> Option<Volts> {
        match self {
            Self::Radios => electrics.radio_lights,
            Self::Panel => electrics.panel_lights,
        }
    }
}

/// How a unit is set up to follow a line (190-01115-01 Rev. BA, sec. 31.4.19).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineSetup {
    /// The voltage up to which it gives the least light, and that light as a share of the full one.
    pub least: (Volts, f32),
    /// The voltage from which on it gives the most, and that.
    pub most: (Volts, f32),
    /// Below this voltage the dimmer counts as turned off, and the unit goes by its photocell. With 0
    /// volts it never does, and the unit stays at its least light.
    pub off: Volts,
    /// How far on either side of that voltage nothing changes, so that the light does not flicker
    /// there.
    pub off_band: Volts,
    /// The seconds in which the light goes by about two thirds of the way to where the line asks for.
    pub follows_s: f64,
}

impl LineSetup {
    /// For a line of 14 volts. All that is assumed: the manual gives such defaults for the older
    /// displays (sec. H.4.12.1), except for how fast they follow, and none for these.
    pub const ON_14_VOLTS: Self = Self {
        least: (Volts(3.0), 0.1),
        most: (Volts(12.0), 1.0),
        off: Volts(2.9),
        off_band: Volts(0.15),
        follows_s: 2.0,
    };

    /// For a line of 28 volts: the same at twice the voltage, which is assumed.
    pub const ON_28_VOLTS: Self = Self {
        least: (Volts(6.0), 0.1),
        most: (Volts(24.0), 1.0),
        off: Volts(5.8),
        off_band: Volts(0.3),
        follows_s: 2.0,
    };

    /// The light at `volts` while the dimmer is on. It is never so little that a screen cannot be
    /// read.
    fn light(&self, volts: f64) -> f32 {
        let ((from, least), (to, most)) = (self.least, self.most);
        let share = by_dimmer(Volts(volts - from.0), Volts(to.0 - from.0));
        (least + (most - least) * share).max(DIMMEST)
    }
}

/// The line that a unit is wired to, and how it is set up to follow that.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnLine {
    /// The line.
    pub line: LightLine,
    /// How it follows.
    pub setup: LineSetup,
}

/// Which units of an aircraft are wired to a dimmed line. One that is not goes by its photocell or by
/// the hand of the crew.
///
/// The lamps of the autopilot's panel and of the audio panel have no place here: they go by the
/// photocell even where their unit is wired to a line, which lights the lettering of its keys
/// (190-01115-01 Rev. BA, sec. 24.8.4).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LightWiring {
    /// The displays.
    pub displays: Option<OnLine>,
    /// The navigator beside them.
    pub navigator: Option<OnLine>,
}

impl LightWiring {
    /// No unit is.
    pub const NONE: Self = Self {
        displays: None,
        navigator: None,
    };
}

/// How far the units have followed their lines.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Following {
    displays: Follower,
    navigator: Follower,
}

impl Following {
    /// `dt_s` go by for the units that are `wired` to the lines among the `electrics`.
    pub(crate) fn step(&mut self, wired: &LightWiring, electrics: &Electrics, dt_s: f64) {
        self.displays.step(wired.displays, electrics, dt_s);
        self.navigator.step(wired.navigator, electrics, dt_s);
    }

    /// How light the displays are asked to be, as a share of their full light: none where they are on
    /// no line, and zero while its dimmer is turned off.
    pub(crate) const fn displays(&self) -> Option<f32> {
        self.displays.light
    }

    /// The same for the navigator, but none in both cases.
    pub(crate) fn navigator(&self) -> Option<f64> {
        self.navigator
            .light
            .filter(|light| *light > 0.0)
            .map(f64::from)
    }
}

/// How far one unit has.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Follower {
    /// The voltage that it goes by. None before it knows of any.
    volts: Option<f64>,
    /// The light that its line asks for, zero while the dimmer is turned off.
    light: Option<f32>,
}

impl Follower {
    /// `dt_s` go by for a unit that is `on` a line. One that begins is at once where its line is.
    fn step(&mut self, on: Option<OnLine>, electrics: &Electrics, dt_s: f64) {
        let told = on.and_then(|on| Some((on.setup, on.line.of(electrics)?)));
        let Some((setup, Volts(line))) = told else {
            *self = Self::default();
            return;
        };
        let left = if setup.follows_s > 0.0 {
            (-dt_s / setup.follows_s).exp()
        } else {
            0.0
        };
        let volts = self
            .volts
            .map_or(line, |volts| line + (volts - line) * left);
        let was_on = self.light.is_some_and(|light| light > 0.0);
        let (Volts(off), Volts(band)) = (setup.off, setup.off_band);
        let edge = if was_on { off - band } else { off + band };
        let is_on = off <= 0.0 || volts >= edge;
        *self = Self {
            volts: Some(volts),
            light: Some(if is_on { setup.light(volts) } else { 0.0 }),
        };
    }
}
