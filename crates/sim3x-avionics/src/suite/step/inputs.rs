//! What the autopilot is given of the avionics.

use avionics_base::readings::{
    AirData, Airframe, Attitude, Axis, Failure, Heading, Message, Quantity, Range, Reading, Servo,
    Track, TrimSwitch, UnitKind, Variation, Yoke,
};
use avionics_base::time::Time;

use crate::earth::wrap_360;
use crate::navdata::ApproachGuidance;
use crate::suite::Suite;
use crate::suite::afcs::inputs::{
    AboveGround, Controller, Course, Descent, DescentBar, DescentPath, Displays, GlideSlope,
    Glidepath, Guide, Inputs, Plan, ReceiverBar, Selected, Servos, Steering, Units, WorkedOut,
};
use crate::suite::fms::{GpsGuidance, PlanLeg, PlanSource};
use crate::suite::nav::{LocalizerSwitch, NavSource, SourceKind, VerticalKind};
use crate::suite::vnav::{VnavLimit, route};

/// No sensor gives a number beyond this. What the display senses has been checked where it came
/// in.
const MOST: f64 = 1.0e7;

/// What a sensor says that gives `value`.
fn says<Q: Quantity>(value: f64) -> Reading<Q> {
    let range = Range::new(-MOST, MOST);
    range.map_or_else(Reading::no_data, |range| Reading::measured(value, range))
}

/// What one says that may have nothing to give.
fn may_say<Q: Quantity>(value: Option<f64>) -> Reading<Q> {
    value.map_or_else(Reading::no_data, says)
}

/// What the unit of `kind` says of what was measured `now`.
fn told<T>(now: Time, kind: UnitKind, body: T) -> Option<Message<T>> {
    Some(Message::measured(now, kind, 1, body))
}

impl Suite {
    /// What the autopilot is given as it is `now`. The display hears all of it together, once in
    /// a step.
    pub(in crate::suite) fn inputs(&self, now: Time) -> Inputs {
        let flight = &self.flight;
        let height = AboveGround {
            height: may_say(flight.above_ground_ft),
        };
        let variation = Variation {
            east: says(flight.variation_deg),
        };
        let airframe = Airframe {
            on_ground: Reading::told(self.sensed.on_ground),
            ..Airframe::default()
        };
        Inputs {
            attitude: self.attitude(now),
            heading: self.heading(now),
            air: self.air(now),
            worked_out: self.worked_out(now),
            ground: self.ground(now),
            airframe: told(now, UnitKind::Airframe, airframe),
            servos: self.servos(now),
            yoke: told(now, UnitKind::Yoke, self.yoke()),
            above_ground: told(now, UnitKind::SatelliteReceiver, height),
            variation: told(now, UnitKind::SatelliteReceiver, variation),
            stall: None,
            // Where the display knows a height above the ground, it knows the place for it.
            is_place_trusted: true,
            units: self.units(),
            course: Some(self.course()),
            plan: Some(self.plan()),
            descent: self.descent(),
            selected: Selected {
                altitude_ft: self.selections.altitude_ft,
                heading_deg: self.selections.heading_deg,
                heading_turn_deg: self.selections.heading_turn_deg,
            },
        }
    }

    fn attitude(&self, now: Time) -> Option<Message<Attitude>> {
        let attitude = self.sensed.attitude?;
        let body = Attitude {
            pitch: says(attitude.pitch_deg),
            bank: says(attitude.roll_deg),
            ..Attitude::default()
        };
        told(now, UnitKind::Attitude, body)
    }

    fn heading(&self, now: Time) -> Option<Message<Heading>> {
        let deg = self.sensed.attitude?.heading_deg?;
        let body = Heading {
            magnetic: says(wrap_360(deg)),
            ..Heading::default()
        };
        told(now, UnitKind::Magnetometer, body)
    }

    fn air(&self, now: Time) -> Option<Message<AirData>> {
        let air = self.sensed.air?;
        let body = AirData {
            airspeed: says(air.ias_kt),
            vertical_speed: says(air.vs_fpm),
            ..AirData::default()
        };
        told(now, UnitKind::AirData, body)
    }

    fn worked_out(&self, now: Time) -> Option<Message<WorkedOut>> {
        self.sensed.air?;
        let flight = &self.flight;
        let body = WorkedOut {
            altitude: may_say(flight.altitude_ft),
            true_airspeed: may_say(flight.tas_kt),
            acceleration: says(flight.accel_kt_s),
        };
        told(now, UnitKind::AirData, body)
    }

    fn ground(&self, now: Time) -> Option<Message<Track>> {
        let fix = self.sensed.gps.as_ref()?;
        let body = Track {
            true_track: says(wrap_360(fix.track_deg)),
            ground_speed: says(fix.ground_speed_kt),
        };
        told(now, UnitKind::SatelliteReceiver, body)
    }

    const fn units(&self) -> Units {
        Units {
            autopilot: if self.sensed.servos.unpowered {
                Controller::Unpowered
            } else {
                Controller::Works
            },
            displays: if self.status.display.is_on() {
                Displays::Own
            } else {
                Displays::Dark
            },
        }
    }

    fn servos(&self, now: Time) -> Servos {
        let servos = &self.sensed.servos;
        let says = |axis, is_ready| {
            let body = Servo {
                is_ready,
                ..Servo::default()
            };
            told(now, UnitKind::Servo(axis), body)
        };
        let is_ready = Reading::told(servos.available);
        let trims = if servos.trim_failed {
            Reading::failed(Failure::Told)
        } else {
            Reading::told(true)
        };
        Servos {
            roll: says(Axis::Roll, is_ready),
            pitch: says(Axis::Pitch, is_ready),
            yaw: says(Axis::Yaw, is_ready),
            pitch_trim: says(Axis::PitchTrim, trims),
        }
    }

    /// The buttons of the yoke. Which way the trim is asked to run is not told to the display, for
    /// the switch is wired to the servo.
    fn yoke(&self) -> Yoke {
        let servos = &self.sensed.servos;
        Yoke {
            disconnect: Reading::told(servos.disconnect_held),
            trim: Reading::told(TrimSwitch {
                arm: servos.trim_switch,
                up: false,
                down: false,
            }),
            ..Yoke::default()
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
            course_deg: cdi.course_deg,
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
            // The values of this autopilot ask for nothing of its own on an arc.
            arc: None,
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
        let profile = self.vnav.profile.as_ref()?;
        let navigator = &self.sensed.navigator;
        let leads = self.fms.source == PlanSource::Navigator;
        let barred = if leads && navigator.dead_reckoning {
            Some(DescentBar::DeadReckoning)
        } else if leads && navigator.parallel_track {
            Some(DescentBar::ParallelTrack)
        } else {
            self.vnav.limit.map(bar)
        };
        let is_end = |leg: &PlanLeg| {
            leg.ends_at()
                .is_some_and(|at| *at.ident == *profile.waypoint)
        };
        let end = route(&self.fms).iter().position(is_end);
        let end = end.and_then(|place| u32::try_from(place).ok());
        Some(Descent {
            path: self.vnav.path.map(|path| DescentPath {
                end: end.unwrap_or(u32::MAX),
                target_ft: path.target_ft,
                // The values of this autopilot ask for nothing that follows from these two, so they
                // are not told as the plan has them.
                is_direct: false,
                goes_on: false,
                above_ft: path.above_ft,
                is_near_end: path.near_target,
                path_fpm: path.path_fpm,
            }),
            barred,
            is_along_plan: leads,
        })
    }
}

const fn bar(limit: VnavLimit) -> DescentBar {
    match limit {
        VnavLimit::Leg => DescentBar::LegWithoutPath,
        VnavLimit::CrossTrack => DescentBar::BesidePlan,
        VnavLimit::TrackAngle => DescentBar::AcrossPlan,
        VnavLimit::Altitude => DescentBar::NoAltitude,
        // The descent waits while the navigator does not say itself that it flies beside the plan.
        VnavLimit::Parallel => DescentBar::NoGuidance,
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
            heading_deg: heading.deg,
            side: heading.turn,
        },
    )
}
