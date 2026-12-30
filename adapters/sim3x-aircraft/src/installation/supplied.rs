//! The avionics losing their power, and coming on again.

use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::sensed::Sensed;
use sim3x_avionics::suite::DisplayPower;
use sim3x_avionics::suite::afcs::ServoCommands;
use sim3x_avionics::suite::lamps::Lamps;
use sim3x_avionics::suite::mode_lamps::ModeLamps;
use sim3x_avionics::suite::radios::AudioLamps;
use tracing::info;

use super::{
    Alignment, Answering, DataLink, Installation, Receivers, ServoReference, VoiceRadios, measured,
};

/// What servos and a trim motor without power are asked for.
pub(super) fn nothing() -> ServoCommands {
    ServoCommands {
        trim_dead: true,
        ..ServoCommands::default()
    }
}

impl Installation {
    /// Whether the avionics came on again at the last step. They know no time then, and their
    /// plans have to be looked up anew.
    #[must_use]
    pub const fn has_started(&self) -> bool {
        self.has_started
    }

    /// How the lamps of the mode controller are lit.
    #[must_use]
    pub fn mode_lamps(&self) -> ModeLamps {
        self.supplied(self.suite.mode_lamps())
    }

    /// How the lamps of the audio panel are lit.
    #[must_use]
    pub fn audio_lamps(&self) -> AudioLamps {
        self.supplied(self.suite.audio_lamps())
    }

    /// `lamps` of a unit on the bus of the avionics, on which all units are taken to be: dark
    /// without them.
    fn supplied<L: Copy + PartialEq, const N: usize>(&self, lamps: Lamps<L, N>) -> Lamps<L, N> {
        if self.power.is_on() {
            lamps
        } else {
            lamps.dark()
        }
    }

    /// The avionics without power: every display is dark, and time stands still for them. What
    /// they had in mind is gone when they [start again](Self::start_again).
    pub(super) fn darken(&mut self, on_ground: bool, db: &dyn NavDb) {
        if self.suite.status.display == DisplayPower::Off {
            return;
        }
        info!("the avionics have no power: the panel is dark until it comes back");
        let sensed = Sensed {
            uptime_s: self.uptime_s,
            on_ground,
            display_unpowered: true,
            ..Sensed::default()
        };
        self.suite.step(sensed, 0.0, db);
    }

    /// Has the avionics come on with what they keep without power. What has failed stays so.
    /// The standby instrument has a battery of its own, which is assumed, and has gone on.
    pub(super) fn start_again(&mut self) {
        info!("the avionics have power again and start");
        self.suite = self.suite.restarted();
        self.failures.start_again(self.uptime_s);
        self.units = measured::units();
        self.alignment = Alignment::new(0.0);
        self.receivers = Receivers::default();
        self.answering = Answering::default();
        self.data_link = DataLink::default();
        self.voice = VoiceRadios::default();
        self.servo_reference = ServoReference::default();
        self.uptime_s = 0.0;
        self.has_started = true;
    }
}
