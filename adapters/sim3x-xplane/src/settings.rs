//! What is set on the panel for equipment X-Plane simulates.

mod audio;

use sim3x_avionics::Suite;
use sim3x_avionics::suite::radios::Operation;

use crate::datarefs::ALTITUDE_2_SETTING;
use crate::wire::{command, set};
use audio::Audio;

/// While more than this is left of the avionics' own identification pulse of eighteen seconds,
/// X-Plane is told to begin its own, seconds.
const IDENT_FROM_S: f64 = 17.0;

const COMS: [[&str; 2]; 2] = [
    [
        "sim/cockpit2/radios/actuators/com1_frequency_hz_833",
        "sim/cockpit2/radios/actuators/com1_standby_frequency_hz_833",
    ],
    [
        "sim/cockpit2/radios/actuators/com2_frequency_hz_833",
        "sim/cockpit2/radios/actuators/com2_standby_frequency_hz_833",
    ],
];
const NAVS: [[&str; 2]; 2] = [
    [
        "sim/cockpit2/radios/actuators/nav1_frequency_hz",
        "sim/cockpit2/radios/actuators/nav1_standby_frequency_hz",
    ],
    [
        "sim/cockpit2/radios/actuators/nav2_frequency_hz",
        "sim/cockpit2/radios/actuators/nav2_standby_frequency_hz",
    ],
];

/// The radios and who listens to them, the transponder and the altimeter setting of the panel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// Each communication radio's frequency and the one that stands by, kilohertz.
    com_khz: [[u32; 2]; 2],
    /// The same of the navigation receivers.
    nav_khz: [[u32; 2]; 2],
    audio: Audio,
    code: u16,
    operation: Operation,
    ident: bool,
    baro_inhg: f64,
    /// What the standby altimeter is to take over, while it has not.
    standby_inhg: Option<f64>,
}

impl Settings {
    /// Those of `suite`.
    #[must_use]
    pub fn of(suite: &Suite) -> Self {
        let (radios, sensed) = (&suite.radios, &suite.sensed);
        let transponder = &radios.transponder;
        Self {
            com_khz: radios
                .com
                .each_ref()
                .map(|radio| [radio.active_khz, radio.standby_khz]),
            nav_khz: radios
                .nav
                .each_ref()
                .map(|radio| [radio.active_khz, radio.standby_khz]),
            audio: Audio::of(suite),
            code: transponder.code,
            operation: transponder.answers_as(sensed),
            ident: transponder.ident_s > IDENT_FROM_S && !sensed.units.transponder_mute,
            baro_inhg: suite.selections.baro_inhg,
            standby_inhg: suite.cross_fill.baro.asked(),
        }
    }

    /// The datagrams that set X-Plane's equipment alike.
    #[must_use]
    pub fn datagrams(&self) -> Vec<Vec<u8>> {
        // The communication radios count single kilohertz, the receivers ten at a time.
        let tuned = [(COMS, self.com_khz, 1), (NAVS, self.nav_khz, 10)];
        let mut datagrams: Vec<Vec<u8>> = tuned
            .iter()
            .flat_map(|(paths, khz, unit)| {
                let pairs = paths.as_flattened().iter().zip(khz.as_flattened());
                pairs.map(move |(path, khz)| set(path, (khz / unit) as f32))
            })
            .collect();
        datagrams.extend(self.audio.datagrams());
        datagrams.push(set(
            "sim/cockpit2/radios/actuators/transponder_code",
            decimal(self.code),
        ));
        datagrams.push(set(
            "sim/cockpit2/radios/actuators/transponder_mode",
            mode(self.operation),
        ));
        datagrams.push(set(
            "sim/cockpit2/gauges/actuators/barometer_setting_in_hg_pilot",
            self.baro_inhg as f32,
        ));
        let standby = self.standby_inhg;
        datagrams.extend(standby.map(|inhg| set(ALTITUDE_2_SETTING, inhg as f32)));
        if self.ident {
            datagrams.push(command("sim/transponder/transponder_ident"));
        }
        datagrams
    }
}

/// X-Plane's transponder mode. An aircraft whose transponder does not know the ground, as that
/// of the Cessna 172, stays with altitude there.
const fn mode(operation: Operation) -> f32 {
    match operation {
        Operation::Standby => 1.0,
        Operation::On => 2.0,
        Operation::Altitude => 3.0,
        Operation::Ground => 5.0,
    }
}

/// The number whose decimal digits are the octal ones of `code`, which is how X-Plane keeps a
/// transponder code.
fn decimal(code: u16) -> f32 {
    let digits = (0..4).rev().map(|place| (code >> (3 * place)) & 0o7);
    f32::from(digits.fold(0, |number, digit| number * 10 + digit))
}
