//! The unit.

use sim3x_lines::{ComState, NavState, RadioState};

use crate::elapsed::counted;
use crate::inputs::Inputs;
use crate::memory::{Function, Memory};
use crate::power::Power;
use crate::session::Session;
use crate::settings::fitted;
use crate::setup::Setup;
use crate::times::STUCK_S;

/// The second radio.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SecondRadio {
    pub(crate) setup: Setup,
    pub(crate) memory: Memory,
    pub(crate) power: Power,
    pub(crate) session: Session,
    /// What reached it in the last step.
    pub(crate) inputs: Inputs,
    pub(crate) pictures: u32,
}

impl SecondRadio {
    /// The unit with what it kept, before anybody tells of its supply. If that is good in the
    /// first step the unit has been working all along; it comes on with a start only after it
    /// was off.
    pub fn remembered(mut memory: Memory, setup: Setup) -> Self {
        let com = &mut memory.com;
        com.channels = fitted(com.channels, com.settings.spacing);
        Self {
            setup,
            memory,
            power: if memory.is_past_stop {
                Power::Off
            } else {
                Power::Untold
            },
            session: Session::default(),
            inputs: Inputs::default(),
            pictures: 0,
        }
    }

    /// What it keeps while it has no power. A host stores it and gives it back.
    pub const fn memory(&self) -> Memory {
        self.memory
    }

    /// Whether it works: it has its supply, its start is over and it was not put out.
    pub const fn is_working(&self) -> bool {
        self.power.is_working()
    }

    /// `inputs` reach the unit, `dt_s` seconds after the last time. A time that is negative or
    /// not finite counts as none.
    pub fn step(&mut self, inputs: &Inputs, dt_s: f64) {
        let step_s = counted(dt_s);
        self.inputs = *inputs;
        let past_stop = self.memory.is_past_stop;
        let start_s = self.setup.start_s;
        self.power = self.power.later(inputs.is_fed, past_stop, step_s, start_s);
        if !self.is_working() {
            // A key that is still held has to be let go first: until then it counts as up,
            // and letting go of one that is up does nothing.
            self.session = Session::default();
            return;
        }
        let is_course = self.memory.function == Function::Cdi;
        self.session.pass(self.talk_keys(), is_course, step_s);
        self.run_timer(step_s);
        self.settle_function();
        self.decode(step_s);
        self.hold_keys(step_s);
        self.gather_messages();
    }

    /// What it says on its line to the display. A unit that does not work says nothing.
    pub fn state(&self) -> Option<RadioState> {
        self.is_working().then(|| RadioState {
            com: self.com_state(),
            nav: self.nav_state(),
        })
    }

    /// How many pictures of the screen it has asked its host to write to the card. After the
    /// last number the count begins again at zero.
    pub const fn pictures(&self) -> u32 {
        self.pictures
    }

    fn com_state(&self) -> ComState {
        let com = &self.memory.com;
        let [pilot_key, copilot_key] = self.session.talk.map(|key| key.stuck(STUCK_S));
        ComState {
            active: com.channels.active,
            standby: com.channels.standby,
            spacing: com.settings.spacing.told(),
            volume: com.volume,
            squelch_open: self.session.squelch_open,
            monitoring: self.session.com_monitoring,
            receiving: self.is_receiving(),
            sending: self.is_sending(),
            pilot_key,
            copilot_key,
            fault: self.com_fault(),
        }
    }

    fn nav_state(&self) -> NavState {
        let nav = &self.memory.nav;
        NavState {
            active: nav.channels.active,
            standby: nav.channels.standby,
            volume: nav.volume,
            // While the standby is listened to nobody hears the active station (RNV-020).
            ident_audible: self.session.ident_on && !self.session.nav_monitoring,
            monitoring: self.session.nav_monitoring,
            signal: self.given_signal(),
            fault: self.nav_fault(),
        }
    }
}
