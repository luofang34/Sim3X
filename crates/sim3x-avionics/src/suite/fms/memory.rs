//! What is kept of the flight plans and the waypoints while the power is off.

use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

use super::plan::Loading;
use super::sharing::Apart;
use super::{
    ActiveLeg, CdiScale, FlightPlan, Fms, Here, MAX_STORED, MAX_USER, Navigation, NavigatorUnit,
    PlanLeg, PlanSource, RECENT, Steering, Transition, WidestScale,
};
use crate::aircraft::Navigators;
use crate::earth::LatLon;
use crate::navdata::{NavDb, NavPoint};
use crate::suite::beside::Beside;

/// Nearer to its last waypoint than this a flight plan has been flown, nautical miles.
const ARRIVED_NM: f64 = 2.0;

/// The active plan of one navigator without power.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct KeptPlan {
    /// The plan.
    pub plan: FlightPlan,
    /// The leg that was being flown.
    pub leg: Option<ActiveLeg>,
}

/// The flight plans and the waypoints of the units without power. What can no longer be read
/// is none, as in the whole [`Memory`](crate::suite::memory::Memory).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct PlanMemory {
    /// The display's own plan.
    pub own: Option<KeptPlan>,
    /// The external navigator's plan.
    pub navigator: Option<KeptPlan>,
    /// Stored plans.
    pub stored: Option<Vec<FlightPlan>>,
    /// Waypoints the pilot stored.
    pub user_points: Option<Vec<NavPoint>>,
    /// Points used lately, latest first.
    pub recent: Option<Vec<NavPoint>>,
    /// Which navigator the pilot has chosen.
    pub source: Option<PlanSource>,
    /// The display's own plan is shared with the navigator.
    pub crossfill: Option<bool>,
    /// The pilot's choice of deviation scale.
    pub scale: Option<CdiScale>,
    /// When a leg gives way to the next.
    pub transition: Option<Transition>,
    /// The widest full scale of the external navigator.
    pub widest: Option<WidestScale>,
}

/// Which parts of a [`PlanMemory`] are there, as the crew knows them.
#[derive(Debug, Clone, Copy)]
pub(in crate::suite) struct There {
    /// All flight plans.
    pub(in crate::suite) plans: bool,
    /// All waypoints.
    pub(in crate::suite) waypoints: bool,
    /// All that is chosen for them.
    pub(in crate::suite) choices: bool,
}

impl FlightPlan {
    /// The figures in it can be navigated by.
    fn is_sound(&self) -> bool {
        let known = |value: Option<f64>| value.is_none_or(f64::is_finite);
        self.checked().is_ok()
            && self.legs.iter().all(PlanLeg::is_sound)
            && known(self.fuel_gph)
            && known(self.speed_kt)
    }
}

impl KeptPlan {
    fn sound(self) -> Self {
        if !self.plan.is_sound() {
            return Self::default();
        }
        let sound = |leg: &ActiveLeg| leg.from.is_none_or(LatLon::is_on_earth) && leg.to.is_sound();
        Self {
            leg: self.leg.filter(sound),
            ..self
        }
    }
}

impl PlanMemory {
    /// Without what no unit has written: the memory is a file that anything may have
    /// happened to.
    fn sound(mut self) -> Self {
        for (points, most) in [
            (&mut self.user_points, MAX_USER),
            (&mut self.recent, RECENT),
        ] {
            if let Some(points) = points {
                points.retain(|point| point.at.is_on_earth());
                points.truncate(most);
            }
        }
        if let Some(stored) = &mut self.stored {
            stored.retain(FlightPlan::is_sound);
            stored.truncate(MAX_STORED);
        }
        self.own = self.own.map(KeptPlan::sound);
        self.navigator = self.navigator.map(KeptPlan::sound);
        self
    }

    /// Which of it can be read.
    pub(in crate::suite) const fn there(&self) -> There {
        // Taken apart, so that no part can be added and forgotten here.
        let Self {
            own,
            navigator,
            stored,
            user_points,
            recent,
            source,
            crossfill,
            scale,
            transition,
            widest,
        } = self;
        There {
            plans: own.is_some() && navigator.is_some() && stored.is_some(),
            waypoints: user_points.is_some() && recent.is_some(),
            choices: source.is_some()
                && crossfill.is_some()
                && scale.is_some()
                && transition.is_some()
                && widest.is_some(),
        }
    }
}

impl Navigation {
    /// What is kept of it when the power goes with the aircraft on the ground at `landed`.
    /// A plan that has been flown to its end is not.
    fn kept(&self, landed: Option<LatLon>) -> KeptPlan {
        let end = self.leg.as_ref().and_then(|leg| leg.to.place());
        let near = landed
            .zip(end)
            .is_some_and(|(here, end)| here.distance_nm(end) < ARRIVED_NM);
        if near && self.landing() == Some(0) {
            return KeptPlan::default();
        }
        // Without power nothing is flown beside the plan.
        let mut along = self.clone();
        along.fly_beside(None).ok();
        KeptPlan {
            plan: along.plan,
            leg: along.leg,
        }
    }

    /// Takes the procedures of its plan as the present database has them. Tells whether one
    /// is no longer in it.
    pub(in crate::suite) fn look_up_again(&mut self, db: &dyn NavDb) -> bool {
        let was_flying = self.active_index();
        let legs = self.plan.legs.clone();
        let lost = self.plan.look_up_again(self.loading(), db);
        let nowhere = Here {
            at: None,
            variation_deg: 0.0,
        };
        if self.plan.legs == legs {
            // The leg stands as it was flown, from where it was begun.
            self.final_path = self.final_path_from(db);
        } else {
            self.settle(&legs, was_flying, nowhere, db);
        }
        lost
    }
}

impl Fms {
    /// What is kept when the power goes, with the aircraft on the ground at `landed` if it
    /// is on the ground.
    pub(in crate::suite) fn memory(&self, landed: Option<LatLon>) -> PlanMemory {
        PlanMemory {
            own: Some(self.own.kept(landed)),
            navigator: Some(self.navigator.flown.kept(landed)),
            stored: Some(self.stored.clone()),
            user_points: Some(self.user_points.clone()),
            recent: Some(self.recent.clone()),
            // A navigator that has failed is chosen still, unless the pilot has gone on
            // with the display's own plan.
            source: Some(match self.steering {
                Steering::Internal => PlanSource::Internal,
                Steering::Reverted if self.apart != Apart::InStep => PlanSource::Internal,
                Steering::External | Steering::Reverted => PlanSource::Navigator,
            }),
            crossfill: Some(self.crossfill),
            scale: Some(self.scale),
            transition: Some(self.transition),
            widest: Some(self.navigator.widest),
        }
    }

    /// Goes on from what was kept, as it was kept, and as new where nothing was.
    pub(in crate::suite) fn remembering(fitted: Navigators, memory: PlanMemory) -> Self {
        let memory = memory.sound();
        let unit = |source, kept: Option<KeptPlan>| {
            let KeptPlan { plan, leg } = kept.unwrap_or_default();
            Navigation {
                plan,
                leg,
                ..Navigation::of(source, fitted)
            }
        };
        let new = Self::fitted(fitted);
        let chosen = |source| Steering::first(source, fitted);
        Self {
            own: unit(PlanSource::Internal, memory.own),
            navigator: NavigatorUnit::with(
                unit(PlanSource::Navigator, memory.navigator),
                memory.widest.unwrap_or(new.navigator.widest),
            ),
            steering: memory.source.map_or(new.steering, chosen),
            crossfill: memory.crossfill.unwrap_or(new.crossfill),
            stored: memory.stored.unwrap_or_default(),
            user_points: memory.user_points.unwrap_or_default(),
            recent: memory.recent.unwrap_or_default(),
            scale: memory.scale.unwrap_or(new.scale),
            transition: memory.transition.unwrap_or(new.transition),
            ..new
        }
    }

    /// Takes the procedures of all plans as the present database has them. Tells whether one
    /// is no longer in it: it is no longer in the plans either.
    pub(in crate::suite) fn look_up_again(
        &mut self,
        db: &dyn NavDb,
        beside: &mut dyn Beside,
    ) -> bool {
        let mut lost = self.own.look_up_again(db);
        lost |= beside.look_up(&mut self.navigator.view(), db);
        for plan in &mut self.stored {
            // As the plan was stored, whichever navigator that was for.
            let how = Loading {
                over_destination: plan.is_over_destination(),
                ..self.own.loading()
            };
            lost |= plan.look_up_again(how, db);
        }
        lost
    }
}
