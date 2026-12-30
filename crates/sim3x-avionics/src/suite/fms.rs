//! The flight plan, the leg being flown and its satellite guidance.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

mod advice;
mod airway;
mod along_track;
mod apart;
mod approach;
mod card;
mod catalog;
mod command;
mod direct;
mod draft;
mod edit;
mod file;
mod flying;
mod guidance;
mod holds;
mod leg;
mod lines;
mod listed;
mod memory;
mod navigation;
mod navigator;
mod parallel;
mod plan;
mod procedure;
mod reckoning;
mod replaced;
mod reversal;
mod scale;
mod sequence;
mod service;
mod sharing;
mod steering;
mod stored;
mod strokes;
#[cfg(test)]
pub(in crate::suite) mod tests;
mod turn;
mod user;
mod visual;

pub use advice::Advice;
pub use apart::{NavigatorView, PlanChange, PlanRequest, Told};
pub use approach::{CourseWidth, FinalDescent, FinalPath, GlidepathSignal};
pub use avionics_plan::{ServiceLevel, ServiceMessage};
pub use card::{Card, CardCommand, CardFile, CardJob, CardOutcome};
pub use catalog::{Catalog, CatalogPlan, MAX_CATALOG};
pub use command::{
    Answer, Here, NavigatorCommand, PlanCommand, PlanEdit, StoredCommand, UserCommand,
};
pub use direct::off_leg_nm;
pub use draft::{NavigationDraft, PlanDraft};
pub use file::FileFault;
pub use flying::Aboard;
pub use guidance::{CdiScale, FlightPhase, GpsGuidance, HeadingToFly, Transition, enroute_s};
pub use holds::{CrewHold, HoldOutbound};
pub use leg::{LegFigures, PlanLeg, PointOrigin};
pub use lines::{LegLine, OnLine, PlanLines};
pub use listed::{ListedLeg, leg_end, leg_name, leg_role};
pub use memory::{KeptPlan, PlanMemory};
pub use navigation::Navigation;
pub use navigator::{NavigatorMessage, NavigatorUnit};
pub use parallel::{ParallelLimit, ParallelTrack};
pub use plan::{FlightPlan, LoadedProcedure};
pub use reckoning::{LastKnown, Reckoned};
pub use replaced::Replaced;
pub use scale::WidestScale;
pub use sequence::Sequence;
pub use steering::{Health, Steering};
pub use stored::MAX_STORED;
pub use strokes::{Mark, Phase, Stroke};
pub use turn::TurnAhead;
pub use user::MAX_USER;
pub use visual::{
    STRAIGHT_IN_NM, VISUAL_GPA_DEG, VISUAL_PREFIX, VISUAL_TCH_FT, is_visual_key, visual_approaches,
    visual_legs, visual_vertical_limit_nm,
};

use core::ops::Deref;

use serde::{Deserialize, Serialize};

use crate::aircraft::Navigators;
use crate::earth::LatLon;
use crate::navdata::NavPoint;
use crate::sensed::{GpsFix, Sensed};
use crate::suite::beside::Beside;

use guidance::Habits;
use scale::Scaling;
use sharing::Apart;

/// What defines the leg being flown.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum LegKind {
    /// The plan's leg at this index.
    Plan(usize),
    /// A course direct to a point of the plan, after which the plan goes on.
    DirectToPlan(usize),
    /// A course direct to a point outside the plan.
    DirectTo,
    /// The final course of the approach, flown to from vectors, to the final approach fix
    /// at this index.
    Vectors(usize),
}

/// The leg being flown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActiveLeg {
    /// What defines it.
    pub kind: LegKind,
    /// Where it starts; none where that follows from where the aircraft is.
    pub from: Option<LatLon>,
    /// Identifier of the point it starts at, empty for a course from where the pilot
    /// was.
    pub from_ident: String,
    /// The leg itself, as it is flown.
    pub to: PlanLeg,
}

/// Which navigator's plan steers the aircraft.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PlanSource {
    /// The panel's instrument navigator.
    #[default]
    Navigator,
    /// The display's own visual-flight receiver.
    Internal,
}

/// The flight management state: the two navigators, and what the pilot keeps in memory.
///
/// It reads as the [`Navigation`] of the one that steers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fms {
    fitted: Navigators,
    /// The display's own plan and receiver.
    pub own: Navigation,
    /// The external navigator.
    pub navigator: NavigatorUnit,
    /// Which of them steers.
    pub steering: Steering,
    /// The display sends its plan to the navigator when the pilot changes it.
    pub crossfill: bool,
    /// How far the navigator is behind the display's own plan.
    apart: Apart,
    /// A plan that has come in from outside and waits for the pilot's answer.
    pub received: Option<Box<FlightPlan>>,
    /// Stored plans.
    pub stored: Vec<FlightPlan>,
    /// Waypoints the pilot stored.
    pub user_points: Vec<NavPoint>,
    /// Points used lately, latest first.
    pub recent: Vec<NavPoint>,
    /// The pilot's choice of deviation scale for the display's own receiver.
    pub scale: CdiScale,
    /// When a leg gives way to the next under the display's own receiver.
    pub transition: Transition,
    /// The memory card.
    pub card: Card,
}

impl Fms {
    /// With nothing planned, where these navigators are `fitted`.
    pub(super) fn fitted(fitted: Navigators) -> Self {
        Self {
            fitted,
            own: Navigation::of(PlanSource::Internal, fitted),
            navigator: NavigatorUnit::with(
                Navigation::of(PlanSource::Navigator, fitted),
                WidestScale::default(),
            ),
            steering: Steering::first(PlanSource::Navigator, fitted),
            crossfill: true,
            apart: Apart::default(),
            received: None,
            stored: Vec::new(),
            user_points: Vec::new(),
            recent: Vec::new(),
            scale: CdiScale::default(),
            transition: Transition::default(),
            card: Card::default(),
        }
    }
}

impl Deref for Fms {
    type Target = Navigation;

    fn deref(&self) -> &Navigation {
        self.unit(self.steering.source())
    }
}

/// Points the recent list holds.
const RECENT: usize = 20;

impl Fms {
    /// The navigation of one of the two.
    #[must_use]
    pub const fn unit(&self, source: PlanSource) -> &Navigation {
        match source {
            PlanSource::Navigator => &self.navigator.flown,
            PlanSource::Internal => &self.own,
        }
    }

    /// Follows the aircraft along both plans, and lets the one steer that can. The external
    /// navigator follows it by itself, and is heard from `beside`.
    pub(super) fn step(&mut self, sensed: &Sensed, aboard: Aboard<'_>, beside: &mut dyn Beside) {
        self.navigator.step(sensed, aboard, beside);
        let here = Here {
            at: sensed.gps.map(|fix| fix.at),
            variation_deg: aboard.flight.variation_deg,
        };
        self.follow(here, beside);
        let habits = Habits {
            scaling: Scaling::Steps(self.scale),
            transition: self.transition,
            airport: None,
        };
        self.own.step(sensed.gps.as_ref(), aboard, habits);
        // A scale set by hand gives way to the automatic one once the two agree.
        let phase = self.own.guidance.map(|guidance| guidance.phase);
        if phase.is_some_and(|phase| self.scale == CdiScale::Fixed(phase)) {
            self.scale = CdiScale::Auto;
        }
    }

    /// Has the plan of each navigator keep its lines for whoever asks for them.
    pub(super) fn keep_lines(&mut self, fix: Option<&GpsFix>, aboard: Aboard<'_>) {
        for flown in [&mut self.own, &mut self.navigator.flown] {
            flown.keep_lines(fix, aboard);
        }
    }

    pub(super) fn remember(&mut self, point: &NavPoint) {
        self.recent
            .retain(|kept| kept.ident != point.ident || kept.kind != point.kind);
        self.recent.insert(0, point.clone());
        self.recent.truncate(RECENT);
    }
}
