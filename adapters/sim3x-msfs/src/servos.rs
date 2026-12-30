//! The autopilot's servos at the simulator's ailerons, elevator and trims.
//!
//! The pilot's hand and an order sent here write to the same ailerons and elevator, and the later
//! one stands. That is right while the autopilot has them. Envelope protection only pushes against
//! the hand, so it works through the trims of both, which the simulator adds, and never writes to
//! what the hand has. What it adds is taken back when it ends.

use sim3x_avionics::sensed::{Sensed, Servos as Report, Yoke};
use sim3x_avionics::suite::afcs::ServoCommands;
use sim3x_servos::{Controls as Stand, Gains, Protection, Servos as Law};

use crate::sensing::trim_limit;
use crate::variables::{AILERON_TRIM, Record};
use crate::wire::Order;

#[cfg(test)]
mod tests;

/// The list with what the autopilot moves on it.
pub(crate) const LIST: u32 = 4;
/// The variables the autopilot moves, in the order of [`Moved::orders`].
pub(crate) const MOVED: [(&str, &str); 3] = [
    ("AILERON POSITION", "position"),
    ("ELEVATOR POSITION", "position"),
    ("ELEVATOR TRIM POSITION", "degrees"),
];
/// The list with the trims alone.
pub(crate) const TRIM_LIST: u32 = 6;
/// The variables on it.
pub(crate) const TRIMMED: [(&str, &str); 2] = [
    ("ELEVATOR TRIM POSITION", "degrees"),
    (AILERON_TRIM, "percent over 100"),
];

/// What a degree of the elevator trim does, as a share of the elevator: measured with small steps
/// of both in version 1.9.37.
const ELEVATOR_PER_DEGREE: f64 = 0.041;
/// The largest share of the ailerons and the elevator that a push may take, 2.4 degrees of the
/// elevator's trim. A host that is killed takes nothing back, and the simulator keeps what the
/// trims were set to, so it can be no more than a hand holds with a little of the yoke.
const MOST_PUSH: f64 = 0.1;
/// The trims are back when they stand as close as this to where they were: a share of the
/// ailerons' trim, and degrees of the elevator's.
const THERE_WITHIN: [f64; 2] = [0.005, 0.1];
/// For no longer than this are they sent back, seconds, or the pilot could not trim an aircraft
/// that does not put them there.
const BACK_WITHIN_S: f64 = 1.0;
/// A record after a gap counts for no more than this, or the gap would use that time up.
const COUNTS_S: f64 = 0.1;
/// Trims this near to what was sent last are still the pushed ones, as in the frame before: units
/// as in [`THERE_WITHIN`].
const PUT_WITHIN: [f64; 2] = [0.02, 0.5];

/// Where the trims stand: right and nose up are positive.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Trims {
    /// That of the ailerons, a share of its travel. Many aircraft have none.
    pub aileron: f64,
    /// That of the elevator, degrees.
    pub elevator_deg: f64,
}

impl Trims {
    fn of(record: &Record) -> Self {
        let is = |name| record.flight.number(name).unwrap_or_default();
        Self {
            aileron: is(AILERON_TRIM),
            elevator_deg: is("ELEVATOR TRIM POSITION"),
        }
    }

    /// The share of its travel that the elevator trim of `record` stands at here.
    fn share(self, record: &Record) -> f64 {
        let limit = trim_limit(record, self.elevator_deg);
        limit.map_or(0.0, |limit| (self.elevator_deg / limit).clamp(-1.0, 1.0))
    }

    /// These with the elevator trim at `share` of its travel, if `record` tells how far it goes.
    fn with_share(self, record: &Record, share: f64) -> Self {
        let limit = trim_limit(record, share);
        Self {
            elevator_deg: limit.map_or(self.elevator_deg, |limit| share * limit),
            ..self
        }
    }

    /// These with what `adds` to the ailerons and the elevator, as far as the trims go.
    fn pushed(self, record: &Record, adds: [f64; 2]) -> Self {
        let [aileron, elevator] = adds;
        let elevator_deg = self.elevator_deg + elevator / ELEVATOR_PER_DEGREE;
        let limit = trim_limit(record, elevator_deg);
        Self {
            aileron: (self.aileron + aileron).clamp(-1.0, 1.0),
            elevator_deg: limit
                .map_or(self.elevator_deg, |limit| elevator_deg.clamp(-limit, limit)),
        }
    }

    fn is_near(self, other: Self, [aileron, elevator]: [f64; 2]) -> bool {
        (self.aileron - other.aileron).abs() < aileron
            && (self.elevator_deg - other.elevator_deg).abs() < elevator
    }

    fn order(self) -> Order {
        let values = [self.elevator_deg, self.aileron];
        Order::set(TRIM_LIST, &values, "the trims")
    }
}

/// Where the simulator's controls are to stand.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Moved {
    /// The ailerons and the elevator, 1 for all to the right and nose up. Nothing while the pilot
    /// has them.
    pub yoke: Option<[f64; 2]>,
    /// The trims.
    pub trims: Trims,
    /// Where they are to stand without the push of envelope protection, while there is one or it
    /// is being taken back.
    pub free: Option<Trims>,
}

impl Moved {
    /// The orders that put them there.
    pub(crate) fn orders(self) -> Vec<Order> {
        let mut orders = Vec::new();
        if let Some([aileron, elevator]) = self.yoke {
            let values = [aileron, elevator, self.trims.elevator_deg];
            orders.push(Order::set(LIST, &values, "the controls"));
        }
        if self.yoke.is_none() || self.free.is_some() {
            orders.push(self.trims.order());
        }
        orders
    }

    /// The orders that let go of them: the ailerons and the elevator stand where servos without
    /// power leave a yoke that nobody holds, if they had them, and no push is left.
    pub(crate) fn released(self) -> Vec<Order> {
        let released = Self {
            yoke: self.yoke.map(|_| [0.0; 2]),
            trims: self.free.unwrap_or(self.trims),
            free: self.free,
        };
        if self.yoke.is_some() || self.free.is_some() {
            released.orders()
        } else {
            Vec::new()
        }
    }

    /// Whether the trims of `record` still have the push of envelope protection in them, which
    /// nobody could take back.
    #[must_use]
    pub fn is_left_in(&self, record: &Record) -> bool {
        let shown = Trims::of(record);
        self.free.is_some_and(|free| {
            shown.is_near(self.trims, PUT_WITHIN) && !shown.is_near(free, THERE_WITHIN)
        })
    }

    /// The orders that take a push off the trims, and touch nothing else.
    #[must_use]
    pub fn without_push(self) -> Vec<Order> {
        self.free.map(Trims::order).into_iter().collect()
    }
}

/// Those for the simulator's light aircraft. Small steps of the elevator, with no autopilot,
/// showed in version 1.9.37 that all of it would pitch its Cessna 1,100 degrees per second
/// faster each second at 115 knots and 2,600 at 134, and that the nose answers 0.05 to 0.07
/// seconds late. With the gains for other simulators the nose swings up to a stall.
const GAINS: Gains = Gains {
    pitch_rate: [0.6, 4.0],
    pitch: [0.004, 0.03],
    most: 0.3,
    trim_between: [0.04, 0.01],
    trim_per_s: 0.004,
    ..Gains::LIGHT_AIRCRAFT
};

/// Envelope protection at the trims.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Pushing {
    /// Where the trims stand without it.
    from: Trims,
    /// What it adds to the ailerons and the elevator.
    adds: [f64; 2],
    /// For how long it has been over, seconds. The trims are sent back until the simulator shows
    /// them there.
    over_s: Option<f64>,
}

/// The pitch and roll servos and the pitch trim motor.
#[derive(Debug, Clone, PartialEq)]
pub struct Servos {
    law: Law,
    protection: Protection,
    push: Option<Pushing>,
}

impl Default for Servos {
    fn default() -> Self {
        Self {
            law: Law::new(GAINS),
            protection: Protection::new(GAINS).limited(MOST_PUSH),
            push: None,
        }
    }
}

impl Servos {
    /// Moves the controls from where `record` has them, for `dt_s`, as the avionics that read
    /// `sensed` ask, or as the yoke's trim switch does. Gives nothing while neither moves any,
    /// and the pilot has them. Protection pushes at the trims, unless the yoke's disconnect
    /// button is held or the simulator's own autopilot flies.
    pub fn drive(
        &mut self,
        record: &Record,
        (asked, yoke): (&ServoCommands, Yoke),
        sensed: &Sensed,
        dt_s: f64,
    ) -> Option<Moved> {
        let is = |name| record.flight.number(name);
        let (aileron, elevator) = (is("AILERON POSITION")?, is("ELEVATOR POSITION")?);
        let mut trims = self.without_push(Trims::of(record), dt_s);
        // The autopilot takes the controls over with what protection has added.
        let [roll, pitch] = self.push.map_or([0.0; 2], |push| push.adds);
        let stand = Stand {
            roll: aileron + roll,
            pitch: elevator + pitch,
            trim: trims.share(record),
        };
        let moved = self.law.drive(asked, yoke, (sensed, stand), dt_s);
        if let Some(moved) = moved {
            trims = trims.with_share(record, moved.trim);
            if asked.follow.is_some() && sensed.attitude.is_some() {
                self.end_push(trims);
                return Some(Moved {
                    yoke: Some([moved.roll, moved.pitch]),
                    trims,
                    free: self.push.map(|push| push.from),
                });
            }
        }
        let push = if yoke.disconnect || record.has_rival() {
            None
        } else {
            self.protection.push(&asked.push, sensed, dt_s)
        };
        if let Some(adds) = push {
            self.push = Some(Pushing {
                from: trims,
                adds,
                over_s: None,
            });
            return Some(Moved {
                yoke: None,
                trims: trims.pushed(record, adds),
                free: Some(trims),
            });
        }
        self.end_push(trims);
        (moved.is_some() || self.push.is_some()).then_some(Moved {
            yoke: None,
            trims,
            free: self.push.map(|push| push.from),
        })
    }

    /// Lets go of the controls, as also after a time in which nothing was heard of the aircraft.
    /// What protection has added to the trims is still to be taken back.
    pub fn rest(&mut self) {
        let push = self.push;
        *self = Self::default();
        self.push = push;
        if let Some(push) = push {
            self.end_push(push.from);
        }
    }

    /// Whether protection pushes at the trims or has yet to take its push back. What anybody else
    /// does to them is undone meanwhile.
    #[must_use]
    pub const fn has_trims(&self) -> bool {
        self.push.is_some()
    }

    /// Ends a push, if there is one, with the trims to stand at `from`.
    fn end_push(&mut self, from: Trims) {
        self.push = self.push.map(|push| Pushing {
            from,
            adds: [0.0; 2],
            over_s: Some(push.over_s.unwrap_or_default()),
        });
        self.protection = Protection::new(GAINS).limited(MOST_PUSH);
    }

    /// The trims without what protection has added to those `shown`, `dt_s` after the last.
    fn without_push(&mut self, shown: Trims, dt_s: f64) -> Trims {
        let Some(push) = &mut self.push else {
            return shown;
        };
        if let Some(over_s) = &mut push.over_s {
            *over_s += dt_s.min(COUNTS_S);
            if *over_s >= BACK_WITHIN_S || push.from.is_near(shown, THERE_WITHIN) {
                self.push = None;
                return shown;
            }
        }
        push.from
    }

    /// What the servos tell the avionics.
    #[must_use]
    pub fn report(&self, yoke: Yoke) -> Report {
        self.law.report(yoke)
    }
}
