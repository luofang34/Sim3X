//! What the display and the external navigator have of each other: two units, each with a plan of
//! its own.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use crate::earth::LatLon;
use crate::navdata::{NavDb, NavPoint};
use crate::refusal::Refusal;
use crate::suite::beside::Beside;
use crate::suite::vnav::VnavLimit;

use super::memory::KeptPlan;
use super::{
    Aboard, Advice, CrewHold, FlightPlan, Here, LastKnown, Navigation, NavigatorMessage,
    NavigatorUnit, ParallelTrack, PlanEdit, WidestScale,
};

/// What the display tells the navigator all the time.
#[derive(Debug, Clone, Copy)]
pub struct Told<'a> {
    /// How the aircraft flies.
    pub aboard: Aboard<'a>,
    /// What keeps the display from a descent along the plan, as it was at the last step.
    pub no_descent: Option<VnavLimit>,
    /// Seconds since 1970 in universal time, while that is known.
    pub utc_s: Option<f64>,
    /// For how long the display has been on, seconds.
    pub uptime_s: f64,
    /// Where the nearest airport is, wherever the aircraft is.
    pub airport: Option<LatLon>,
}

/// A change of the plan that a navigator flies, or of how it flies it.
#[derive(Debug, Clone, PartialEq)]
pub enum PlanChange {
    /// Changes the plan.
    Edit(PlanEdit),
    /// Stops navigating and takes the plan away.
    Clear,
    /// Replaces the whole plan.
    Replace(Box<FlightPlan>),
    /// Flies the leg at the index.
    ActivateLeg(usize),
    /// Flies direct to a point, on a magnetic course when one is given.
    DirectTo(Box<NavPoint>, Option<f64>),
    /// Flies direct to a point, on a magnetic course when one is given, and holds there.
    DirectToHold(Box<NavPoint>, Option<f64>, CrewHold),
    /// Flies beside the plan, or along it again.
    Parallel(Option<ParallelTrack>),
    /// Ends direct-to navigation and rejoins the plan.
    CancelDirect,
    /// Loads a procedure, and starts it at once when `activate`.
    Load {
        /// Its airport.
        airport: String,
        /// The database's name for it.
        key: String,
        /// The transition; none is vectors to final.
        transition: Option<String>,
        /// Fly it now.
        activate: bool,
    },
    /// Flies the loaded approach from its first fix.
    ActivateApproach,
    /// Leaves out the hold that lies ahead on the way in to the approach being flown.
    SkipHold,
    /// Flies the final course, intercepted from vectors.
    VectorsToFinal,
    /// Flies the missed approach.
    MissedApproach,
    /// Holds a magnetic course through the active point, or releases it.
    Obs(Option<f64>),
    /// Stops the plan on the active leg, which is flown on beyond its end.
    Suspend,
    /// Lets a plan go on that waits for the pilot.
    Resume,
}

/// Something asked of the external navigator. It is done whole or not at all.
#[derive(Clone, Copy)]
pub enum PlanRequest<'a> {
    /// Changes the plan it flies, with what the database has.
    Change(&'a PlanChange, &'a dyn NavDb),
    /// Goes on with the plan of the display's own receiver, which is given: along the same leg
    /// if that is in it.
    Take(&'a Navigation),
    /// Flies a plan from the memory instead of its own, with the procedures the database has.
    Fly(&'a FlightPlan, &'a dyn NavDb),
    /// Lets a plan that has come in wait for its crew's answer.
    Receive(&'a FlightPlan),
    /// Flies the plan that waits, which then waits no longer.
    FlyReceived(&'a dyn NavDb),
    /// Throws the plan away that waits.
    DropReceived,
    /// The first is a waypoint that the pilot stored. It has become the second.
    MovePoint(&'a NavPoint, &'a NavPoint),
    /// Leaves its plan and flies direct to the point from where it is, with the full scale of
    /// the needle held at so many nautical miles.
    LeadTo(&'a NavPoint, f64),
    /// Flies straight from where it is to the point it flies to.
    FlyStraightOn,
    /// Lets the phase of flight set the scale again.
    ReleaseScale,
    /// Flies again what it flew before it was led elsewhere.
    GiveBack(&'a KeptPlan, &'a dyn NavDb),
    /// Its messages have been read.
    ReadMessages,
    /// Sets the widest full scale of its needle.
    Scale(WidestScale),
    /// Its crew stays on the final course beyond the missed approach point for now.
    RemainSuspended,
}

/// What the display hears of the navigator: the part of a [`NavigatorUnit`] that the navigator
/// brings up to date. Whether the line is whole and the navigator can be followed the display
/// judges itself.
#[derive(Debug)]
pub struct NavigatorView<'a> {
    /// Its plan and its guidance.
    pub flown: &'a mut Navigation,
    /// A plan that has come in and waits for an answer.
    pub received: &'a mut Option<Box<FlightPlan>>,
    /// What it tells its crew now.
    pub messages: &'a mut Vec<NavigatorMessage>,
    /// It has a message that its crew has not read.
    pub unread: &'a mut bool,
    /// What it shows its crew beside that.
    pub advice: &'a mut Advice,
    /// The widest full scale its crew lets it use.
    pub widest: &'a mut WidestScale,
    /// Whether it changes the needle to the localizer of an approach by itself.
    pub captures_localizer: &'a mut bool,
    /// Whether it flies the plans that the display shares.
    pub takes_plans: &'a mut bool,
    /// Where it finds itself.
    pub at: &'a mut Option<LatLon>,
    /// Where it last did.
    pub last_known: &'a mut Option<LastKnown>,
    /// It had power when it was last heard.
    pub was_on: bool,
}

impl NavigatorUnit {
    /// What is heard of it.
    pub(super) fn view(&mut self) -> NavigatorView<'_> {
        NavigatorView {
            was_on: self.is_on(),
            flown: &mut self.flown,
            received: &mut self.received,
            messages: &mut self.messages,
            unread: &mut self.unread,
            advice: &mut self.advice,
            widest: &mut self.widest,
            captures_localizer: &mut self.captures_localizer,
            takes_plans: &mut self.takes_plans,
            at: &mut self.at,
            last_known: &mut self.last_known,
        }
    }

    /// Has `beside` do `request`, for an aircraft that is `here`.
    pub(super) fn ask(
        &mut self,
        request: PlanRequest<'_>,
        here: Here,
        beside: &mut dyn Beside,
    ) -> Result<(), Refusal> {
        beside.ask(&mut self.view(), request, here)
    }
}

impl NavigatorView<'_> {
    /// Does `request` as the navigator does that the suite has within itself.
    pub(in crate::suite) fn work(
        &mut self,
        request: PlanRequest<'_>,
        here: Here,
    ) -> Result<(), Refusal> {
        match request {
            PlanRequest::Change(change, db) => {
                // An edit that fails half way leaves a plan that nobody wants.
                let mut changed = self.flown.clone();
                changed.work(change.clone(), here, db)?;
                *self.flown = changed;
            }
            PlanRequest::Take(own) => self.flown.take(own, here),
            PlanRequest::Fly(plan, db) => self.flown.fly_plan(plan.clone(), here, db),
            PlanRequest::Receive(plan) => {
                *self.received = Some(Box::new(plan.clone()));
                *self.unread = true;
            }
            PlanRequest::FlyReceived(db) => {
                let plan = self.received.take().ok_or(Refusal::NoSuchPlan)?;
                self.flown.fly_plan(*plan, here, db);
            }
            PlanRequest::DropReceived => *self.received = None,
            PlanRequest::MovePoint(before, point) => self.flown.move_point(before, point),
            PlanRequest::LeadTo(point, nm) => {
                let mut led = self.flown.emptied();
                led.direct_to(point.clone(), None, here)?;
                led.scale_nm = Some(nm);
                *self.flown = led;
            }
            PlanRequest::FlyStraightOn => self.flown.fly_straight_on(here.at),
            PlanRequest::ReleaseScale => self.flown.scale_nm = None,
            PlanRequest::GiveBack(kept, db) => self.flown.give_back(kept.clone(), db),
            PlanRequest::ReadMessages => {
                *self.unread = false;
                self.flown.read_service();
            }
            PlanRequest::Scale(widest) => *self.widest = widest,
            PlanRequest::RemainSuspended => self.advice.asks_missed = false,
        }
        Ok(())
    }
}
