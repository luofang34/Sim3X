//! What the display hears of the radios and the transponder.

use sim3x_lines::{
    ComRequest, ComState, NavRequest, NavState, Radio, RadioRequest, RadioState, Refused,
    TransponderState,
};

use super::{Radios, Transponder, Tuner};

/// The part of the [`Radios`] that units beside the display have to bring up to date.
#[derive(Debug)]
pub struct RadioView<'a> {
    /// The communication radios.
    pub com: &'a mut [Tuner; 2],
    /// The navigation receivers.
    pub nav: &'a mut [Tuner; 2],
    /// The transponder.
    pub transponder: &'a mut Transponder,
}

impl Radios {
    /// What is heard of the units beside the display.
    pub(in crate::suite) const fn view(&mut self) -> RadioView<'_> {
        RadioView {
            com: &mut self.com,
            nav: &mut self.nav,
            transponder: &mut self.transponder,
        }
    }
}

impl RadioView<'_> {
    /// `radio` tells `state` of itself.
    pub fn hear_radio(&mut self, radio: Radio, state: &RadioState) {
        self.hear_com(radio, &state.com);
        self.hear_nav(radio, &state.nav);
    }

    /// `radio` tells `state` of its half for speech.
    pub fn hear_com(&mut self, radio: Radio, state: &ComState) {
        let com = of(self.com, radio);
        com.active_khz = state.active.khz();
        com.standby_khz = state.standby.khz();
        com.volume = state.volume.get();
        com.squelch_open = state.squelch_open;
        com.monitoring = state.monitoring;
    }

    /// `radio` tells `state` of its half for navigation. Which frequencies that monitors the
    /// display has no place for.
    pub fn hear_nav(&mut self, radio: Radio, state: &NavState) {
        let nav = of(self.nav, radio);
        nav.active_khz = state.active.khz();
        nav.standby_khz = state.standby.khz();
        nav.volume = state.volume.get();
    }

    /// The transponder tells `state` of itself.
    pub fn hear_transponder(&mut self, state: &TransponderState) {
        self.transponder.hear(state);
    }

    /// Does `request` as the units do that the suite has within itself.
    pub(in crate::suite) fn work(&mut self, request: RadioRequest) -> Result<(), Refused> {
        match request {
            RadioRequest::Com(radio, request) => work_com(of(self.com, radio), request),
            RadioRequest::Nav(radio, request) => work_nav(of(self.nav, radio), request),
            RadioRequest::Transponder(request) => self.transponder.work(request)?,
        }
        Ok(())
    }
}

const fn of(tuners: &mut [Tuner; 2], radio: Radio) -> &mut Tuner {
    let [first, second] = tuners;
    match radio {
        Radio::First => first,
        Radio::Second => second,
    }
}

const fn work_com(tuner: &mut Tuner, request: ComRequest) {
    match request {
        ComRequest::Swap => tuner.swap(),
        ComRequest::Standby(channel) => tuner.standby_khz = channel.khz(),
        ComRequest::Active(channel) => {
            tuner.standby_khz = channel.khz();
            tuner.swap();
        }
        ComRequest::Volume(volume) => tuner.volume = volume.get(),
        ComRequest::Squelch(open) => tuner.squelch_open = open,
        ComRequest::Monitor(on) => tuner.monitoring = on,
    }
}

const fn work_nav(tuner: &mut Tuner, request: NavRequest) {
    match request {
        NavRequest::Swap => tuner.swap(),
        NavRequest::Standby(channel) => tuner.standby_khz = channel.khz(),
        NavRequest::Active(channel) => {
            tuner.standby_khz = channel.khz();
            tuner.swap();
        }
        NavRequest::Volume(volume) => tuner.volume = volume.get(),
    }
}
