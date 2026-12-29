//! The timer on the screen.

use super::{Ink, Lit, Look};
use crate::place::Focus;
use crate::radio::SecondRadio;
use crate::timer::{Part, Reading};

/// The window of the timer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimerView {
    /// Which way it counts.
    pub count: Lit<&'static str>,
    /// The time. What has gone by since the end of a countdown stands on a white field.
    pub reading: Lit<Reading>,
    /// The time blinks and is not seen just now.
    pub is_dark: bool,
    /// The part of the time that is being set.
    pub cursor: Option<Part>,
    /// The window.
    pub look: Look,
}

impl SecondRadio {
    pub(super) fn timer_view(&self) -> TimerView {
        let timer = &self.session.timer;
        let countdown = self.memory.countdown;
        let has_knob = self.has_knob(Focus::Function);
        let cursor = timer.setting.map(|setting| setting.part);
        let reading = timer.reading(countdown);
        TimerView {
            count: Lit {
                value: timer.count.as_str(),
                ink: if has_knob && cursor.is_none() && !timer.is_running {
                    Ink::Cyan
                } else {
                    Ink::Grey
                },
            },
            reading: Lit {
                value: reading,
                ink: match (reading.is_over, has_knob, timer.is_begun()) {
                    (true, ..) => Ink::Black,
                    (false, true, _) => Ink::Cyan,
                    (false, false, true) => Ink::White,
                    (false, false, false) => Ink::Grey,
                },
            },
            is_dark: timer.is_dark(countdown),
            cursor,
            look: if has_knob { Look::Framed } else { Look::Plain },
        }
    }
}
