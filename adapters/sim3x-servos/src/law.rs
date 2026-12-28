//! The pitch and roll servos and the pitch trim motor.

use sim3x_avionics::sensed::{Sensed, Servos as Report, Yoke};
use sim3x_avionics::suite::afcs::ServoCommands;

/// Where the controls stand, as shares of their travel: right and nose up are positive.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Controls {
    /// The ailerons.
    pub roll: f64,
    /// The elevator.
    pub pitch: f64,
    /// The elevator trim.
    pub trim: f64,
}

/// How strongly the servos work.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gains {
    /// The airspeed they are for, knots: the controls work with the square of the speed.
    pub at_kt: f64,
    /// Rate of roll per degree off the bank asked for, and the fastest, degrees per second.
    pub roll_rate: [f64; 2],
    /// The same in pitch.
    pub pitch_rate: [f64; 2],
    /// Share of the ailerons' travel for each degree per second off that rate, and for each
    /// degree that adds up to.
    pub roll: [f64; 2],
    /// The same for the elevator.
    pub pitch: [f64; 2],
    /// The most the servos hold of either control.
    pub most: f64,
    /// What the elevator holds on average starts the trim motor above the first share and
    /// stops it below the second.
    pub trim_between: [f64; 2],
    /// The speed of the trim motor, full travels per second.
    pub trim_per_s: f64,
    /// Its speed while the trim switch is held.
    pub switch_per_s: f64,
}

impl Gains {
    /// Those for a light aircraft whose full aileron rolls it some 60 degrees a second.
    pub const LIGHT_AIRCRAFT: Self = Self {
        at_kt: 100.0,
        roll_rate: [1.2, 12.0],
        pitch_rate: [0.8, 4.0],
        roll: [0.02, 0.012],
        pitch: [0.03, 0.04],
        most: 0.6,
        trim_between: [0.06, 0.015],
        trim_per_s: 0.03,
        switch_per_s: 0.06,
    };
}

/// The trim motor goes by what the elevator holds on average over this long, seconds.
const EFFORT_OVER_S: f64 = 1.5;

/// The bank and the pitch in a step of the servos.
pub(crate) struct Step {
    pub(crate) is: [f64; 2],
    before: [f64; 2],
    /// More of the control is needed where the air is slower.
    share: f64,
    dt_s: f64,
}

impl Step {
    /// A step of `dt_s` that began at `before`, or in no turn if that is not known. There is
    /// none without an attitude or in no time.
    pub(crate) fn of(
        sensed: &Sensed,
        before: Option<[f64; 2]>,
        gains: &Gains,
        dt_s: f64,
    ) -> Option<Self> {
        let attitude = sensed.attitude.filter(|_| dt_s > 0.0)?;
        let is = [attitude.roll_deg, attitude.pitch_deg];
        let ias_kt = sensed.air.map_or(gains.at_kt, |air| air.ias_kt);
        Some(Self {
            is,
            before: before.unwrap_or(is),
            share: (gains.at_kt / ias_kt.max(1.0)).powi(2).clamp(0.4, 2.5),
            dt_s,
        })
    }

    /// What the ailerons and the elevator need to turn the aircraft `to` a bank and a pitch,
    /// neither beyond its part of `most`. What adds up with time is kept in `held`.
    pub(crate) fn toward(
        &self,
        to: [f64; 2],
        gains: &Gains,
        held: &mut [f64; 2],
        most: [f64; 2],
    ) -> [f64; 2] {
        let mut put = [0.0; 2];
        let turns = self.is.into_iter().zip(self.before).zip(to);
        let works = [
            (gains.roll_rate, gains.roll),
            (gains.pitch_rate, gains.pitch),
        ];
        let servos = held.iter_mut().zip(&mut put).zip(most);
        for ((((is, before), to), works), ((held, put), most)) in turns.zip(works).zip(servos) {
            let ([per_s, fastest], [at_once, with_time]) = works;
            let wanted = ((to - is) * per_s).clamp(-fastest, fastest);
            let off = wanted - (is - before) / self.dt_s;
            *held = (*held + self.share * with_time * off * self.dt_s).clamp(-most, most);
            *put = (*held + self.share * at_once * off).clamp(-most, most);
        }
        put
    }
}

/// The pitch and roll servos and the pitch trim motor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Servos {
    gains: Gains,
    /// What the servos hold of the ailerons and the elevator, while they are engaged.
    held: Option<[f64; 2]>,
    /// The bank and the pitch a step ago.
    before: [f64; 2],
    effort: f64,
    trimming: bool,
}

impl Servos {
    /// Servos that hold nothing yet.
    #[must_use]
    pub fn new(gains: Gains) -> Self {
        Self {
            gains,
            held: None,
            before: [0.0; 2],
            effort: 0.0,
            trimming: false,
        }
    }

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
    ) -> Option<Controls> {
        let gains = self.gains;
        if yoke.disconnect {
            *self = Self::new(gains);
            return None;
        }
        let mut moved = controls;
        let switch = if asked.trim_dead { 0 } else { yoke.trim };
        let switched = f64::from(switch.signum()) * gains.switch_per_s * dt_s;
        moved.trim = (moved.trim + switched).clamp(-1.0, 1.0);
        // They take the controls over where the pilot has them.
        let before = self.held.map(|_| self.before);
        let step = Step::of(sensed, before, &gains, dt_s);
        let Some((step, follow)) = step.zip(asked.follow) else {
            *self = Self::new(gains);
            return (switch != 0).then_some(moved);
        };
        let mut held = self.held.unwrap_or([controls.roll, controls.pitch]);
        let to = [follow.roll_deg, follow.pitch_deg];
        [moved.roll, moved.pitch] = step.toward(to, &gains, &mut held, [gains.most; 2]);
        self.held = Some(held);
        self.before = step.is;
        moved.trim = self.trim(moved, asked.auto_trim_dead, dt_s);
        Some(moved)
    }

    /// Runs the trim motor until the elevator servo holds nothing. While it is `dead` that
    /// servo goes on holding, and what it holds is still told.
    fn trim(&mut self, moved: Controls, dead: bool, dt_s: f64) -> f64 {
        self.effort += (moved.pitch - self.effort) * (dt_s / EFFORT_OVER_S).min(1.0);
        let [from, until] = self.gains.trim_between;
        let bears = if self.trimming { until } else { from };
        self.trimming = !dead && self.effort.abs() > bears;
        let run = if self.trimming {
            self.effort.signum() * self.gains.trim_per_s * dt_s
        } else {
            0.0
        };
        (moved.trim + run).clamp(-1.0, 1.0)
    }

    /// What the servos tell the avionics.
    #[must_use]
    pub fn report(&self, yoke: Yoke) -> Report {
        Report {
            available: true,
            unpowered: false,
            disconnect_held: yoke.disconnect,
            pitch_effort: self.effort / self.gains.most,
            trim_switch: yoke.trim != 0,
            trim_failed: false,
        }
    }
}
