//! The hands on the panel, in the window or in the cockpit it is built into.

use std::time::Duration;

use sim_glass::{Point, TouchPhase, pt};
use sim3x::face::{FACE_PX, Handle, Move, SCREEN, Worked};
use sim3x_avionics::command::Command;
use sim3x_avionics::suite::DisplayPower;
use sim3x_avionics::suite::afcs::AfcsKey;
use sim3x_avionics::suite::emergency_glide::GlideCommand;
use web_time::Instant;

use super::{Panel, Shown};
use crate::crew::CrewAction;

impl Panel {
    /// Whether a finger is the panel's: it goes down on it, or did.
    #[must_use]
    pub fn takes(&self, id: u32, phase: TouchPhase, at_px: [f64; 2]) -> bool {
        if phase == TouchPhase::Down {
            return self.covers(at_px);
        }
        self.face.holds(id)
    }

    /// Whether a pixel of the window is on the panel.
    #[must_use]
    pub fn covers(&self, at_px: [f64; 2]) -> bool {
        let Point { x, y } = self.placement.on_face(at_px);
        let [width, height] = FACE_PX.map(|px| px as f32);
        (0.0..width).contains(&x) && (0.0..height).contains(&y)
    }

    /// Takes a finger, or the mouse with its button down, at a pixel of the window.
    pub fn finger(
        &mut self,
        id: u32,
        phase: TouchPhase,
        at_px: [f64; 2],
        shown: Shown<'_>,
    ) -> Vec<CrewAction> {
        let at = self.placement.on_face(at_px);
        let now = self.now();
        let worked = self.face.finger(id, phase, at, now);
        self.work(worked, now, shown)
    }

    /// Takes a [finger](Self::finger) of which it is known `when` it did what it did, however
    /// late this is called. A key that was held long enough until then counts as held.
    pub fn finger_when(
        &mut self,
        id: u32,
        (phase, when): (TouchPhase, Instant),
        at_px: [f64; 2],
        shown: Shown<'_>,
    ) -> Vec<CrewAction> {
        let now = when.saturating_duration_since(self.clock);
        let mut asked = self.held_until(now, shown);
        let at = self.placement.on_face(at_px);
        let worked = self.face.finger(id, phase, at, now);
        asked.extend(self.work(worked, now, shown));
        asked
    }

    /// Takes a finger on the screen where it is built into a cockpit, at a pixel of its picture.
    /// One that slides off goes on beside it.
    pub fn finger_on_screen(
        &mut self,
        id: u32,
        phase: TouchPhase,
        [x, y]: [f64; 2],
        shown: Shown<'_>,
    ) -> Vec<CrewAction> {
        let [width, height] = self.screen_view.size().map(f64::from);
        let at = pt(
            SCREEN.x + (x / width) as f32 * SCREEN.w,
            SCREEN.y + (y / height) as f32 * SCREEN.h,
        );
        let now = self.now();
        let worked = self.face.finger(id, phase, at, now);
        self.work(worked, now, shown)
    }

    /// Moves a knob or a key as a hand in the cockpit did where it is built in.
    pub fn move_handle(&mut self, handle: Handle, how: Move, shown: Shown<'_>) -> Vec<CrewAction> {
        let now = self.now();
        let worked = self.face.move_handle(handle, how, now);
        self.work(worked, now, shown)
    }

    /// Ends every finger on the panel, for a host that shows it no longer where they are and does
    /// not hear of them any more. The hands on what a cockpit has built in stay.
    pub fn fingers_off(&mut self, shown: Shown<'_>) -> Vec<CrewAction> {
        let now = self.now();
        let mut asked = Vec::new();
        for worked in self.face.fingers_off(now) {
            asked.extend(self.work(Some(worked), now, shown));
        }
        asked
    }

    /// Turns the knob or the wheel under a pixel of the window by `rows` of the mouse
    /// wheel, away from the hand positive.
    pub fn scroll(&mut self, at_px: [f64; 2], rows: f64, shown: Shown<'_>) -> Vec<CrewAction> {
        self.wheel_owed += rows;
        let whole = self.wheel_owed.trunc();
        self.wheel_owed -= whole;
        if whole == 0.0 {
            return Vec::new();
        }
        let worked = self
            .face
            .scroll(self.placement.on_face(at_px), whole as i32);
        self.work(worked, self.now(), shown)
    }

    /// What a key asks for that has just been held long enough to count as held.
    pub fn held(&mut self, shown: Shown<'_>) -> Vec<CrewAction> {
        self.held_until(self.now(), shown)
    }

    fn held_until(&mut self, now: Duration, shown: Shown<'_>) -> Vec<CrewAction> {
        // A key that is held as power comes counts from then on: a display without it takes
        // nothing, and nobody would hear of the key again.
        let is_off = shown.0.status.display == DisplayPower::Off;
        let worked = if is_off { None } else { self.face.held(now) };
        let mut asked = self.work(worked, now, shown);
        let on_screen = self.display.held(now);
        asked.extend(on_screen.map(CrewAction::Command));
        asked
    }

    pub(super) fn work(
        &mut self,
        worked: Option<Worked>,
        now: Duration,
        (suite, database): Shown<'_>,
    ) -> Vec<CrewAction> {
        let commands = match worked {
            None => return Vec::new(),
            Some(Worked::Autopilot(key)) => vec![Command::Afcs(key)],
            Some(Worked::Select(select)) => vec![Command::Select(select)],
            Some(Worked::Glide) => vec![Command::EmergencyGlide(GlideCommand::Switch)],
            Some(Worked::Restart) => vec![Command::RestartDisplay],
            Some(Worked::Disconnect(held)) => {
                let off = held.then_some(CrewAction::Command(Command::Afcs(AfcsKey::Disconnect)));
                self.yoke.disconnect = held;
                let hold = CrewAction::Hold(self.yoke);
                return off.into_iter().chain([hold]).collect();
            }
            Some(Worked::Trim(trim)) => {
                self.yoke.trim = trim;
                return vec![CrewAction::Hold(self.yoke)];
            }
            Some(Worked::Display(input)) => self.display.handle(&input, suite, database, now),
        };
        commands.into_iter().map(CrewAction::Command).collect()
    }
}
