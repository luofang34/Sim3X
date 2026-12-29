//! Works the radios.

use sim3x_lines::{
    Code, ComChannel, ComRequest, FlightId, NavChannel, NavRequest, Radio, RadioRequest, Refused,
    TransponderRequest, Volume,
};

use super::{Radios, Tuner};
use crate::command::{RadioCommand, TunerId};
use crate::refusal::Refusal;
use crate::sensed::Sensed;
use crate::sensed::units::TransponderFault;
use crate::suite::beside::Beside;

impl Radios {
    /// The radio `id`.
    #[must_use]
    pub fn tuner(&self, id: TunerId) -> Option<&Tuner> {
        match id {
            TunerId::Com(n) => self.com.get(usize::from(n)),
            TunerId::Nav(n) => self.nav.get(usize::from(n)),
        }
    }

    /// Does `command` whole, or refuses it and changes nothing. What a radio or the transponder
    /// has to do is asked of `beside`, unless the unit is not heard by `sensed`.
    pub(in crate::suite) fn command(
        &mut self,
        command: RadioCommand,
        sensed: &Sensed,
        beside: &mut dyn Beside,
    ) -> Result<(), Refusal> {
        if !command.is_heard(sensed) {
            return Err(Refusal::UnitSilent);
        }
        let Some(request) = command.request()? else {
            return self.command_display(command, sensed);
        };
        beside.tune(&mut self.view(), request)?;
        let tuned = match command.tunes() {
            Some(TunerId::Com(n)) => self.com.get_mut(usize::from(n)),
            Some(TunerId::Nav(n)) => self.nav.get_mut(usize::from(n)),
            None => None,
        };
        if let Some(tuner) = tuned {
            tuner.remember();
        }
        Ok(())
    }

    /// Does what needs neither a radio nor the transponder.
    fn command_display(&mut self, command: RadioCommand, sensed: &Sensed) -> Result<(), Refusal> {
        match command {
            RadioCommand::Intercom(who, volume) => {
                let level = self.audio.intercom_volume.get_mut(usize::from(who));
                *level.ok_or(Refusal::NoSuchItem)? = Volume::new(volume)?.get();
            }
            RadioCommand::Hear(id, on) => self.audio.hear(id, on)?,
            RadioCommand::Microphone(n) => self.audio.talk_on(n)?,
            RadioCommand::Audio(switch) => self.audio.work(switch),
            RadioCommand::Knob(moved) => self.audio.turn_knob(moved),
            RadioCommand::Key(key, is_in) => self.audio.follow_key(key, is_in, sensed.marker)?,
            RadioCommand::PlayBack => self.audio.played = self.audio.played.wrapping_add(1),
            RadioCommand::Isolate(who) => self.audio.isolation = who,
            RadioCommand::User(command) => command.apply(&mut self.user)?,
            RadioCommand::Link(command) => self.wireless.command(command)?,
            // These have been asked of their unit.
            RadioCommand::Swap(_)
            | RadioCommand::Standby(..)
            | RadioCommand::Active(..)
            | RadioCommand::Monitor(..)
            | RadioCommand::Volume(..)
            | RadioCommand::Squelch(..)
            | RadioCommand::Code(_)
            | RadioCommand::VisualCode
            | RadioCommand::Transponder(_)
            | RadioCommand::Ident
            | RadioCommand::FlightId(_)
            | RadioCommand::Broadcast(_) => {}
        }
        Ok(())
    }
}

impl RadioCommand {
    /// Whether the unit it is for answers.
    fn is_heard(&self, sensed: &Sensed) -> bool {
        let units = &sensed.units;
        match *self {
            Self::Hear(..)
            | Self::Microphone(_)
            | Self::Audio(_)
            | Self::Intercom(..)
            | Self::PlayBack
            | Self::Isolate(_)
            | Self::Key(..)
            | Self::Knob(_) => sensed.audio_panel_works(),
            Self::Swap(id)
            | Self::Standby(id, _)
            | Self::Active(id, _)
            | Self::Monitor(id, _)
            | Self::Squelch(id, _)
            | Self::Volume(id, _) => !units.is_silent(id),
            Self::Code(_)
            | Self::VisualCode
            | Self::Transponder(_)
            | Self::Ident
            | Self::FlightId(_)
            | Self::Broadcast(_) => units.transponder != Some(TransponderFault::Silent),
            Self::User(_) | Self::Link(_) => true,
        }
    }

    /// What it asks of a radio or of the transponder; nothing when the display or the audio
    /// panel does it.
    fn request(&self) -> Result<Option<RadioRequest>, Refused> {
        let transponder = RadioRequest::Transponder;
        Ok(Some(match self {
            Self::Swap(id) => either(*id, || Ok(ComRequest::Swap), || Ok(NavRequest::Swap))?,
            Self::Standby(id, khz) => either(
                *id,
                || ComChannel::new(*khz).map(ComRequest::Standby),
                || NavChannel::new(*khz).map(NavRequest::Standby),
            )?,
            Self::Active(id, khz) => either(
                *id,
                || ComChannel::new(*khz).map(ComRequest::Active),
                || NavChannel::new(*khz).map(NavRequest::Active),
            )?,
            Self::Volume(id, volume) => either(
                *id,
                || Volume::new(*volume).map(ComRequest::Volume),
                || Volume::new(*volume).map(NavRequest::Volume),
            )?,
            Self::Monitor(id, on) => either(*id, || Ok(ComRequest::Monitor(*on)), no_such_radio)?,
            Self::Squelch(id, on) => either(*id, || Ok(ComRequest::Squelch(*on)), no_such_radio)?,
            Self::Code(code) => transponder(TransponderRequest::Code(Code::new(*code)?)),
            Self::VisualCode => transponder(TransponderRequest::VisualCode),
            Self::Transponder(mode) => transponder(TransponderRequest::Mode((*mode).into())),
            Self::Ident => transponder(TransponderRequest::Ident),
            Self::FlightId(id) => transponder(TransponderRequest::FlightId(FlightId::new(id)?)),
            Self::Broadcast(on) => transponder(TransponderRequest::Broadcast(*on)),
            Self::Hear(..)
            | Self::Microphone(_)
            | Self::Audio(_)
            | Self::Key(..)
            | Self::Knob(_)
            | Self::PlayBack
            | Self::Intercom(..)
            | Self::Isolate(_)
            | Self::User(_)
            | Self::Link(_) => return Ok(None),
        }))
    }
}

/// What is asked of the radio `id`, by the part of it that has to do it.
fn either(
    id: TunerId,
    com: impl FnOnce() -> Result<ComRequest, Refused>,
    nav: impl FnOnce() -> Result<NavRequest, Refused>,
) -> Result<RadioRequest, Refused> {
    Ok(match id {
        TunerId::Com(n) => RadioRequest::Com(Radio::numbered(n)?, com()?),
        TunerId::Nav(n) => RadioRequest::Nav(Radio::numbered(n)?, nav()?),
    })
}

/// A navigation receiver has neither squelch nor monitor.
const fn no_such_radio() -> Result<NavRequest, Refused> {
    Err(Refused::NoSuchRadio)
}
