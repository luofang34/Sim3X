//! The unit.

use core::time::Duration;

use avionics_base::laws::altitude;
use avionics_base::readings::{AltimeterSetting, Feet, PressureUnit};
use avionics_base::time::Time;
use serde::{Deserialize, Serialize};
use sim3x_units::{Key, Notices};

use crate::alignment::Alignment;
use crate::battery::Battery;
use crate::bugs::Bugs;
use crate::trend::Trend;
use crate::view::{AirView, Horizon, View};
use crate::{BatteryShown, Inputs, LightLevel, MenuItem, Message, Page, Setup, Window};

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
    pub(crate) setup: Setup,
    pub(crate) setting: AltimeterSetting,
    /// For how much longer that, and the selected heading, are marked as set by the display,
    /// seconds.
    setting_marked_s: f64,
    pub(crate) heading_marked_s: f64,
    battery: Battery,
    is_on: bool,
    /// Whether the bus fed it last, once anybody has told of that.
    was_fed: Option<bool>,
    key: Key,
    /// The time that its key has been held since it was pressed to put the unit out, seconds.
    held_s: Option<f64>,
    pub(crate) knob: Key,
    /// The time that its knob has been held in to be done with a value, seconds.
    pub(crate) knob_held_s: Option<f64>,
    alignment: Alignment,
    trend: Trend,
    pub(crate) bugs: Bugs,
    pub(crate) notices: Notices<Message, 3>,
    pub(crate) page: Page,
    pub(crate) window: Option<Window>,
    pub(crate) level: LightLevel,
    /// What it was told of the light in the cockpit.
    pub(crate) cockpit_light: Option<f64>,
    /// The time since it was made, by which things flash.
    now: Time,
    shows: Option<View>,
}

impl StandbyDisplay {
    /// One that is off, with what it has kept.
    #[must_use]
    pub fn new(setup: Setup, memory: Memory) -> Self {
        Self {
            setup,
            setting: memory.setting,
            setting_marked_s: 0.0,
            heading_marked_s: 0.0,
            battery: Battery::new(memory.charge),
            is_on: false,
            was_fed: None,
            key: Key::default(),
            held_s: None,
            knob: Key::default(),
            knob_held_s: None,
            alignment: Alignment::START,
            trend: Trend::default(),
            bugs: Bugs::default(),
            notices: Notices::of(Message::ALL),
            page: Page::Pfd,
            window: None,
            level: LightLevel::default(),
            cockpit_light: None,
            now: Time::START,
            shows: None,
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

    /// The light of its picture, from none at zero to all at one: what the crew has set, or what
    /// suits the cockpit if it was told how light it is there (sec. 1.4.2).
    #[must_use]
    pub fn light(&self) -> Option<f64> {
        self.level.of(self.cockpit_light)
    }

    /// Its altimeter setting, inches of mercury.
    #[must_use]
    pub fn setting_inhg(&self) -> f64 {
        match self.setting.in_unit(PressureUnit::Inches) {
            AltimeterSetting::InchesOfMercury { hundredths } => f64::from(hundredths) / 100.0,
            _ => f64::from(STANDARD) / 100.0,
        }
    }

    /// Sets its altimeter, which is marked if the display does it (190-02472-02 Rev. 10, sec.
    /// 8.17).
    pub(crate) fn set(&mut self, setting: AltimeterSetting, is_the_display: bool) {
        self.setting = setting;
        self.setting_marked_s = if is_the_display {
            self.setup.limits.marks_for_s
        } else {
            0.0
        };
        if let Some(shows) = &mut self.shows {
            shows.setting = setting;
            shows.setting_is_followed = is_the_display;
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
        self.now = self
            .now
            .after(Duration::try_from_secs_f64(step_s).unwrap_or_default());
        self.cockpit_light = inputs.cockpit_light;
        self.follow_power(inputs, step_s);
        if !self.is_on || inputs.is_broken {
            return self.go_dark(inputs);
        }
        self.follow_knob(inputs, step_s);
        for marked_s in [&mut self.setting_marked_s, &mut self.heading_marked_s] {
            *marked_s = (*marked_s - step_s).max(0.0);
        }
        let limits = &self.setup.limits;
        let horizon = self.alignment.step(inputs.attitude, step_s, limits);
        self.trend.step(inputs.air.map(|air| air.ias_kt), step_s);
        let air = self.air(inputs);
        self.bugs.follow(self.now, air.map(|air| air.altitude_ft));
        self.follow_messages(inputs);
        self.shows = Some(self.showing(inputs, horizon, air));
    }

    /// When it comes on it begins anew. What was selected and how light it was set are gone then
    /// (assumed).
    fn go_dark(&mut self, inputs: &Inputs) {
        self.knob.follow(inputs.knob_is_down, false);
        self.knob_held_s = None;
        self.setting_marked_s = 0.0;
        self.heading_marked_s = 0.0;
        self.alignment = Alignment::START;
        self.trend = Trend::default();
        self.bugs = Bugs::default();
        self.notices.follow(|_| false);
        self.page = Page::Pfd;
        self.window = None;
        self.level = LightLevel::default();
        self.shows = None;
    }

    /// The messages whose causes hold. They stand for as long as those do, and are read while the
    /// list is open (assumed: the guide says that the sign flashes until they were viewed).
    fn follow_messages(&mut self, inputs: &Inputs) {
        let is_low = self.battery.charge() <= self.setup.limits.low_charge;
        let misses_navigator = self.setup.hears_navigator && !inputs.hears_navigator;
        self.notices.follow(|message| match message {
            Message::ExternalPowerLost => !inputs.is_fed,
            Message::LowBattery => is_low,
            Message::NoNavigator => misses_navigator,
        });
        if self.window == Some(Window::Messages) {
            self.notices.read_all();
        }
        let has_none = !self.notices.any();
        self.window = match self.window {
            Some(Window::Messages) if has_none => None,
            Some(Window::Menu(MenuItem::Message)) if has_none => Some(Window::Menu(MenuItem::Back)),
            other => other,
        };
    }

    fn showing(&self, inputs: &Inputs, horizon: Horizon, air: Option<AirView>) -> View {
        let is_lit = self.is_lit();
        let mut messages = [None; Message::ALL.len()];
        for (place, message) in messages.iter_mut().zip(self.notices.standing()) {
            *place = Some(message);
        }
        View {
            page: if self.setup.hsi_disabled {
                Page::Pfd
            } else {
                self.page
            },
            hsi_enabled: !self.setup.hsi_disabled,
            horizon,
            // It finds the level in which the field lies by the same sensors.
            heading: inputs.heading.filter(|_| horizon != Horizon::Failed),
            air,
            ground: inputs.ground.filter(|_| self.setup.hears_navigator),
            nav: inputs.nav.filter(|_| self.setup.hears_navigator),
            wind: inputs.wind.filter(|_| self.setup.hears_navigator),
            setting: self.setting,
            setting_is_followed: self.setting_marked_s > 0.0,
            heading_bug: self.bugs.heading_deg(),
            heading_is_followed: self.heading_marked_s > 0.0,
            altitude_bug: self.bugs.altitude(is_lit),
            messages,
            message_is_lit: self.notices.any() && (is_lit || !self.notices.has_unread()),
            window: self.window,
            light: self.level,
            battery: self.battery_shown(inputs),
            speeds: self.setup.speeds,
            references: self.setup.references,
        }
    }

    /// Whether what flashes is there and not away.
    fn is_lit(&self) -> bool {
        let half = Duration::try_from_secs_f64(self.setup.limits.flash_s).unwrap_or_default();
        let since = Duration::from_micros(self.now.micros());
        let halves = since.as_micros().checked_div(half.as_micros());
        halves.unwrap_or_default().is_multiple_of(2)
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

    /// On the bus its key calls for it (sec. 2.1.7). For how long that shows it is not said: here for
    /// as long as what the same press opens.
    fn battery_shown(&self, inputs: &Inputs) -> Option<crate::BatteryView> {
        let is_shown = !inputs.is_fed
            || self.window == Some(Window::Light)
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
            // The press that puts it on does nothing else, and does not begin to put it out.
            self.held_s = self.is_on.then_some(0.0);
            if self.is_on {
                self.press_key();
            }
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
