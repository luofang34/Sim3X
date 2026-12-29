//! What stands below the active frequency for navigation in the place of the standby, and what
//! the knob does with it.

use sim3x_lines::Refused;

use crate::memory::Function;
use crate::navigation::is_range;
use crate::place::Focus;
use crate::radio::SecondRadio;

impl SecondRadio {
    /// Whether the knob can be given to what was chosen for that place. It is for nothing at a
    /// course that somebody else tells.
    pub(crate) const fn function_takes_knob(&self) -> bool {
        match self.memory.function {
            Function::Standby => false,
            Function::Cdi => self.turns_course(),
            Function::Timer => true,
        }
    }

    /// The knob goes round: speech, the needle or the timer if one is shown, navigation.
    pub(crate) const fn pass_knob_on(&mut self) {
        self.session.com_turned.end();
        self.session.nav_turned.end();
        self.session.focus = match self.session.focus {
            Focus::Com if self.function_takes_knob() => Focus::Function,
            Focus::Com | Focus::Function => Focus::Nav,
            Focus::Nav | Focus::NavVolume => Focus::Com,
        };
    }

    /// `function` is chosen in the menu. One that wants something of the crew has the knob from
    /// the start (190-02766-02, "Customize Display Layout"): the course does unless the channel
    /// is one of a localizer. The page is left by hand as with every other choice of the menu.
    pub(crate) const fn choose(&mut self, function: Function) {
        self.memory.function = function;
        let has_work = match function {
            Function::Standby | Function::Timer => false,
            Function::Cdi => is_range(self.memory.nav.channels.active),
        };
        self.session.focus = match self.session.focus {
            _ if has_work && self.function_takes_knob() => Focus::Function,
            Focus::Function => Focus::Com,
            focus => focus,
        };
    }

    /// Either part of the double knob goes by `clicks` while what is shown there has it.
    pub(crate) fn turn_function(&mut self, clicks: i32, is_outer: bool) -> Result<(), Refused> {
        match self.memory.function {
            Function::Cdi => self.turn_course(clicks, is_outer),
            // The timer comes with a later stage.
            Function::Standby | Function::Timer => return Err(Refused::KeyInhibited),
        }
        Ok(())
    }

    /// The course straight to the station is selected.
    pub(crate) fn go_direct(&mut self) -> Result<(), Refused> {
        self.memory.course = self.direct_course().ok_or(Refused::KeyInhibited)?;
        Ok(())
    }

    /// What was told since the last step holds for the place too.
    pub(crate) const fn settle_function(&mut self) {
        self.follow_course();
        if matches!(self.session.focus, Focus::Function) && !self.function_takes_knob() {
            self.session.focus = Focus::Com;
        }
    }
}
