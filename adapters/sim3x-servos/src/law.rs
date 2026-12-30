//! Thin adapter over [`avionics_servos::Servos`] converting Sim3X's `Sensed`/`ServoCommands`
//! and variable `dt_s` into `avionics-servos`' fixed 20 ms (`STEP`) clock.

use core::time::Duration;

use avionics_afcs::demand::{ServoDemand, TrimDemand};
use avionics_base::readings::{
    AirData, Airframe, Attitude, Knots, Message, Range, Reading, TrimWay, UnitKind,
    Yoke as CoreYoke,
};
use avionics_base::time::{STEP, Time};
use avionics_servos::{
    CheckedGains, Controls as CoreControls, Gains as CoreGains, Seen, Servos as CoreServos,
};
use sim3x_avionics::sensed::{Sensed, Servos as Report, Yoke};
use sim3x_avionics::suite::afcs::ServoCommands;

/// Largest share of a control that the servos take against the pilot.
const GREATEST_PUSH: f64 = 0.45;
/// Averaging window of the steady effort seen by the pitch trim motor, seconds.
const EFFORT_OVER_S: f64 = 1.5;
/// Speed-scaling bounds inherited from the original Sim3X servo law.
const BY_SPEED: [f64; 2] = [0.4, 2.5];
/// Maximum `STEP` ticks run in a single frame call (2.0 s at 50 Hz).
const MAX_SUBSTEPS: u32 = 100;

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

    pub(crate) fn checked(self, push_limit: f64) -> Option<CheckedGains> {
        CoreGains {
            at_kt: self.at_kt,
            by_speed: BY_SPEED,
            roll_rate: self.roll_rate,
            pitch_rate: self.pitch_rate,
            roll: self.roll,
            pitch: self.pitch,
            most: self.most,
            greatest_push: GREATEST_PUSH,
            push_limit,
            steady_over_s: EFFORT_OVER_S,
            trim_between: self.trim_between,
            trim_per_s: self.trim_per_s,
            switch_per_s: self.switch_per_s,
        }
        .checked()
        .ok()
    }
}

/// Converts a Sim3X `Yoke` into the core reading shape.
pub(crate) fn core_yoke(yoke: Yoke) -> CoreYoke {
    CoreYoke {
        disconnect: Reading::told(yoke.disconnect),
        steering: Reading::no_data(),
        go_around: Reading::no_data(),
        trim: Reading::no_data(),
    }
}

/// Converts a Sim3X `ServoCommands` and `Yoke` into an `avionics_afcs::demand::ServoDemand`.
pub(crate) fn core_demand(asked: &ServoCommands, yoke: Yoke) -> ServoDemand {
    let trim = match yoke.trim {
        _ if asked.trim_dead => TrimDemand::Off,
        1.. => TrimDemand::ByHand {
            way: TrimWay::NoseUp,
            rate: 1.0,
        },
        ..=-1 => TrimDemand::ByHand {
            way: TrimWay::NoseDown,
            rate: 1.0,
        },
        0 if asked.auto_trim_dead => TrimDemand::Off,
        0 => TrimDemand::Automatic,
    };
    ServoDemand {
        power: !yoke.disconnect,
        follow: asked.follow,
        push: asked.push,
        trim,
        ..ServoDemand::default()
    }
}

/// Builds a timestamped `Seen` from Sim3X `Sensed`.
pub(crate) fn core_seen(now: Time, sensed: &Sensed) -> Seen {
    let deg_range = Range::new(-180.0, 180.0);
    let attitude = sensed.attitude.zip(deg_range).map(|(att, range)| {
        let value = Attitude {
            bank: Reading::measured(att.roll_deg, range),
            pitch: Reading::measured(att.pitch_deg, range),
            ..Attitude::default()
        };
        Message::measured(now, UnitKind::Attitude, 1, value)
    });
    let kt_range = Range::new(0.0, 1_000.0);
    let air = sensed.air.zip(kt_range).map(|(data, range)| {
        let value = AirData {
            airspeed: Reading::<Knots>::measured(data.ias_kt, range),
            ..AirData::default()
        };
        Message::measured(now, UnitKind::AirData, 1, value)
    });
    let frame = Airframe {
        on_ground: Reading::told(sensed.on_ground),
        ..Airframe::default()
    };
    Seen {
        now,
        attitude,
        air,
        airframe: Some(Message::measured(now, UnitKind::Airframe, 1, frame)),
    }
}

/// Linearly interpolates `sensed.attitude` between `prev` and `sensed.attitude` at fraction `t`.
fn at_fraction(sensed: &Sensed, prev: Option<[f64; 2]>, t: f64) -> Sensed {
    let (Some(mut att), Some([r0, p0])) = (sensed.attitude, prev) else {
        return sensed.clone();
    };
    att.roll_deg = r0 + (att.roll_deg - r0) * t;
    att.pitch_deg = p0 + (att.pitch_deg - p0) * t;
    Sensed {
        attitude: Some(att),
        ..sensed.clone()
    }
}

/// Adapts variable frame deltas (`dt_s`) to `avionics-servos`' fixed 20 ms (`STEP`) clock.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Stepper {
    now: Time,
    owed: Duration,
    primed: bool,
}

impl Default for Stepper {
    fn default() -> Self {
        Self {
            now: Time::START,
            owed: Duration::ZERO,
            primed: false,
        }
    }
}

impl Stepper {
    /// Accumulates `dt_s` and returns the number of `STEP` ticks to execute now, or `None` if
    /// `dt_s` is non-positive / non-finite.
    pub(crate) fn frame(&mut self, dt_s: f64) -> Option<u32> {
        let dt = (dt_s.is_finite() && dt_s > 0.0)
            .then(|| Duration::try_from_secs_f64(dt_s).ok())
            .flatten()
            .filter(|dt| !dt.is_zero())?;
        self.owed = self.owed.saturating_add(dt);
        let count = u32::try_from(self.owed.as_micros() / STEP.as_micros()).unwrap_or(MAX_SUBSTEPS);
        if count > MAX_SUBSTEPS {
            self.owed = Duration::ZERO;
            return Some(1);
        }
        let used = STEP.saturating_mul(count);
        self.owed = self.owed.saturating_sub(used);
        Some(count)
    }

    /// Runs `tick` once at `Time::START` to prime the clock (if not yet primed), then `count`
    /// times spaced by `STEP`, passing `(now, fraction)` for smooth interpolation across substeps.
    pub(crate) fn run<T>(
        &mut self,
        count: u32,
        mut tick: impl FnMut(Time, f64) -> Option<T>,
    ) -> Option<T> {
        let mut last = None;
        if !self.primed {
            last = tick(self.now, 0.0);
            self.primed = true;
        }
        let denom = f64::from(count.max(1));
        for step in 1..=count {
            self.now = self.now.after(STEP);
            last = tick(self.now, f64::from(step) / denom);
        }
        last
    }
}

/// The pitch and roll servos and the pitch trim motor.
#[derive(Debug, Clone, PartialEq)]
pub struct Servos {
    gains: Gains,
    core: Option<CoreServos>,
    stepper: Stepper,
    last_att: Option<[f64; 2]>,
    last: Option<Controls>,
}

impl Servos {
    /// Servos that hold nothing yet.
    #[must_use]
    pub fn new(gains: Gains) -> Self {
        Self {
            gains,
            core: gains.checked(1.0).map(CoreServos::new),
            stepper: Stepper::default(),
            last_att: None,
            last: None,
        }
    }

    /// Moves the `controls` for `dt_s` as the avionics that read `sensed` ask, or as the
    /// yoke's trim switch does.
    pub fn drive(
        &mut self,
        asked: &ServoCommands,
        yoke: Yoke,
        (sensed, controls): (&Sensed, Controls),
        dt_s: f64,
    ) -> Option<Controls> {
        let core = self.core.as_mut()?;
        if yoke.disconnect {
            *self = Self::new(self.gains);
            return None;
        }
        let Some(count) = self.stepper.frame(dt_s) else {
            *self = Self::new(self.gains);
            return None;
        };
        if count == 0 {
            return self.last;
        }
        let mut stand = CoreControls {
            roll: controls.roll,
            pitch: controls.pitch,
            trim: controls.trim,
        };
        let demand = core_demand(asked, yoke);
        let core_yoke = core_yoke(yoke);
        let prev = self.last_att;
        let moved = self.stepper.run(count, |now, frac| {
            let sample = at_fraction(sensed, prev, frac);
            let next = core.drive(&demand, &core_yoke, &core_seen(now, &sample), stand)?;
            stand = next;
            Some(next)
        });
        if moved.is_none() {
            self.stepper = Stepper::default();
            self.last_att = None;
        } else {
            self.last_att = sensed.attitude.map(|att| [att.roll_deg, att.pitch_deg]);
        }
        self.last = moved.map(|moved| Controls {
            roll: moved.roll,
            pitch: moved.pitch,
            trim: moved.trim,
        });
        self.last
    }

    /// What the servos tell the avionics.
    #[must_use]
    pub fn report(&self, yoke: Yoke) -> Report {
        let pitch_effort = self.core.as_ref().map_or(0.0, |core| core.efforts()[1]);
        Report {
            available: true,
            unpowered: false,
            disconnect_held: yoke.disconnect,
            pitch_effort,
            trim_switch: yoke.trim != 0,
            trim_failed: false,
        }
    }
}
