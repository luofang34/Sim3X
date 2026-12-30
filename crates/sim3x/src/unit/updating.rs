//! The page that updates the databases: when it comes up by itself, and how it is left.

use sim3x_avionics::Suite;
use sim3x_avionics::aircraft::StartupExtent;
use sim3x_avionics::command::Command;
use sim3x_avionics::suite::alerts::AlertLevel;
use sim3x_avionics::suite::updates::{DatabaseCommand, Updates};

use super::act::{Act, Popup, Tool};
use super::host::Host;
use super::state::State;
use super::{DisplayUnit, Key};

const PAGE: Popup = Popup::Tool(Tool::UpdateDatabases);

impl State {
    /// As power comes on the page is up when the card has databases, until the crew is through
    /// with it. When something was installed the display starts again with the avionics.
    pub(super) fn follow_start(&mut self, suite: &Suite) {
        self.follow_updates(&suite.updates);
        // Beside the instruments the knob of the page rests on the button that leaves it.
        let beside = suite.aircraft.startup == StartupExtent::Half;
        if self.starting && beside && self.popups.is_empty() {
            self.focus.get_or_insert(0);
        }
    }

    fn follow_updates(&mut self, updates: &Updates) {
        if updates.restart {
            self.start_again();
        } else if self.starting {
            let up = self.popups.contains(&PAGE);
            if updates.waiting && !up {
                self.open(PAGE);
            } else if up && !updates.waiting {
                self.popups.clear();
                self.fresh_popup();
            }
        }
    }

    /// Forgets everything but what the host draws.
    fn start_again(&mut self) {
        let host = std::mem::replace(&mut self.host, Host::new());
        *self = Self::new();
        self.host = host;
    }
}

impl DisplayUnit {
    /// The region the knob is on. As the page of the databases comes up that is the button
    /// Update All, so that a press of the knob is all it takes.
    pub(super) fn on_knob(&self) -> Option<usize> {
        let all = Act::Send(Command::Databases(DatabaseCommand::UpdateAll));
        let focus = self.state.focus;
        let update = || self.focusable().position(|hit| hit.action == all);
        // In the configuration mode the cursor is always on something.
        let typing = matches!(self.state.popups.last(), Some(Popup::Pad(_)));
        let first = (self.configuring && !typing).then_some(0);
        focus
            .or_else(update)
            .or(first)
            .or_else(|| self.on_waypoint())
    }

    /// Takes `key` if the page is up before the display is in use. Only BACK does something
    /// there: it closes the question, and then the page. Over a start-up page beside the
    /// instruments BACK answers a warning and closes a window before it leaves that page.
    pub(super) fn key_at_power_on(
        &mut self,
        key: Key,
        suite: &Suite,
        out: &mut Vec<Command>,
    ) -> bool {
        if !self.state.starting {
            return false;
        }
        let back = key == Key::Back;
        if self.state.popups.contains(&PAGE) {
            if back {
                self.leave_window(suite, out);
            }
            return true;
        }
        let beside = suite.aircraft.startup == StartupExtent::Half;
        let mut alerts = suite.alerts.crew.iter();
        let warned = alerts.any(|it| it.level == AlertLevel::Warning && !it.acknowledged);
        let first = back && beside && (warned || !self.state.popups.is_empty());
        if first {
            self.back(suite, out);
        }
        first
    }

    /// Closes the window on top.
    pub(super) fn leave_window(&mut self, suite: &Suite, out: &mut Vec<Command>) {
        if !self.leave_updates(suite, out) {
            self.state.close();
        }
    }

    /// Leaves the page if it is on top. What was installed is used from the next start of the
    /// unit on, which this asks for.
    fn leave_updates(&mut self, suite: &Suite, out: &mut Vec<Command>) -> bool {
        if self.state.popups.last() != Some(&PAGE) {
            return false;
        }
        let updates = &suite.updates;
        let finish = Command::Databases(DatabaseCommand::Finish);
        match (updates.left(), self.state.starting) {
            (0, _) if updates.has_installed() => {
                out.push(finish);
                // The avionics may be gone before they can tell this display to.
                self.state.start_again();
            }
            (0, true) => out.push(finish),
            // The page says to wait.
            (_, true) => {}
            // What is being copied goes on without it.
            (_, false) => self.state.close(),
        }
        true
    }
}
