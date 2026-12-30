//! The hands on the yoke, at the panels and in the simulator's aircraft.

use sim3x_avionics::command::Command;
use sim3x_avionics::sensed::Yoke;
use sim3x_avionics::suite::afcs::AfcsKey;

use super::Deck;
use crate::Equipment;

/// The buttons that are held, and those that were pressed.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Hands {
    /// Those held at the devices that show the panel.
    panels: Yoke,
    /// Those pressed there since the last record, though they may have been let go again.
    tapped: Yoke,
    /// A press of the aircraft's disconnect went on in the last record.
    disconnects: bool,
    /// The simulator's own autopilot was on in the last record.
    rival: bool,
    /// Its key was taken for the panel's, and it is still to be turned off.
    answered: bool,
}

/// What the hands do in one record.
#[derive(Debug, Clone, Copy)]
pub(super) struct Grip {
    /// The buttons held now.
    pub(super) held: Yoke,
    /// Those, and the ones pressed since the last record.
    pub(super) pressed: Yoke,
    /// A press of the aircraft's disconnect begins. The panels send a press of theirs as a key.
    pub(super) disconnects: bool,
}

impl Hands {
    /// The panels tell which buttons are held there from now on.
    pub(super) fn hold(&mut self, yoke: Yoke) {
        self.panels = yoke;
        self.tapped = both(yoke, self.tapped);
    }

    /// Forgets what was pressed and let go again.
    pub(super) fn forget(&mut self) {
        self.tapped = Yoke::default();
    }

    /// Keeps what was `pressed` in a record that brought no step of the avionics.
    pub(super) fn keep(&mut self, pressed: Yoke) {
        self.tapped = both(self.tapped, pressed);
    }

    /// Takes what is done in a record that has the `aircraft`'s own buttons, and tells whether
    /// a press of its disconnect goes on.
    pub(super) fn take(&mut self, aircraft: Yoke, disconnects: bool) -> Grip {
        let held = both(self.panels, aircraft);
        let went_on = std::mem::replace(&mut self.disconnects, disconnects);
        Grip {
            held,
            pressed: both(held, std::mem::take(&mut self.tapped)),
            disconnects: disconnects && !went_on,
        }
    }
}

impl<E: Equipment> Deck<E> {
    /// Takes whether the simulator's own autopilot, the `rival`, is on in a record. It comes on
    /// by a key of the aircraft. A panel in the cockpit that is shown keeps that key from the
    /// simulator, so nobody else has answered it, whatever devices there are elsewhere: while
    /// ours flies, it is one of the panel's.
    pub(super) fn take_key(&mut self, rival: bool) {
        let was_on = std::mem::replace(&mut self.hands.rival, rival);
        if rival && !was_on && self.suite.afcs.is_engaged() {
            self.command(Command::Afcs(AfcsKey::Autopilot));
            self.hands.answered = true;
        }
    }

    /// Whether the key of the simulator's autopilot was taken for the panel's since this was last
    /// asked: that press is answered, and what it turned on is to be turned off.
    pub(crate) const fn has_answered(&mut self) -> bool {
        std::mem::replace(&mut self.hands.answered, false)
    }
}

/// The yoke with the hands of two on it. The `first` has the trim switch if both hold it.
fn both(first: Yoke, second: Yoke) -> Yoke {
    Yoke {
        disconnect: first.disconnect || second.disconnect,
        trim: if first.trim == 0 {
            second.trim
        } else {
            first.trim
        },
    }
}
