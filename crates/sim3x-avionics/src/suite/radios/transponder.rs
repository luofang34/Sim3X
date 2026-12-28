//! The transponder: what it answers to radar, and what it broadcasts.

use alloc::borrow::ToOwned;
use alloc::string::String;
use serde::{Deserialize, Serialize};
use sim3x_lines::{Refused, TransponderRequest, TransponderState};

use crate::earth::LatLon;
use crate::sensed::Sensed;
use crate::sensed::units::TransponderFault;

/// The mode the crew chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TransponderMode {
    /// Powered and silent, on the ground and in the air.
    Standby,
    /// Replies without altitude.
    On,
    /// Replies with pressure altitude in the air, and to surface radar on the ground.
    #[default]
    Altitude,
}

impl From<sim3x_lines::TransponderMode> for TransponderMode {
    fn from(mode: sim3x_lines::TransponderMode) -> Self {
        match mode {
            sim3x_lines::TransponderMode::Standby => Self::Standby,
            sim3x_lines::TransponderMode::On => Self::On,
            sim3x_lines::TransponderMode::Altitude => Self::Altitude,
        }
    }
}

impl From<TransponderMode> for sim3x_lines::TransponderMode {
    fn from(mode: TransponderMode) -> Self {
        match mode {
            TransponderMode::Standby => Self::Standby,
            TransponderMode::On => Self::On,
            TransponderMode::Altitude => Self::Altitude,
        }
    }
}

/// What the transponder does now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    /// It is silent.
    Standby,
    /// It replies without altitude.
    On,
    /// It replies to surface radar.
    Ground,
    /// It replies with altitude.
    Altitude,
}

impl Operation {
    /// Its name on the bar.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Standby => "STBY",
            Self::On => "ON",
            Self::Ground => "GND",
            Self::Altitude => "ALT",
        }
    }
}

/// What the transponder answers to an interrogation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reply {
    /// The code.
    pub code: u16,
    /// Pressure altitude, feet, when it is reported.
    pub altitude_ft: Option<f64>,
    /// The identification pulse goes with it.
    pub ident: bool,
}

/// What the transponder broadcasts to everyone.
#[derive(Debug, Clone, PartialEq)]
pub struct Broadcast {
    /// Flight identification, empty when none is set.
    pub flight_id: String,
    /// Where the aircraft is.
    pub at: LatLon,
    /// Pressure altitude, feet, when it is known.
    pub altitude_ft: Option<f64>,
    /// The aircraft is on the ground.
    pub on_ground: bool,
    /// The identification pulse is being sent.
    pub ident: bool,
}

/// The transponder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Transponder {
    /// The code, four octal digits.
    pub code: u16,
    /// The code `VFR` returns to, and the code it replaced.
    pub before_vfr: u16,
    /// The mode.
    pub mode: TransponderMode,
    /// Seconds of the identification pulse left.
    pub ident_s: f64,
    /// Seconds the sign of a reply stays lit.
    reply_s: f64,
    /// Flight identification.
    pub flight_id: String,
    /// The crew lets positions be broadcast.
    pub broadcasts: bool,
}

/// Code for flight under visual rules in the United States.
pub const VFR_CODE: u16 = 0o1200;
/// How long the identification pulse lasts, seconds.
const IDENT_S: f64 = 18.0;
/// How long the sign of a reply stays lit: long enough to be seen.
const REPLY_S: f64 = 0.5;

impl Transponder {
    /// It as power is applied again, in `mode`: what it sent before is over.
    pub(in crate::suite) fn restarted(self, mode: TransponderMode) -> Self {
        Self {
            mode,
            ident_s: 0.0,
            reply_s: 0.0,
            ..self
        }
    }

    pub(super) fn new(flight_id: &str) -> Self {
        Self {
            code: VFR_CODE,
            before_vfr: VFR_CODE,
            mode: TransponderMode::Altitude,
            ident_s: 0.0,
            reply_s: 0.0,
            flight_id: flight_id.to_owned(),
            broadcasts: true,
        }
    }

    pub(in crate::suite) fn step(&mut self, sensed: &Sensed, dt_s: f64) {
        self.ident_s = (self.ident_s - dt_s).max(0.0);
        self.reply_s = (self.reply_s - dt_s).max(0.0);
        if self.mode == TransponderMode::Standby {
            self.reply_s = 0.0;
        } else if sensed.units.replying {
            self.reply_s = REPLY_S;
        }
    }

    /// A unit of its own tells `state` of itself. It keeps the time of its signs too: they are
    /// lit here for as long as it says so. The code before the one for visual rules it keeps
    /// to itself.
    pub(super) fn hear(&mut self, state: &TransponderState) {
        self.code = state.code.get();
        self.mode = state.mode.into();
        self.ident_s = state.ident_left.get();
        self.reply_s = if state.replied { REPLY_S } else { 0.0 };
        if self.flight_id != state.flight_id.as_str() {
            state.flight_id.as_str().clone_into(&mut self.flight_id);
        }
        self.broadcasts = state.broadcasts;
    }

    /// Does `request` whole, or refuses it and changes nothing.
    pub(super) fn work(&mut self, request: TransponderRequest) -> Result<(), Refused> {
        match request {
            TransponderRequest::Code(code) => self.code = code.get(),
            TransponderRequest::VisualCode => self.toggle_vfr(),
            TransponderRequest::Mode(mode) => self.mode = mode.into(),
            TransponderRequest::Ident => self.ident()?,
            TransponderRequest::FlightId(id) => self.flight_id = id.as_str().to_owned(),
            TransponderRequest::Broadcast(on) => self.broadcasts = on,
        }
        Ok(())
    }

    /// Selects the visual-rules code, or the code it last replaced when already on it.
    fn toggle_vfr(&mut self) {
        if self.code == VFR_CODE {
            self.code = self.before_vfr;
        } else {
            self.before_vfr = self.code;
            self.code = VFR_CODE;
        }
    }

    /// Sends the identification pulse.
    fn ident(&mut self) -> Result<(), Refused> {
        if self.mode == TransponderMode::Standby {
            return Err(Refused::KeyInhibited);
        }
        self.ident_s = IDENT_S;
        Ok(())
    }

    /// Whether it has just answered an interrogation.
    #[must_use]
    pub fn replied(&self) -> bool {
        self.reply_s > 0.0
    }

    /// What it does with the aircraft `on_ground` or in the air.
    #[must_use]
    pub const fn operation(&self, on_ground: bool) -> Operation {
        match self.mode {
            TransponderMode::Standby => Operation::Standby,
            TransponderMode::On => Operation::On,
            TransponderMode::Altitude if on_ground => Operation::Ground,
            TransponderMode::Altitude => Operation::Altitude,
        }
    }

    /// What a transponder that works is set to, to answer as this one does: one that cannot
    /// send is as silent as one in standby.
    #[must_use]
    pub const fn answers_as(&self, sensed: &Sensed) -> Operation {
        if sensed.units.transponder_mute {
            Operation::Standby
        } else {
            self.operation(sensed.on_ground)
        }
    }

    /// What it answers to radar; nothing in standby, and nothing while it cannot send.
    #[must_use]
    pub fn reply(&self, sensed: &Sensed) -> Option<Reply> {
        let operation = self.answers_as(sensed);
        // The altitude comes to it from the unit that speaks for it to the display.
        let spoken_for = sensed.units.transponder != Some(TransponderFault::Silent);
        let air = sensed.air.filter(|_| spoken_for);
        let altitude = air.map(|air| air.pressure_alt_ft);
        (operation != Operation::Standby).then(|| Reply {
            code: self.code,
            altitude_ft: altitude.filter(|_| operation != Operation::On),
            ident: self.ident_s > 0.0,
        })
    }

    /// Whether positions can be broadcast: the crew lets them, and the navigator, whose
    /// receiver is approved for it, has one.
    #[must_use]
    pub const fn can_broadcast(&self, sensed: &Sensed) -> bool {
        self.broadcasts && sensed.navigator.fix.is_some()
    }

    /// What it broadcasts; nothing in standby, and nothing while it cannot send.
    #[must_use]
    pub fn broadcast(&self, sensed: &Sensed) -> Option<Broadcast> {
        let fix = sensed.navigator.fix.filter(|_| self.broadcasts)?;
        let reply = self.reply(sensed)?;
        Some(Broadcast {
            flight_id: self.flight_id.clone(),
            at: fix.at,
            altitude_ft: reply.altitude_ft,
            on_ground: sensed.on_ground,
            ident: reply.ident,
        })
    }
}
