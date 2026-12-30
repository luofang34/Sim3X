//! The autopilot's servos at FlightGear's ailerons, elevator and trims.
//!
//! The pilot's hand and a line sent here write to the same ailerons and elevator, and the
//! later one stands. That is right while the autopilot has them. Envelope protection only pushes
//! against the hand, so it works through the trims of both, which the aircraft adds. What it
//! adds is taken back when it ends, and the trims are where the pilot had them.

use sim3x_avionics::sensed::{Sensed, Servos as Report, Yoke};
use sim3x_avionics::suite::afcs::ServoCommands;
use sim3x_servos::{Controls as Stand, Gains, Protection, Servos as Law};

use crate::protocol::{Record, line};

/// FlightGear shows the trims as they were some lines ago. This close to where they are sent
/// they are there: the motor moves them less in that time.
const THERE_WITHIN: f64 = 0.005;

/// Where FlightGear's controls are to stand: 1 is the right aileron up, the elevator down
/// and the trims the same.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Controls {
    /// The ailerons.
    pub aileron: f64,
    /// The elevator.
    pub elevator: f64,
    /// The aileron trim.
    pub aileron_trim: f64,
    /// The elevator trim.
    pub trim: f64,
}

impl Controls {
    /// The controls as `record` has them.
    #[must_use]
    pub fn of(record: &Record) -> Self {
        let at = |name: &str| {
            let path = format!("/controls/flight/{name}");
            record.number(&path).unwrap_or_default()
        };
        Self {
            aileron: at("aileron"),
            elevator: at("elevator"),
            aileron_trim: at("aileron-trim"),
            trim: at("elevator-trim"),
        }
    }

    const fn trims(&self) -> [f64; 2] {
        [self.aileron_trim, self.trim]
    }

    const fn with_trims(self, [aileron_trim, trim]: [f64; 2]) -> Self {
        Self {
            aileron_trim,
            trim,
            ..self
        }
    }
}

/// What is sent to FlightGear.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Moved {
    /// The servos have all controls.
    All(Controls),
    /// The trims only: the pilot has the ailerons and the elevator.
    Trims(Controls),
}

impl Moved {
    /// The line that puts them there. FlightGear leaves alone what a short line does not
    /// reach.
    #[must_use]
    pub fn line(self) -> String {
        match self {
            Self::All(to) => line(&[to.aileron_trim, to.trim, to.aileron, to.elevator]),
            Self::Trims(to) => line(&to.trims()),
        }
    }
}

/// The pitch and roll servos and the pitch trim motor.
#[derive(Debug, Clone, PartialEq)]
pub struct Servos {
    law: Law,
    protection: Protection,
    push: Option<Pushing>,
}

/// Envelope protection at the trims.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Pushing {
    /// Where the trims stand without it.
    from: [f64; 2],
    /// What it adds to them.
    adds: [f64; 2],
    /// It is over. The trims are sent back until FlightGear shows them there.
    over: bool,
}

impl Pushing {
    /// Nothing of it is left but the trims, which are to stand at `from`.
    fn ended_at(from: [f64; 2]) -> Self {
        Self {
            from,
            over: true,
            ..Self::default()
        }
    }
}

impl Default for Servos {
    fn default() -> Self {
        Self {
            law: Law::new(Gains::LIGHT_AIRCRAFT),
            protection: Protection::new(Gains::LIGHT_AIRCRAFT),
            push: None,
        }
    }
}

impl Servos {
    /// Moves the `controls` for `dt_s` as the avionics that read `sensed` ask, or as the
    /// yoke's trim switch does. While neither moves any there is nothing to send, and the
    /// pilot has them. The yoke's disconnect button takes the power from the servos and the
    /// trim motor for as long as it is held, whatever is asked, and the switch is dead while
    /// the autopilot or the trim motor has failed.
    pub fn drive(
        &mut self,
        asked: &ServoCommands,
        yoke: Yoke,
        (sensed, controls): (&Sensed, Controls),
        dt_s: f64,
    ) -> Option<Moved> {
        let mut controls = self.without_push(controls);
        // The autopilot takes the controls over with what protection has added.
        let [aileron, elevator] = self.push.map_or([0.0; 2], |push| push.adds);
        let stand = Stand {
            roll: controls.aileron + aileron,
            pitch: -(controls.elevator + elevator),
            trim: -controls.trim,
        };
        let moved = self.law.drive(asked, yoke, (sensed, stand), dt_s);
        if let Some(moved) = moved {
            controls.trim = -moved.trim;
            if asked.follow.is_some() && sensed.attitude.is_some() && dt_s > 0.0 {
                controls.aileron = moved.roll;
                controls.elevator = -moved.pitch;
                self.end_push(controls.trims());
                return Some(Moved::All(controls));
            }
        }
        let push = if yoke.disconnect {
            None
        } else {
            self.protection.push(&asked.push, sensed, dt_s)
        };
        if let Some([roll, pitch]) = push {
            let [from, adds] = [controls.trims(), [roll, -pitch]];
            self.push = Some(Pushing {
                from,
                adds,
                over: false,
            });
            let [[aileron, elevator], [adds_aileron, adds_elevator]] = [from, adds];
            let pushed = [aileron + adds_aileron, elevator + adds_elevator];
            let pushed = pushed.map(|trim| trim.clamp(-1.0, 1.0));
            return Some(Moved::Trims(controls.with_trims(pushed)));
        }
        self.end_push(controls.trims());
        (moved.is_some() || self.push.is_some()).then_some(Moved::Trims(controls))
    }

    /// Lets go of the controls, as also after a time in which nothing was heard of the
    /// aircraft. What protection has added to the trims is still to be taken back.
    pub fn rest(&mut self) {
        let push = self.push.map(|push| Pushing::ended_at(push.from));
        *self = Self {
            push,
            ..Self::default()
        };
    }

    /// Lets go for good. What is still to be sent for it: the trims without what protection has
    /// added.
    #[must_use]
    pub fn let_go(&mut self) -> Option<Moved> {
        let push = self.push.take();
        *self = Self::default();
        push.map(|push| Moved::Trims(Controls::default().with_trims(push.from)))
    }

    /// Ends a push, if there is one, with the trims to stand at `from`.
    fn end_push(&mut self, from: [f64; 2]) {
        self.push = self.push.map(|_| Pushing::ended_at(from));
        self.protection = Protection::new(Gains::LIGHT_AIRCRAFT);
    }

    /// The `controls` as they stand without what protection has added.
    fn without_push(&mut self, controls: Controls) -> Controls {
        let Some(push) = self.push else {
            return controls;
        };
        let mut trims = push.from.into_iter().zip(controls.trims());
        if push.over && trims.all(|(from, shown)| (from - shown).abs() < THERE_WITHIN) {
            self.push = None;
            return controls;
        }
        controls.with_trims(push.from)
    }

    /// What the servos tell the avionics.
    #[must_use]
    pub fn report(&self, yoke: Yoke) -> Report {
        self.law.report(yoke)
    }
}
