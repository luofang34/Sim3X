//! The external navigator: a unit of its own, with its own plan, controls and messages.

use alloc::boxed::Box;
use alloc::vec::Vec;

use avionics_plan::ServiceMessage::{Downgraded, Ended};
use serde::{Deserialize, Serialize};

use crate::earth::LatLon;
use crate::sensed::{Navigator, NavigatorLink, Sensed};
use crate::suite::beside::Beside;
use crate::suite::vnav::VnavLimit;

use super::guidance::Habits;
use super::scale::Scaling;
use super::steering::Health;
use super::{
    Aboard, Advice, FlightPlan, Fms, Here, LastKnown, Navigation, NavigatorView, ParallelLimit,
    Sequence, Steering, Told, Transition, WidestScale,
};

/// Something the navigator tells its crew.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NavigatorMessage {
    /// A flight plan has come in and waits for an answer.
    PlanReceived,
    /// It has no position.
    NoPosition,
    /// Of the approach only its lateral guidance is left.
    Downgraded,
    /// It gives no vertical path.
    NoDescent(VnavLimit),
    /// The crew expected to be cleared on from a hold by now.
    HoldExpired,
    /// The course beside the plan ends soon.
    ParallelEnds,
    /// It cannot go on along the next leg.
    NoParallel(ParallelLimit),
    /// The approach cannot be flown any further.
    ApproachEnded,
}

impl NavigatorMessage {
    /// What the crew reads.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::PlanReceived => "Flight Plan Received",
            Self::NoPosition => "GPS position lost",
            Self::Downgraded => "Approach downgraded: use LNAV minimums",
            Self::ApproachEnded => "Abort approach: GPS approach not available",
            Self::ParallelEnds => "Parallel offset terminating",
            Self::NoParallel(ParallelLimit::Leg) => "No parallel track along this type of leg.",
            Self::NoParallel(ParallelLimit::Turn) => {
                "No parallel track round a turn of more than 120 degrees."
            }
            Self::NoParallel(ParallelLimit::Approach) => "No parallel track on an approach.",
            Self::HoldExpired => "Holding EFC time has expired.",
            Self::NoDescent(VnavLimit::Leg) => {
                "VNAV Unavailable. Upcoming flight plan leg not supported."
            }
            Self::NoDescent(VnavLimit::CrossTrack) => {
                "VNAV Unavailable. Excessive cross track error."
            }
            Self::NoDescent(VnavLimit::TrackAngle) => {
                "VNAV Unavailable. Excessive track angle error."
            }
            // The words are assumed.
            Self::NoDescent(VnavLimit::Parallel) => "VNAV Unavailable. Parallel track active.",
            Self::NoDescent(VnavLimit::Altitude) => "VNAV Unavailable. Barometric altitude lost.",
        }
    }
}

/// The external navigator.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NavigatorUnit {
    /// Its plan and its guidance.
    pub flown: Navigation,
    /// What of it reaches the display.
    pub link: NavigatorLink,
    /// Its guidance does not come in the form the display is set up for.
    pub unreadable: bool,
    /// Whether it can be followed.
    pub health: Health,
    /// A plan that has come in and waits for an answer.
    pub received: Option<Box<FlightPlan>>,
    /// What it tells its crew now.
    pub messages: Vec<NavigatorMessage>,
    /// It has a message that its crew has not read.
    pub unread: bool,
    /// What it shows its crew beside that.
    pub advice: Advice,
    /// The display works with its position, having none of its own.
    pub lends_position: bool,
    /// The widest full scale its crew lets it use.
    pub widest: WidestScale,
    /// It changes the needle of the display to the localizer of an approach by itself. Its crew can
    /// keep that to the key for the source.
    pub captures_localizer: bool,
    /// It flies the plans that the display shares. Its crew can switch that off.
    pub takes_plans: bool,
    /// What keeps it from giving a vertical path.
    pub(in crate::suite) no_descent: Option<VnavLimit>,
    /// The nearest airport.
    pub(in crate::suite) airport: Option<LatLon>,
    pub(super) at: Option<LatLon>,
    pub(super) last_known: Option<LastKnown>,
}

impl NavigatorUnit {
    /// As its power comes on, with the plan it has `flown` and the scale its crew has set.
    pub(super) fn with(flown: Navigation, widest: WidestScale) -> Self {
        Self {
            flown,
            link: NavigatorLink::default(),
            unreadable: false,
            health: Health::default(),
            received: None,
            messages: Vec::new(),
            unread: false,
            advice: Advice::default(),
            lends_position: false,
            widest,
            captures_localizer: true,
            takes_plans: true,
            no_descent: None,
            airport: None,
            at: None,
            last_known: None,
        }
    }

    /// It has power and works.
    #[must_use]
    pub fn is_on(&self) -> bool {
        self.link != NavigatorLink::Silent
    }

    /// Where it finds itself.
    /// Where the aircraft is by it.
    #[must_use]
    pub const fn here(&self, variation_deg: f64) -> Here {
        Here {
            at: self.at,
            variation_deg,
        }
    }

    /// Gives the display its position when that has none of its own.
    pub(in crate::suite) fn lend_position(&mut self, sensed: &mut Sensed) {
        let heard = sensed.navigator.link == NavigatorLink::Working;
        let lent = sensed.navigator.fix.filter(|_| heard);
        self.lends_position = sensed.gps.is_none() && lent.is_some();
        sensed.gps = sensed.gps.or(lent);
    }

    /// Hears from `beside` how it has gone on, and judges what reaches the display of it.
    pub(super) fn step(&mut self, sensed: &Sensed, aboard: Aboard<'_>, beside: &mut dyn Beside) {
        let heard = &sensed.navigator;
        let told = Told {
            aboard,
            no_descent: self.no_descent,
            utc_s: sensed.utc_s,
            uptime_s: sensed.uptime_s,
            airport: self.airport,
        };
        beside.guide(&mut self.view(), heard, told);
        self.link = heard.link;
        self.unreadable = heard.unreadable;
        // It must know where it is, unless nobody does.
        let located = heard.fix.is_some() || sensed.gps.is_none();
        let guides = self.link == NavigatorLink::Working && !self.unreadable;
        let followed = guides && located;
        self.health = self.health.next(followed, sensed.uptime_s);
    }
}

impl NavigatorView<'_> {
    /// Goes on with what its receiver gives.
    pub(in crate::suite) fn step(&mut self, heard: &Navigator, told: Told<'_>) {
        let is_on = heard.link != NavigatorLink::Silent;
        let fix = heard.fix.filter(|_| is_on);
        *self.at = fix.map(|fix| fix.at);
        if !is_on {
            *self.received = None;
            *self.last_known = None;
        } else if !self.was_on {
            self.flown.resume(*self.at);
        }
        let habits = Habits {
            scaling: Scaling::Even(*self.widest),
            transition: Transition::Auto,
            airport: told.airport,
        };
        let was_there = self.flown.sequence == Sequence::Suspended;
        self.flown.step(fix.as_ref(), told.aboard, habits);
        let is_there = is_on && self.flown.sequence == Sequence::Suspended;
        let ground_kt = fix.map_or(0.0, |fix| fix.ground_speed_kt);
        *self.advice = Advice {
            parallel_ends_s: self.flown.parallel_ends_s(ground_kt),
            asks_missed: is_there && (self.advice.asks_missed || !was_there),
            turn: fix.and_then(|fix| self.flown.turn_ahead(&fix)),
            low_altitude: fix.is_some_and(|fix| self.flown.is_low_before_final(&fix)),
            reckoned: self
                .flown
                .reckon(self.last_known, (fix, told.uptime_s), habits),
        };
        self.tell(is_on, told, heard.message);
    }

    fn tell(&mut self, is_on: bool, told: Told<'_>, elsewhere: bool) {
        let is_due = self.flown.is_clearance_due(told.utc_s);
        let is_told = |message| self.flown.told_of_service() == Some(message);
        // The guide does not say when the crew learns why; with the seconds that are left is
        // assumed.
        let ends = self.advice.parallel_ends_s;
        let limit = ends.and_then(|_| self.flown.parallel_ends_by());
        let holds = [
            (NavigatorMessage::PlanReceived, self.received.is_some()),
            (NavigatorMessage::NoPosition, self.at.is_none()),
            (NavigatorMessage::Downgraded, is_told(Downgraded)),
            (NavigatorMessage::ApproachEnded, is_told(Ended)),
            (NavigatorMessage::HoldExpired, is_due),
            (NavigatorMessage::ParallelEnds, ends.is_some()),
        ];
        let told: Vec<_> = holds
            .into_iter()
            .filter_map(|(message, holds)| holds.then_some(message))
            .chain(limit.map(NavigatorMessage::NoParallel))
            .chain(told.no_descent.map(NavigatorMessage::NoDescent))
            .filter(|_| is_on)
            .collect();
        let new = told.iter().any(|message| !self.messages.contains(message));
        *self.unread = is_on && (*self.unread && !told.is_empty() || new || elsewhere);
        *self.messages = told;
    }
}

impl Fms {
    /// The messages of the system about the external navigator.
    pub(in crate::suite) fn notices(&self) -> impl Iterator<Item = &'static str> {
        let navigator = &self.navigator;
        let failed = navigator.health != Health::Working;
        let own = match self.steering {
            Steering::External => false,
            Steering::Internal => failed,
            Steering::Reverted => true,
        };
        [
            (navigator.lends_position, "Using external GPS position data"),
            (
                navigator.link != NavigatorLink::Working,
                "Not receiving external GPS 1 RS-232 Aviation data",
            ),
            (
                navigator.link == NavigatorLink::Silent,
                "Not receiving data on ARINC 429 channel 1",
            ),
            (navigator.unreadable, "ARINC 429 receiver error"),
            (own, "Using internal GPS flight plan for navigation"),
        ]
        .into_iter()
        .filter_map(|(holds, text)| holds.then_some(text))
    }
}
