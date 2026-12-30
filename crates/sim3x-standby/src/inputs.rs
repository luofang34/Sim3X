//! What reaches the unit.

use crate::{Nav, Wind};

/// How the aircraft lies and turns.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Attitude {
    /// Pitch, degrees, nose up positive.
    pub pitch_deg: f64,
    /// Bank, degrees, right wing down positive.
    pub roll_deg: f64,
    /// The change of heading, degrees a second, to the right positive.
    pub turn_rate_dps: f64,
    /// The acceleration to the right, in g.
    pub lateral_g: f64,
}

/// A magnetic heading.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Heading {
    /// It, degrees.
    pub deg: f64,
    /// It may be out of its limits.
    pub is_doubtful: bool,
}

/// What it makes of the pressures at its ports.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Air {
    /// Indicated airspeed, knots.
    pub ias_kt: f64,
    /// Pressure altitude, feet.
    pub pressure_alt_ft: f64,
    /// Vertical speed, feet a minute.
    pub vertical_fpm: f64,
}

/// The motion over the ground, as the navigator has it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ground {
    /// Speed, knots.
    pub speed_kt: f64,
    /// Magnetic track, degrees.
    pub track_deg: f64,
}

/// Everything that it is subject to in one step.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Inputs {
    /// The bus feeds it.
    pub is_fed: bool,
    /// It is dead for another reason than its supply.
    pub is_broken: bool,
    /// Its key is held.
    pub power_is_down: bool,
    /// Its knob is held in.
    pub knob_is_down: bool,
    /// What its gyroscopes and accelerometers measure, however well it knows its level: nothing
    /// if they have failed.
    pub attitude: Option<Attitude>,
    /// What its magnetometer measures.
    pub heading: Option<Heading>,
    /// What it measures of the air.
    pub air: Option<Air>,
    /// The line from the navigator is alive, whether that knows where it is or not.
    pub hears_navigator: bool,
    /// What the navigator tells it.
    pub ground: Option<Ground>,
    /// External navigation guidance for the HSI page (sec. 2.2 and 2.3).
    pub nav: Option<Nav>,
    /// Wind vector derived from airspeed and GPS ground velocity (fig. 2-33).
    pub wind: Option<Wind>,
    /// The light that suits its picture where it is, from none at zero to all at one.
    pub cockpit_light: Option<f64>,
}
