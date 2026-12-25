//! The external navigator: a unit of its own, with its own plan, controls and messages.

use alloc::boxed::Box;
use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

use crate::earth::LatLon;
use crate::sensed::{NavigatorLink, Sensed};

use super::guidance::Habits;
use super::scale::Scaling;
use super::steering::Health;
use super::{Aboard, FlightPlan, Fms, Here, Navigation, Steering, Transition, WidestScale};

/// Something the navigator tells its crew.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NavigatorMessage {
    /// A flight plan has come in and waits for an answer.
    PlanReceived,
    /// It has no position.
    NoPosition,
    /// The approach has lost its glidepath.
    Downgraded,
}

impl NavigatorMessage {
    /// What the crew reads.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::PlanReceived => "Flight Plan Received",
            Self::NoPosition => "GPS position lost",
            Self::Downgraded => "Approach downgraded: no glidepath",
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
    /// The display works with its position, having none of its own.
    pub lends_position: bool,
    /// The widest full scale its crew lets it use.
    pub widest: WidestScale,
    at: Option<LatLon>,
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
            lends_position: false,
            widest,
            at: None,
        }
    }

    /// It has power and works.
    #[must_use]
    pub fn is_on(&self) -> bool {
        self.link != NavigatorLink::Silent
    }

    /// Where it finds itself.
    pub(super) const fn here(&self, variation_deg: f64) -> Here {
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

    /// A plan comes in from outside.
    pub(super) fn receive(&mut self, plan: Box<FlightPlan>) {
        self.received = Some(plan);
        self.unread = true;
    }

    /// Goes on with what its receiver gives, and with what reaches the display of it.
    pub(super) fn step(&mut self, sensed: &Sensed, aboard: Aboard<'_>) {
        let heard = &sensed.navigator;
        let was_on = self.is_on();
        self.link = heard.link;
        self.unreadable = heard.unreadable;
        // It must know where it is, unless nobody does.
        let located = heard.fix.is_some() || sensed.gps.is_none();
        let guides = self.link == NavigatorLink::Working && !self.unreadable;
        let followed = guides && located;
        self.health = self.health.next(followed, sensed.uptime_s);
        let fix = heard.fix.filter(|_| self.is_on());
        self.at = fix.map(|fix| fix.at);
        if !self.is_on() {
            self.received = None;
        } else if !was_on {
            self.flown.resume(self.at);
        }
        let habits = Habits {
            scaling: Scaling::Even(self.widest),
            transition: Transition::Auto,
        };
        self.flown.step(fix.as_ref(), aboard, habits);
        self.tell(heard.message);
    }

    fn tell(&mut self, elsewhere: bool) {
        let holds = [
            (NavigatorMessage::PlanReceived, self.received.is_some()),
            (NavigatorMessage::NoPosition, self.at.is_none()),
            (NavigatorMessage::Downgraded, self.flown.glidepath_lost()),
        ];
        let told: Vec<_> = holds
            .into_iter()
            .filter(|(_, holds)| *holds && self.is_on())
            .map(|(message, _)| message)
            .collect();
        let new = told.iter().any(|message| !self.messages.contains(message));
        self.unread = self.is_on() && (self.unread && !told.is_empty() || new || elsewhere);
        self.messages = told;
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
