//! The settings a unit starts with.

use crate::aircraft::Aircraft;
use crate::suite::Suite;
use crate::suite::settings::{DisplaySetup, GMeterView, Settings};

impl Suite {
    pub(in crate::suite) fn recall_settings(&mut self, kept: Option<Settings>) {
        if let Some(settings) = kept {
            self.settings = started(settings, &self.aircraft);
        }
    }
}

/// The settings a unit starts with in `aircraft`: the light with what it goes by (190-02472-00
/// Rev. G, "Backlight Settings"), the traffic alerts and the common altimeter setting are as when it
/// was new, whatever they were, and the accelerometer has given the compass its place back.
fn started(kept: Settings, aircraft: &Aircraft) -> Settings {
    let mut settings = kept;
    settings.display.backlight_control = aircraft.backlight_control;
    settings.display.backlight = DisplaySetup::default().backlight;
    settings.hazards.traffic.alerts = true;
    settings.pfd.baro_sync = true;
    if settings.pfd.g_meter == GMeterView::On {
        settings.pfd.g_meter = GMeterView::Auto;
    }
    settings
}
