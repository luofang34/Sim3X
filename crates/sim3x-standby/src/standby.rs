//! The unit.

use avionics_base::laws::altitude;
use avionics_base::readings::{AltimeterSetting, Feet, PressureUnit};
use serde::{Deserialize, Serialize};
use sim3x_units::Key;

use crate::alignment::Alignment;
use crate::battery::Battery;
use crate::trend::Trend;
use crate::view::{AirView, Horizon, View};
use crate::{BatteryShown, Inputs, Setup};

/// The setting of the standard atmosphere, hundredths of an inch of mercury.
const STANDARD: u16 = 2_992;

/// What it keeps while it is off.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Memory {
    /// What its altimeter is set to.
    pub setting: AltimeterSetting,
    /// The charge of its battery, from empty at zero to full at one.
    pub charge: f64,
}

impl Default for Memory {
    /// The standard atmosphere, and a full battery.
    fn default() -> Self {
        Self {
            setting: AltimeterSetting::InchesOfMercury {
                hundredths: STANDARD,
            },
            charge: 1.0,
        }
    }
}

/// The standby display.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StandbyDisplay {
    setup: Setup,
    setting: AltimeterSetting,
    battery: Battery,
    is_on: bool,
    /// Whether the bus fed it last, once anybody has told of that.
    was_fed: Option<bool>,
    key: Key,
    /// The time that its key has been held since it was pressed to put the unit out, seconds.
    held_s: Option<f64>,
    alignment: Alignment,
    trend: Trend,
    shows: Option<View>,
    light: Option<f64>,
}

impl StandbyDisplay {
    /// One that is off, with what it has kept.
    #[must_use]
    pub fn new(setup: Setup, memory: Memory) -> Self {
        Self {
            setup,
            setting: memory.setting,
            battery: Battery::new(memory.charge),
            is_on: false,
            was_fed: None,
            key: Key::default(),
            held_s: None,
            alignment: Alignment::START,
            trend: Trend::default(),
            shows: None,
            light: None,
        }
    }

    /// What it keeps while it is off.
    #[must_use]
    pub const fn memory(&self) -> Memory {
        Memory {
            setting: self.setting,
            charge: self.battery.charge(),
        }
    }

    /// What stands on its screen: nothing while that is dark.
    #[must_use]
    pub const fn view(&self) -> Option<View> {
        self.shows
    }

    /// The light of its picture, from none at zero to all at one, where it was told how light it is
    /// there.
    #[must_use]
    pub const fn light(&self) -> Option<f64> {
        self.light
    }

    /// Its altimeter setting, inches of mercury.
    #[must_use]
    pub fn setting_inhg(&self) -> f64 {
        match self.setting.in_unit(PressureUnit::Inches) {
            AltimeterSetting::InchesOfMercury { hundredths } => f64::from(hundredths) / 100.0,
            _ => f64::from(STANDARD) / 100.0,
        }
    }

    /// Its knob is turned by `clicks`, which sets its altimeter (sec. 2.1.3.1). While it is dark
    /// that does nothing.
    pub fn turn(&mut self, clicks: i32) {
        if self.shows.is_some() {
            let most = i32::from(i8::MAX);
            let clicks = i8::try_from(clicks.clamp(-most, most)).unwrap_or_default();
            self.set(self.setting.turned(clicks, PressureUnit::Inches));
        }
    }

    /// The display sets its altimeter to `inhg` inches of mercury. While it is dark it hears
    /// nothing.
    pub fn hear_setting(&mut self, inhg: f64) {
        if self.shows.is_some() && inhg.is_finite() {
            let asked = AltimeterSetting::InchesOfMercury {
                hundredths: (inhg * 100.0 + 0.5) as u16,
            };
            // A turn by nothing leaves it where the knob could have brought it.
            self.set(asked.turned(0, PressureUnit::Inches));
        }
    }

    fn set(&mut self, setting: AltimeterSetting) {
        self.setting = setting;
        if let Some(shows) = &mut self.shows {
            shows.setting = setting;
        }
    }

    /// Goes on by `step_s` seconds with these `inputs`. A step that is no time, or less, moves no
    /// clock.
    pub fn step(&mut self, inputs: &Inputs, step_s: f64) {
        let step_s = if step_s.is_finite() {
            step_s.max(0.0)
        } else {
            0.0
        };
        self.follow_power(inputs, step_s);
        self.light = inputs.cockpit_light;
        if !self.is_on || inputs.is_broken {
            // When it comes on it begins anew.
            self.alignment = Alignment::START;
            self.trend = Trend::default();
            self.shows = None;
            return;
        }
        let limits = &self.setup.limits;
        let horizon = self.alignment.step(inputs.attitude, step_s, limits);
        self.trend.step(inputs.air.map(|air| air.ias_kt), step_s);
        self.shows = Some(View {
            horizon,
            // It finds the level in which the field lies by the same sensors.
            heading: inputs.heading.filter(|_| horizon != Horizon::Failed),
            air: self.air(inputs),
            ground: inputs.ground.filter(|_| self.setup.hears_navigator),
            setting: self.setting,
            battery: self.battery_shown(inputs),
            speeds: self.setup.speeds,
            references: self.setup.references,
        });
    }

    fn air(&self, inputs: &Inputs) -> Option<AirView> {
        let air = inputs.air?;
        Some(AirView {
            ias_kt: air.ias_kt,
            trend_kt: self.trend.more_kt(),
            altitude_ft: altitude(Feet(air.pressure_alt_ft), self.setting)?.0,
            vertical_fpm: air.vertical_fpm,
        })
    }

    /// On the bus its key calls for it (sec. 2.1.7). For how long that shows it is not said: here as
    /// long as the key is held.
    fn battery_shown(&self, inputs: &Inputs) -> Option<crate::BatteryView> {
        let is_shown = !inputs.is_fed
            || inputs.power_is_down
            || self.setup.battery_shown == BatteryShown::Always;
        is_shown.then(|| self.battery.view(&self.setup.limits))
    }

    /// Whether it is on now. It comes on when the bus does (sec. 1.3), also after its key has put
    /// it out (assumed), and goes on without the bus for as long as its battery has any charge.
    fn follow_power(&mut self, inputs: &Inputs, step_s: f64) {
        let limits = self.setup.limits;
        match self.was_fed.replace(inputs.is_fed) {
            // Nobody has told of it before: it has been as it is for long.
            None if inputs.is_fed => {
                self.is_on = true;
                self.alignment = Alignment::DONE;
            }
            Some(false) if inputs.is_fed => self.is_on = true,
            _ => {}
        }
        let has_power = inputs.is_fed || self.battery.has_charge();
        if self.key.follow(inputs.power_is_down, has_power) {
            // The press that puts it on does not begin to put it out.
            self.held_s = self.is_on.then_some(0.0);
            self.is_on = true;
        } else if !inputs.power_is_down {
            self.held_s = None;
        } else if let Some(held_s) = &mut self.held_s {
            *held_s += step_s;
            if *held_s >= limits.off_after_s {
                self.is_on = false;
                self.held_s = None;
            }
        }
        if inputs.is_fed {
            self.battery.fill(step_s, &limits);
        } else if self.is_on {
            self.battery.drain(step_s, &limits);
            self.is_on = self.battery.has_charge();
        } else {
            self.battery.rest();
        }
    }
}
