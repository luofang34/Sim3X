//! The knobs and keys one by one, for a cockpit that has them built in.
//!
//! A hand on one of them does what a finger on the same one of the [`Face`] does, so nothing
//! can be done in a cockpit that cannot be done here, and both show it.

use std::time::Duration;

use sim_glass::{Knob, KnobRing, Point, TouchPhase, pt};
use sim3x_avionics::suite::afcs::AfcsKey;

use super::layout::{
    INNER_RADIUS, KEYS, MODE_KEYS, OUTER_RADIUS, Selector, WHEEL, key_rect, knob_centre,
    selector_centre,
};
use super::{Face, Worked};
use crate::unit::Key;

/// A knob or a key of the display or of the mode controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handle {
    /// A ring of a knob of the display. A push of the knob is one of either.
    Ring(Knob, KnobRing),
    /// A key of the display.
    Key(Key),
    /// A key of the mode controller, or the button for the go-around.
    Mode(AfcsKey),
    /// The controller's knob for the selected heading.
    Heading,
    /// Its knob for the selected altitude.
    Altitude,
    /// Its wheel for the nose up and down.
    Wheel,
}

/// How a handle is moved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    /// It is pressed, and stays in.
    Press,
    /// It is let go.
    Release,
    /// It is turned by so many detents, clockwise positive. Turned so, the wheel lowers the
    /// nose.
    Turn(i32),
}

/// The hands on the handles are told from the fingers on a screen by this bit of their number,
/// which no finger has but the mouse, whose number has all bits.
const HAND: u32 = 1 << 31;

impl Handle {
    /// A place on the face where a finger takes hold of it. There is none for what is no key of
    /// the controller.
    #[must_use]
    pub fn place(self) -> Option<Point> {
        Some(match self {
            Self::Ring(knob, KnobRing::Inner) => knob_centre(knob),
            Self::Ring(knob, KnobRing::Outer) => {
                let Point { x, y } = knob_centre(knob);
                pt(x + (INNER_RADIUS + OUTER_RADIUS) / 2.0, y)
            }
            Self::Key(key) => {
                let (_, _, middle) = KEYS.iter().find(|(it, _, _)| *it == key)?;
                key_rect(*middle).centre()
            }
            Self::Mode(key) => MODE_KEYS.iter().find(|(it, _, _)| *it == key)?.2,
            Self::Heading => selector_centre(Selector::Heading),
            Self::Altitude => selector_centre(Selector::Altitude),
            Self::Wheel => WHEEL.centre(),
        })
    }

    /// The number of the hand on it, its own for each handle.
    fn hand(self) -> Option<u32> {
        let nth = match self {
            Self::Ring(knob, ring) => knob as u32 * 2 + ring as u32,
            Self::Key(key) => 8 + key as u32,
            Self::Heading => 16,
            Self::Altitude => 17,
            Self::Wheel => 18,
            Self::Mode(key) => {
                let mut keys = (32..).zip(&MODE_KEYS);
                keys.find(|(_, (it, _, _))| *it == key)?.0
            }
        };
        Some(HAND | nth)
    }
}

impl Face {
    /// Moves `handle` as a hand in the cockpit did.
    pub fn move_handle(&mut self, handle: Handle, how: Move, now: Duration) -> Option<Worked> {
        let (at, hand) = (handle.place()?, handle.hand()?);
        match how {
            Move::Press => self.finger(hand, TouchPhase::Down, at, now),
            Move::Release => self.finger(hand, TouchPhase::Up, at, now),
            Move::Turn(detents) => self.scroll(at, detents),
        }
    }

    /// Ends every finger, as when what they were on is seen no longer: they do nothing more, and
    /// what they held is let go. The hands on the handles of a cockpit stay where they are.
    pub fn fingers_off(&mut self, now: Duration) -> Vec<Worked> {
        let is_finger = |id: &u32| *id & HAND == 0 || *id == u32::MAX;
        let held: Vec<(u32, Point)> = self.fingers.iter().map(|it| (it.id, it.at)).collect();
        let held = held.into_iter().filter(|(id, _)| is_finger(id));
        held.filter_map(|(id, at)| self.finger(id, TouchPhase::Cancel, at, now))
            .collect()
    }
}

#[cfg(test)]
mod tests;
