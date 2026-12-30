//! Keys that do something else when they are held.

use std::time::Duration;

use sim_glass::{Gesture, TouchTracker, UnitInput};

use sim3x_avionics::Suite;
use sim3x_avionics::aircraft::GlideControl;
use sim3x_avionics::command::Command;
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::suite::DisplayPower;
use sim3x_avionics::suite::configuration::ConfigurationCommand;
use sim3x_avionics::suite::emergency_glide::GlideCommand;

use crate::face::HOLD_FOR_HELP;

use super::act::{Act, PlanWindow, Popup};
use super::{DisplayUnit, Key};

/// What `input` does to a display that shows nothing. The key that is held as power comes on
/// has it begin with its configuration mode (190-01115-01 Rev. BA, sec. 31.2). It may come at
/// any moment of the start, for a single hand has to close the switch first.
pub(super) fn while_dark(input: &UnitInput<Key>, suite: &Suite) -> Option<Command> {
    let starts = matches!(suite.status.display, DisplayPower::Starting { .. });
    let asked = starts && *input == UnitInput::HoldKey(Key::Menu);
    asked.then_some(Command::Configure(ConfigurationCommand::Enter))
}

impl DisplayUnit {
    pub(super) fn hold(&mut self, key: Key, suite: &Suite, db: &dyn NavDb, out: &mut Vec<Command>) {
        let state = &mut self.state;
        match key {
            Key::Menu if state.starting && !self.configuring => {
                out.push(Command::Configure(ConfigurationCommand::Enter));
            }
            Key::Menu => self.screenshot = suite.settings.display.screenshots,
            // The start-up page is left with its button and with any key, held or not.
            _ if self.configuring => self.key(key, suite, db, out),
            Key::Back if !state.starting => state.toggle_split(),
            Key::Nearest if !state.starting => {
                state.popups.clear();
                state.open(Popup::Emergency);
            }
            Key::DirectTo if suite.can_begin_glide() => {
                out.push(Command::EmergencyGlide(GlideCommand::Activate));
            }
            _ => self.key(key, suite, db, out),
        }
    }

    /// Notes when a finger goes down on the key of the external navigator that begins an
    /// emergency glide when it is held.
    pub(super) fn press_navigator(&mut self, gesture: Gesture, suite: &Suite, now: Duration) {
        self.navigator_key = None;
        let Gesture::Down(at) = gesture else { return };
        let navigator = Popup::Plan(PlanWindow::Navigator);
        let there = self.state.popups.last() == Some(&navigator);
        let asked_there = suite.aircraft.navigators.emergency_glide == GlideControl::Keys;
        let mut under = self.hits.iter().rev();
        let under = under.find(|hit| hit.rect.contains(at));
        let on_key = under.is_some_and(|hit| hit.action == Act::Open(Popup::Direct));
        self.navigator_key = (there && asked_there && on_key).then_some(now);
    }

    /// What the finger that still rests on the display has asked for by `now`.
    pub fn held(&mut self, now: Duration) -> Option<Command> {
        let since = self.navigator_key?;
        if now.saturating_sub(since) < HOLD_FOR_HELP {
            return None;
        }
        self.navigator_key = None;
        // The finger does nothing more when it lifts.
        self.touch = TouchTracker::default();
        Some(Command::EmergencyGlide(GlideCommand::NavigatorKey))
    }
}
