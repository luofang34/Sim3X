//! The autopilot's servos at the controls of X-Plane's aircraft, and the push of envelope
//! protection.

use sim3x_avionics::sensed::{Sensed, Servos as Report, Yoke};
use sim3x_avionics::suite::afcs::ServoCommands;
use sim3x_servos::{Controls as Moved, Gains, Protection, Servos as Law};

use crate::datarefs::{OVERRIDE, SERVO_PITCH, SERVO_ROLL, TRIM};
use crate::record::Record;
use crate::wire::set;

/// While its motor runs the trim is reckoned from what was sent last, since X-Plane tells of
/// it a frame or two later; unless it is farther from that than this, and was put elsewhere.
const TRIM_APART: f64 = 0.02;

/// What the servos hold of X-Plane's controls, right and nose up positive, and where the trim
/// is to stand.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Controls {
    /// What the roll servo adds to the ailerons, if the servos have hold of the controls.
    pub roll: f64,
    /// What the pitch servo adds to the elevator.
    pub pitch: f64,
    /// Where the trim is to go. Nothing while its motor stands still, so that the pilot can
    /// turn the wheel.
    pub trim: Option<f64>,
    /// The servos are engaged or push, and not the trim motor alone.
    pub engaged: bool,
}

impl Controls {
    /// The datagrams that put them there.
    #[must_use]
    pub fn datagrams(self) -> Vec<Vec<u8>> {
        let mut datagrams = if self.engaged {
            // The servos' places come first, so that none they had before is flown.
            vec![
                set(SERVO_ROLL, self.roll as f32),
                set(SERVO_PITCH, self.pitch as f32),
                set(OVERRIDE, 1.0),
            ]
        } else {
            Self::release()
        };
        datagrams.extend(self.trim.map(|trim| set(TRIM, trim as f32)));
        datagrams
    }

    /// The datagrams that take the servos off the controls. The trim stays where it is.
    #[must_use]
    pub fn release() -> Vec<Vec<u8>> {
        vec![
            set(OVERRIDE, 0.0),
            set(SERVO_ROLL, 0.0),
            set(SERVO_PITCH, 0.0),
        ]
    }
}

/// The pitch and roll servos and the pitch trim motor.
#[derive(Debug, Clone, PartialEq)]
pub struct Servos {
    law: Law,
    protection: Protection,
    /// Where the trim was sent last.
    trim: Option<f64>,
}

impl Default for Servos {
    fn default() -> Self {
        Self {
            law: Law::new(Gains::LIGHT_AIRCRAFT),
            protection: Protection::new(Gains::LIGHT_AIRCRAFT),
            trim: None,
        }
    }
}

impl Servos {
    /// Moves the controls of `record` for `dt_s` as the avionics that read `sensed` ask, or as
    /// the yoke's trim switch does. While neither moves any there is nothing to send, and the
    /// pilot has them alone. Envelope protection adds its push to the hand of the pilot, who
    /// keeps the rest of the travel; the yoke's disconnect button ends that too.
    pub fn drive(
        &mut self,
        asked: &ServoCommands,
        yoke: Yoke,
        (sensed, record): (&Sensed, &Record),
        dt_s: f64,
    ) -> Option<Controls> {
        let held = |path| {
            let number = record.number(path).filter(|_| record.has_servos());
            number.unwrap_or_default()
        };
        let is = record.number(TRIM)?;
        let sent = self.trim.filter(|sent| (sent - is).abs() <= TRIM_APART);
        let stand = Moved {
            roll: held(SERVO_ROLL),
            pitch: held(SERVO_PITCH),
            trim: sent.unwrap_or(is),
        };
        let moved = self.law.drive(asked, yoke, (sensed, stand), dt_s);
        self.trim = moved
            .map(|moved| moved.trim)
            .filter(|trim| *trim != stand.trim);
        let follows = asked.follow.is_some() && sensed.attitude.is_some();
        if let Some(moved) = moved.filter(|_| follows) {
            self.protection = Protection::new(Gains::LIGHT_AIRCRAFT);
            return Some(Controls {
                roll: moved.roll,
                pitch: moved.pitch,
                trim: self.trim,
                engaged: true,
            });
        }
        let push = if yoke.disconnect {
            None
        } else {
            self.protection.push(&asked.push, sensed, dt_s)
        };
        let [roll, pitch] = push.unwrap_or_default();
        (moved.is_some() || push.is_some()).then_some(Controls {
            roll,
            pitch,
            trim: self.trim,
            engaged: push.is_some(),
        })
    }

    /// What the servos tell the avionics.
    #[must_use]
    pub fn report(&self, yoke: Yoke) -> Report {
        self.law.report(yoke)
    }
}
