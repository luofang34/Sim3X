//! What the flight director reads of the avionics.

use crate::navdata::ApproachGuidance;
use crate::suite::Suite;
use crate::suite::afcs::{
    Air, Attitude, Course, Descent, DescentBar, DescentPath, GlideSlope, Glidepath, Guide, Plan,
    ReceiverBar, Servos, Situation, Steering,
};
use crate::suite::fms::{GpsGuidance, PlanSource};
use crate::suite::nav::{LocalizerSwitch, NavSource, SourceKind, VerticalKind};
use crate::suite::vnav::VnavPath;

impl Suite {
    /// What the flight director reads.
    pub(in crate::suite) fn situation(&self) -> Situation<'_> {
        let (sensed, flight) = (&self.sensed, &self.flight);
        Situation {
            attitude: sensed.attitude.map(|attitude| Attitude {
                pitch_deg: attitude.pitch_deg,
                roll_deg: attitude.roll_deg,
                heading_deg: attitude.heading_deg,
            }),
            air: sensed.air.map(|air| Air {
                ias_kt: air.ias_kt,
                vs_fpm: air.vs_fpm,
            }),
            altitude_ft: flight.altitude_ft,
            tas_kt: flight.tas_kt,
            accel_kt_s: flight.accel_kt_s,
            track_deg: flight.track_deg,
            ground_speed_kt: sensed.gps.map(|fix| fix.ground_speed_kt),
            above_ground_ft: flight.above_ground_ft,
            variation_deg: flight.variation_deg,
            uptime_s: sensed.uptime_s,
            on_ground: sensed.on_ground,
            stands: sensed.stands(),
            servos: Servos {
                available: sensed.servos.available,
                unpowered: sensed.servos.unpowered,
                trim_failed: sensed.servos.trim_failed,
                disconnect_held: sensed.servos.disconnect_held,
                trim_switch: sensed.servos.trim_switch,
            },
            course: self.course(),
            plan: self.plan(),
            descent: self.descent(),
            // While nothing is selected there is no altitude to level off at.
            selected_ft: self.selections.altitude_ft.unwrap_or(f64::INFINITY),
            limits: &self.aircraft.autopilot,
            speed_unit: self.aircraft.speed_unit,
        }
    }

    fn course(&self) -> Course {
        let cdi = &self.nav.cdi;
        // What a receiver gives is flown only by an aircraft that knows where it is, and only
        // with a navigation database aboard.
        let barred = if self.sensed.gps.is_none() {
            Some(ReceiverBar::NoPosition)
        } else {
            let has_database = self.installed.has_navigation();
            (!has_database).then_some(ReceiverBar::NoDatabase)
        };
        Course {
            guide: match cdi.kind {
                SourceKind::Gps => Guide::Gps,
                SourceKind::Vor => Guide::Vor,
                SourceKind::Localizer => Guide::Localizer,
            },
            deg: cdi.course_deg,
            needle: cdi.right,
            beside_nm: cdi.across_nm,
            station_nm: cdi.station_nm,
            is_heading: cdi.on_heading,
            barred,
            glide_slope: self.glide_slope(),
        }
    }

    fn glide_slope(&self) -> Option<GlideSlope> {
        let up = self.path_shown(VerticalKind::Glideslope)?;
        let path = self.fms.final_path;
        let here = self.sensed.gps.map(|fix| fix.at);
        let descent = path.and_then(|path| path.descent);
        Some(GlideSlope {
            up,
            runway_nm: path.zip(here).map(|(path, at)| at.distance_nm(path.end)),
            angle_deg: descent.map(|descent| descent.angle_deg),
        })
    }

    /// Where the path of `kind` lies as a fraction of full scale, while it is shown as the one
    /// to fly.
    fn path_shown(&self, kind: VerticalKind) -> Option<f64> {
        let shown = self.nav.vdi.filter(|vdi| vdi.kind == kind && !vdi.preview);
        shown.and_then(|vdi| vdi.up)
    }

    fn plan(&self) -> Plan {
        let (nav, fms) = (&self.nav, &self.fms);
        let approach = fms.approach().filter(|_| !fms.on_missed());
        let approach = approach.map(|loaded| loaded.guidance);
        let has_localizer = matches!(
            approach,
            Some(ApproachGuidance::Ils | ApproachGuidance::Localizer)
        );
        let glidepath = self
            .path_shown(VerticalKind::Glidepath)
            .and(fms.glidepath)
            .map(|path| Glidepath {
                up: path.up,
                up_ft: path.up_ft,
                path_fpm: path.path_fpm,
            });
        let of_navigator = fms.source == PlanSource::Navigator;
        Plan {
            steering: fms.guidance.map(steering),
            steers_by_bank: of_navigator,
            is_descent_along_it: of_navigator,
            approach,
            glidepath,
            is_glidepath_lost: fms.glidepath_lost(),
            is_localizer_ahead: has_localizer
                && fms.navigator.captures_localizer
                && nav.source == NavSource::Gps
                && nav.localizer_switch != LocalizerSwitch::ByHand,
            has_changed_to_localizer: nav.localizer_switch == LocalizerSwitch::Automatic,
            is_past_final_fix: fms.past_final_fix(),
            is_suspended: fms.is_suspended(),
            is_course_held: fms.obs_deg().is_some(),
        }
    }

    fn descent(&self) -> Option<Descent> {
        self.vnav.profile.as_ref()?;
        let navigator = &self.sensed.navigator;
        let leads = self.fms.source == PlanSource::Navigator;
        let barred = if leads && navigator.dead_reckoning {
            Some(DescentBar::DeadReckoning)
        } else if leads && navigator.parallel_track {
            Some(DescentBar::ParallelTrack)
        } else {
            self.vnav.limit.map(|_| DescentBar::NoPath)
        };
        Some(Descent {
            path: self.vnav.path.map(descent_path),
            barred,
        })
    }
}

fn steering(guidance: GpsGuidance) -> Steering {
    guidance.heading.map_or(
        Steering::Line {
            course_deg: guidance.course_deg,
            beside_nm: guidance.across_nm.unwrap_or(0.0),
            bend_nm: guidance.bend_nm,
        },
        |heading| Steering::Heading {
            deg: heading.deg,
            turn: heading.turn,
        },
    )
}

const fn descent_path(path: VnavPath) -> DescentPath {
    DescentPath {
        target_ft: path.target_ft,
        above_ft: path.above_ft,
        is_near_end: path.near_target,
        path_fpm: path.path_fpm,
    }
}
