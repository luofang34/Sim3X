//! What an installer sets up.

/// The most speed references that it is given.
pub const REFERENCES: usize = 8;

/// The airspeeds at which the coloured strip changes, knots.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Speeds {
    /// Stall with full flaps: red ends and white begins.
    pub stall_flaps_kt: f64,
    /// Stall without flaps: green begins.
    pub stall_clean_kt: f64,
    /// Full flaps may be out below this: white ends.
    pub full_flaps_kt: f64,
    /// Greatest speed in rough air: green ends and yellow begins.
    pub rough_air_kt: f64,
    /// Never exceed.
    pub never_exceed_kt: f64,
}

/// A speed that is flagged beside the scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reference {
    /// The letter on the flag.
    pub letter: char,
    /// The speed, knots.
    pub kt: f64,
}

/// When the state of the battery is shown (sec. 2.1.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BatteryShown {
    /// While the unit lives on it or its key is pressed. That an installer leaves it at this is
    /// assumed.
    #[default]
    OnBattery,
    /// At all times.
    Always,
}

/// How long things take.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limits {
    /// The time it lies level until it has an attitude, seconds. Together with the next one it is
    /// within the minute of sec. 1.3; how that is shared out is assumed.
    pub levels_in_s: f64,
    /// The time from there until the attitude is as good as it gets, seconds.
    pub settles_in_s: f64,
    /// The steepest bank and pitch in which it finds its level, degrees (assumed).
    pub level_deg: [f64; 2],
    /// The key is held for so long to put it out, seconds (sec. 1.1, table 1-1).
    pub off_after_s: f64,
    /// A full battery lasts so long, seconds: up to four hours (sec. 1).
    pub lasts_s: f64,
    /// An empty one is full again after so long, seconds (assumed).
    pub charges_in_s: f64,
    /// On the battery it says after so long how much time is left, seconds (sec. 2.1.7).
    pub estimates_after_s: f64,
    /// Its charge is low from here down (sec. 1.6.1). That this is where its sign turns red is
    /// assumed.
    pub low_charge: f64,
    /// The knob is held in for so long to take over the present value, seconds (sec. 2.1.3 and
    /// 2.1.5; how long is assumed).
    pub syncs_after_s: f64,
    /// What flashes is there for so long and away for as long, seconds (assumed).
    pub flash_s: f64,
    /// A value that the display has just set is marked for so long, seconds, as the display marks
    /// one that comes from here.
    pub marks_for_s: f64,
}

impl Default for Limits {
    fn default() -> Self {
        const HOUR_S: f64 = 3_600.0;
        Self {
            levels_in_s: 30.0,
            settles_in_s: 10.0,
            level_deg: [10.0, 5.0],
            off_after_s: 5.0,
            lasts_s: 4.0 * HOUR_S,
            charges_in_s: 4.0 * HOUR_S,
            estimates_after_s: 60.0,
            low_charge: 0.2,
            syncs_after_s: 1.0,
            flash_s: 0.5,
            marks_for_s: 2.0,
        }
    }
}

/// How it is set up in an aircraft.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Setup {
    /// The speeds of the aircraft. Without them the strip has no colours.
    pub speeds: Option<Speeds>,
    /// The speed references, in any order.
    pub references: [Option<Reference>; REFERENCES],
    /// A line brings the ground speed and the track from the navigator.
    pub hears_navigator: bool,
    /// The installer has disabled the HSI page (sec. 1.5.1 and 2.2).
    pub hsi_disabled: bool,
    /// When the state of the battery is shown.
    pub battery_shown: BatteryShown,
    /// How long things take.
    pub limits: Limits,
}
