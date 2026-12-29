//! What stands below the active frequency for navigation in the place of the standby, and what
//! the knob does with it.

use sim3x_lines::Refused;

use crate::memory::Function;
use crate::messages::Message;
use crate::navigation::is_range;
use crate::place::Focus;
use crate::radio::SecondRadio;
use crate::timer::{Count, Part, Setting, Timer};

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
    /// Whatever else is chosen puts the timer out ("Customize Pilot Settings"), so none runs
    /// that nobody sees; that it is cleared by that is assumed.
    pub(crate) fn choose(&mut self, function: Function) {
        self.memory.function = function;
        if function != Function::Timer {
            self.session.timer = Timer::default();
        }
        let has_work = match function {
            Function::Standby => false,
            Function::Cdi => is_range(self.memory.nav.channels.active),
            Function::Timer => true,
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
            Function::Timer => return self.turn_timer(clicks, is_outer),
            Function::Standby => return Err(Refused::KeyInhibited),
        }
        Ok(())
    }

    /// The outer part turns between the two types, the inner one begins to set the countdown,
    /// and while that is being set both work on it (190-02766-02, "View Timers" and "Set
    /// Countdown Time via Control Knob"). That a timer has to stand still for either is
    /// assumed, and so is that the first click of the inner one only brings the cursor.
    fn turn_timer(&mut self, clicks: i32, is_outer: bool) -> Result<(), Refused> {
        let timer = &mut self.session.timer;
        if timer.setting.is_some() {
            timer.set(clicks, is_outer);
        } else if timer.is_running || (!is_outer && timer.count == Count::Up) {
            return Err(Refused::KeyInhibited);
        } else if is_outer {
            timer.turn_type(clicks);
        } else {
            timer.setting = Some(Setting {
                time: self.memory.countdown,
                part: Part::Minutes,
            });
        }
        Ok(())
    }

    /// Whether the timer can be started. A countdown from zero has nothing to count; that is
    /// assumed.
    pub(crate) const fn starts_timer(&self) -> bool {
        matches!(self.session.timer.count, Count::Up) || self.memory.countdown.get() > 0
    }

    /// The countdown that was being set is taken over. Whether there was one.
    pub(crate) fn enter_countdown(&mut self) -> bool {
        let Some(setting) = self.session.timer.setting else {
            return false;
        };
        self.memory.countdown = setting.time;
        self.session.timer.reset();
        true
    }

    /// `step_s` go by for the timer. The crew is told when a countdown is over (190-02766-02,
    /// "Pilot Specified Advisories").
    pub(crate) fn run_timer(&mut self, step_s: f64) {
        if self.session.timer.pass(step_s, self.memory.countdown) {
            self.session.inbox.add(Message::TimeIsUp);
        }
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
