//! What the crew does with its knob and its key, and what the display sets.

use avionics_base::readings::{AltimeterSetting, PressureUnit};

use crate::{Inputs, LightLevel, MenuItem, Page, StandbyDisplay, Window};

/// `clicks` as far as one turn can hold them.
fn few(clicks: i32) -> i8 {
    let most = i32::from(i8::MAX);
    i8::try_from(clicks.clamp(-most, most)).unwrap_or_default()
}

impl StandbyDisplay {
    /// Its knob is turned by `clicks`. On the page that sets its altimeter (sec. 2.1.3.1), and with
    /// something open it moves the cursor or changes what is set there (sec. 1.1, table 1-1). While
    /// the unit is dark it does nothing.
    pub fn turn(&mut self, clicks: i32) {
        let Some(shows) = self.view() else {
            return;
        };
        match &mut self.window {
            None if shows.page == Page::Hsi => {
                // Sec. 2.2.2: turning the knob on the HSI page adjusts selected heading/track.
                self.bugs.turn_heading(few(clicks), shows.direction_deg());
                self.heading_marked_s = 0.0;
            }
            None => {
                let turned = self.setting.turned(few(clicks), PressureUnit::Inches);
                self.set(turned, false);
            }
            Some(Window::Menu(at)) => {
                *at = at.turned(clicks, self.notices.any(), !self.setup.hsi_disabled);
            }
            Some(Window::Messages) => {}
            Some(Window::Heading) => {
                self.bugs.turn_heading(few(clicks), shows.direction_deg());
                self.heading_marked_s = 0.0;
            }
            Some(Window::Altitude) => {
                let now_ft = shows.air.map(|air| air.altitude_ft);
                self.bugs.turn_altitude(few(clicks), now_ft);
            }
            Some(Window::Light) => self.level = self.level.turned(clicks, self.cockpit_light),
        }
    }

    /// The display sets its altimeter to `inhg` inches of mercury. While it is dark it hears
    /// nothing.
    pub fn hear_setting(&mut self, inhg: f64) {
        if self.view().is_some() && inhg.is_finite() {
            let asked = AltimeterSetting::InchesOfMercury {
                hundredths: (inhg * 100.0 + 0.5) as u16,
            };
            // A turn by nothing leaves it where the knob could have brought it.
            self.set(asked.turned(0, PressureUnit::Inches), true);
        }
    }

    /// The display selects the heading, or the track, next to `deg`. While it is dark it hears
    /// nothing.
    pub fn hear_heading(&mut self, deg: f64) {
        if self.view().is_some() {
            self.bugs.select_heading(deg);
            self.heading_marked_s = self.setup.limits.marks_for_s;
        }
    }

    /// The display selects the altitude next to `ft`. While it is dark it hears nothing.
    pub fn hear_altitude(&mut self, ft: f64) {
        if self.view().is_some() {
            self.bugs.select_altitude(ft);
        }
    }

    /// The heading, or the track, that is selected, from 1 to 360 degrees.
    #[must_use]
    pub fn selected_heading(&self) -> Option<u16> {
        self.bugs.heading_deg()
    }

    /// The altitude that is selected, feet.
    #[must_use]
    pub const fn selected_altitude(&self) -> Option<i32> {
        self.bugs.altitude_ft()
    }

    /// Follows the knob as it is pressed, held and let go of. Where a value is selected a short press
    /// is done with it, and a long one takes over the present one (sec. 2.1.3 and 2.1.5). On the HSI
    /// page a long press syncs heading/track while a short press opens the menu (sec. 2.2.2).
    pub(crate) fn follow_knob(&mut self, inputs: &Inputs, step_s: f64) {
        let is_pressed = self.knob.follow(inputs.knob_is_down, true);
        let hsi_sync = self.window.is_none() && self.page == Page::Hsi && !self.setup.hsi_disabled;
        let syncing = matches!(self.window, Some(Window::Heading | Window::Altitude)) || hsi_sync;
        if !syncing {
            self.knob_held_s = None;
            if is_pressed {
                self.window = self.pushed();
            }
            return;
        }
        if is_pressed {
            self.knob_held_s = Some(0.0);
            return;
        }
        let Some(held_s) = &mut self.knob_held_s else {
            return;
        };
        if !inputs.knob_is_down {
            self.knob_held_s = None;
            self.window = if hsi_sync { self.pushed() } else { None };
            return;
        }
        *held_s += step_s;
        if *held_s >= self.setup.limits.syncs_after_s {
            self.knob_held_s = None;
            if hsi_sync {
                if let Some(deg) = self.view().and_then(|view| view.direction_deg()) {
                    self.bugs.select_heading(deg);
                    self.heading_marked_s = 0.0;
                }
            } else {
                self.take_present_value();
            }
        }
    }

    /// What is open after a push of the knob, where no value is selected.
    fn pushed(&mut self) -> Option<Window> {
        match self.window {
            // That the cursor begins at the messages while there are new ones is assumed: the guide has
            // it turned there only "if necessary" (sec. 1.6).
            None if self.notices.has_unread() => Some(Window::Menu(MenuItem::Message)),
            None => Some(Window::Menu(MenuItem::Back)),
            Some(Window::Menu(at)) => match at {
                MenuItem::Back => None,
                MenuItem::Message => Some(Window::Messages),
                MenuItem::Heading => Some(Window::Heading),
                MenuItem::Altitude => Some(Window::Altitude),
                MenuItem::Page => {
                    self.page = match self.page {
                        Page::Pfd => Page::Hsi,
                        Page::Hsi => Page::Pfd,
                    };
                    None
                }
            },
            Some(_) => None,
        }
    }

    fn take_present_value(&mut self) {
        let Some(shows) = self.view() else {
            return;
        };
        match (self.window, shows.direction_deg(), shows.air) {
            (Some(Window::Heading), Some(deg), _) => self.bugs.select_heading(deg),
            (Some(Window::Altitude), _, Some(air)) => {
                self.bugs.select_present_altitude(air.altitude_ft);
            }
            _ => {}
        }
    }

    /// Its key is pressed while it is on: that opens what sets the light, and there leaves the light
    /// to the cockpit again (sec. 1.4.2).
    pub(crate) fn press_key(&mut self) {
        if self.window == Some(Window::Light) {
            self.level = LightLevel::Auto;
        }
        self.window = Some(Window::Light);
    }
}
