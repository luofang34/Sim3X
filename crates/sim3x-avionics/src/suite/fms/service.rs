//! What is left of an approach by satellite when the receiver does not reach its level of service.

use avionics_plan::{
    ApproachService, FinalFix, LostBehindFix, Reception, SatelliteApproach, ServiceLevel,
    ServiceMessage, ServicePath, ServiceRules,
};

use crate::navdata::ApproachGuidance;
use crate::sensed::GpsFix;

use super::{Navigation, PlanSource};

/// So long before the final fix it is settled at what level the approach is flown, seconds:
/// navigator's guide, "Flying the LPV Approach".
const SETTLED_S: f64 = 60.0;

/// What the receiver reaches with a `fix` for an approach published as `published`.
///
/// LPV and LNAV/VNAV require satellite altitude for their approved vertical path. LP and LP+V are
/// lateral approaches whose optional vertical guidance is advisory only: losing altitude drops the
/// advisory glidepath without downgrading or aborting the lateral approach
/// (190-01004-03 Rev. P, sec. 6.12.2).
fn reception_for(published: ApproachGuidance, fix: Option<&GpsFix>) -> Reception {
    let is_lateral = fix.is_some_and(|fix| !fix.integrity_lost);
    let needs_altitude = !matches!(published, ApproachGuidance::Lp | ApproachGuidance::LpPlusV);
    Reception {
        is_corrected: is_lateral
            && fix
                .is_some_and(|fix| fix.augmented && (!needs_altitude || fix.altitude_ft.is_some())),
        is_lateral,
    }
}

impl Navigation {
    /// The external navigator ends an approach that is lost behind the final fix (its guide,
    /// "Flying the LPV Approach"). The display's own receiver goes on without the path (its
    /// guide, "Glidepath - GPS Source").
    const fn service_rules(&self) -> ServiceRules {
        ServiceRules {
            settled_s: SETTLED_S,
            lost_behind_fix: match self.source {
                PlanSource::Navigator => LostBehindFix::EndsApproach,
                PlanSource::Internal => LostBehindFix::LateralAlone,
            },
        }
    }

    /// The approach, on the way down to its missed approach point. No database tells whether it
    /// has minimums for lateral guidance: that it has is assumed, and the crew reads the chart.
    fn satellite_approach(&self) -> Option<SatelliteApproach> {
        let is_flown = self.flies_procedures && self.approach_active() && !self.on_missed();
        let loaded = self
            .approach()
            .filter(|_| is_flown && !self.is_suspended())?;
        let to_fix_s = || self.guidance.filter(|_| self.on_final())?.ete_s;
        Some(SatelliteApproach {
            published: loaded.guidance,
            has_lateral_minimums: true,
            final_fix: if self.past_final_fix() {
                FinalFix::Behind
            } else {
                FinalFix::Ahead(to_fix_s())
            },
        })
    }

    /// Goes on with what the receiver reaches. The needle has its flag until the crew has read
    /// that the approach is over. The display's own receiver has no list of messages to read it in.
    pub(super) fn follow_service(&mut self, fix: Option<&GpsFix>) {
        let Some(approach) = self.satellite_approach() else {
            return;
        };
        let rules = self.service_rules();
        let received = reception_for(approach.published, fix);
        self.service.step(&approach, received, &rules);
        if self.source == PlanSource::Internal {
            self.read_service();
        }
        if !self.service.has_course(approach.published) {
            self.guidance = None;
        }
    }

    /// Another leg begins. On the way in the approach is flown at its published level again.
    pub(super) fn renew_service(&mut self) {
        if !self.past_final_fix() && !self.on_missed() {
            self.service = ApproachService::new();
        }
    }

    /// The crew has read what became of the approach.
    pub(super) const fn read_service(&mut self) {
        self.service.read();
    }

    /// What the crew is told of the level of the approach that is flown.
    pub(super) fn told_of_service(&self) -> Option<ServiceMessage> {
        if !self.approach_active() || self.on_missed() {
            return None;
        }
        match self.service.level() {
            ServiceLevel::Published => None,
            ServiceLevel::LateralAlone => Some(ServiceMessage::Downgraded),
            ServiceLevel::Ended => Some(ServiceMessage::Ended),
        }
    }

    /// The path down of the approach guides with a `fix`.
    pub(super) fn has_path(&self, fix: &GpsFix) -> bool {
        let loaded = self.approach();
        fix.altitude_ft.is_some()
            && loaded.is_some_and(|loaded| {
                let received = reception_for(loaded.guidance, Some(fix));
                self.service.path(loaded.guidance, received) == ServicePath::Guides
            })
    }

    /// The approach is flown at the level it is published with.
    pub(super) fn is_as_published(&self) -> bool {
        self.service.level() == ServiceLevel::Published
    }

    /// The glidepath is lost for good, with the final approach fix behind.
    pub(in crate::suite) fn glidepath_lost(&self) -> bool {
        self.has_glidepath()
            && !self.is_as_published()
            && !self.is_suspended()
            && self.past_final_fix()
    }
}
