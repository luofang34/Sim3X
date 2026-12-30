//! The final path of an approach and the vertical guidance down it.

use avionics_base::readings::Feet;
use avionics_systems::landing::Landing;
use libm::{atan2, tan};
use serde::{Deserialize, Serialize};

use crate::earth::{FEET_PER_METRE, FEET_PER_NM, LatLon, wrap_180, wrap_360};
use crate::legs::Path;
use crate::navdata::{
    Airport, ApproachGuidance, FixRole, NavDb, PathPoint, ProcedureKind, ProcedureLeg, RunwayEnd,
};
use crate::sensed::GpsFix;

use super::{FlightPhase, LoadedProcedure, Navigation, PointOrigin};

/// Full-scale deviation as a fraction of the path angle.
const FULL_SCALE_RATIO: f64 = 0.25;
/// Least full-scale deviation close in, feet.
const MIN_FULL_SCALE_FT: f64 = 50.0;
/// Farthest from its end the path is shown, nautical miles.
const RANGE_NM: f64 = 20.0;
/// Widest angle off the final course the path is shown at, degrees.
const SECTOR_DEG: f64 = 35.0;
/// A path point whose path lies farther than this above or below that of the published legs is
/// damaged, feet. No document gives a figure; those that are sound agree within twenty.
const DAMAGED_FT: f64 = 50.0;
/// The course of a path point opens from this far behind the second place on its line, feet.
const OPENS_BEHIND_FT: f64 = 305.0 * FEET_PER_METRE;
/// Lower than the path at the final approach fix by more than this is too low, feet.
const LOW_FT: f64 = 50.0 * FEET_PER_METRE;

/// The straight path an approach comes down.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FinalPath {
    /// Where it ends: at the runway threshold, or at the missed approach point of an approach
    /// that leads to no runway.
    pub end: LatLon,
    /// True final course, degrees.
    pub course_deg: f64,
    /// The way down, where one is published.
    pub descent: Option<FinalDescent>,
    /// How wide it is, where that is published.
    pub width: Option<CourseWidth>,
}

/// Where the needle is at full scale beside a final course.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CourseWidth {
    /// How far beside the end of the path, feet.
    pub at_end_ft: f64,
    /// The angle to the course at which that grows before the end, degrees.
    pub opens_deg: f64,
}

impl CourseWidth {
    /// Full scale `out_nm` nautical miles before the end of the path, nautical miles.
    pub(super) fn full_scale_nm(self, out_nm: f64) -> f64 {
        self.at_end_ft / FEET_PER_NM + out_nm * tan(self.opens_deg.to_radians())
    }

    /// That of the path point `record`.
    fn recorded(record: &PathPoint) -> Self {
        let long_ft = record.threshold.distance_nm(record.beyond) * FEET_PER_NM + OPENS_BEHIND_FT;
        Self {
            at_end_ft: record.half_width_ft,
            opens_deg: atan2(record.half_width_ft, long_ft).to_degrees(),
        }
    }
}

/// The way down a final course.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FinalDescent {
    /// Altitude of the path over its end, feet above mean sea level.
    pub altitude_ft: f64,
    /// Its angle, degrees.
    pub angle_deg: f64,
}

/// Deviation from the path.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GlidepathSignal {
    /// Height of the path above the aircraft, feet.
    pub up_ft: f64,
    /// The same as a fraction of full scale, up positive, not limited.
    pub up: f64,
    /// Rate of descent that keeps the path at the present ground speed, feet per minute.
    pub path_fpm: f64,
}

impl FinalDescent {
    /// Feet for each nautical mile.
    fn slope(self) -> f64 {
        tan(self.angle_deg.to_radians()) * FEET_PER_NM
    }

    /// Its altitude `out_nm` nautical miles before its end, feet.
    fn height_ft(self, out_nm: f64) -> f64 {
        self.altitude_ft + out_nm * self.slope()
    }

    /// Down to the end of a path on `course_deg` as the `leg` to the missed approach point has
    /// it: through the fix of that leg, which can lie before the runway.
    fn published(leg: &ProcedureLeg, end: LatLon, course_deg: f64) -> Option<Self> {
        let leg = &leg.leg;
        let angle_deg = leg.angle_deg.map(|deg| -deg).filter(|deg| *deg > 0.0)?;
        let through = Self {
            altitude_ft: leg.altitude?.named_ft(),
            angle_deg,
        };
        let behind_nm = leg.ends_at()?.at.about(end, course_deg).along_nm;
        Some(Self {
            altitude_ft: through.height_ft(behind_nm),
            angle_deg,
        })
    }

    /// Over the threshold of the path point `record`.
    fn recorded(record: &PathPoint) -> Option<Self> {
        Some(Self {
            altitude_ft: record.elevation_ft + record.crossing_ft,
            angle_deg: record.angle_deg?,
        })
    }
}

impl FinalPath {
    /// The last part of an approach along its `legs`, to the threshold of the `runway` if it
    /// leads to one. Its path point is the `record`, if it has one.
    ///
    /// A receiver flies an LPV approach down the path of its path point. The way down of every
    /// other approach is that of its published leg to the missed approach point.
    #[must_use]
    pub fn of(
        guidance: ApproachGuidance,
        legs: &[ProcedureLeg],
        runway: Option<&RunwayEnd>,
        record: Option<&PathPoint>,
    ) -> Option<Self> {
        let last = last_leg(legs);
        let point = last.and_then(|last| Some(last.leg.ends_at()?.at));
        let end = runway.map(|runway| runway.threshold).or(point)?;
        let course_deg = last_course(legs).or(runway.map(|runway| runway.course_deg))?;
        let descent = last.and_then(|leg| FinalDescent::published(leg, end, course_deg));
        let published = Self {
            end,
            course_deg,
            descent,
            width: None,
        };
        let recorded = record.and_then(|record| published.recorded(guidance, record));
        Some(recorded.unwrap_or(published))
    }

    /// This path as the path point `record` has it, unless that is damaged.
    fn recorded(&self, guidance: ApproachGuidance, record: &PathPoint) -> Option<Self> {
        let end = record.threshold;
        let course_deg = end.course_deg(record.beyond);
        let end_nm = end.about(self.end, self.course_deg).along_nm;
        let here = |descent: FinalDescent| FinalDescent {
            altitude_ft: descent.height_ft(-end_nm),
            ..descent
        };
        let published = self.descent.map(here);
        let descent = if guidance == ApproachGuidance::Lpv {
            FinalDescent::recorded(record).or(published)
        } else {
            published
        };
        let heights = published.zip(FinalDescent::recorded(record));
        let is_sound = heights.is_none_or(|(published, recorded)| {
            (published.altitude_ft - recorded.altitude_ft).abs() <= DAMAGED_FT
        });
        is_sound.then_some(Self {
            end,
            course_deg,
            descent,
            width: Some(CourseWidth::recorded(record)),
        })
    }

    /// Altitude of the path `out_nm` nautical miles before its end, feet; none where no way
    /// down is published.
    #[must_use]
    pub fn height_ft(&self, out_nm: f64) -> Option<f64> {
        Some(self.descent?.height_ft(out_nm))
    }

    /// How far before its end `at` lies along the final course, nautical miles.
    #[must_use]
    pub fn out_nm(&self, at: LatLon) -> f64 {
        -at.about(self.end, self.course_deg).along_nm
    }

    /// Where the aircraft at `fix` is about the path; nowhere while its altitude is not known.
    #[must_use]
    pub fn deviation(&self, fix: &GpsFix) -> Option<GlidepathSignal> {
        let descent = self.descent?;
        let out_nm = self.out_nm(fix.at);
        if !(0.0..=RANGE_NM).contains(&out_nm) {
            return None;
        }
        let off = wrap_180(fix.at.course_deg(self.end) - self.course_deg).abs();
        if off > SECTOR_DEG && out_nm > 0.5 {
            return None;
        }
        let up_ft = descent.height_ft(out_nm) - fix.altitude_ft?;
        let full = (out_nm * descent.slope() * FULL_SCALE_RATIO).max(MIN_FULL_SCALE_FT);
        Some(GlidepathSignal {
            up_ft,
            up: up_ft / full,
            path_fpm: -fix.ground_speed_kt / 60.0 * descent.slope(),
        })
    }
}

/// The leg to the missed approach point.
fn last_leg(legs: &[ProcedureLeg]) -> Option<&ProcedureLeg> {
    let is_last = |leg: &&ProcedureLeg| leg.leg.role == FixRole::MissedApproachPoint;
    legs.iter().find(is_last)
}

/// The true course to the missed approach point from the final approach fix, or from the end of
/// the last arc behind that.
fn last_course(legs: &[ProcedureLeg]) -> Option<f64> {
    let place = |leg: &ProcedureLeg| leg.leg.ends_at().map(|fix| fix.at);
    let is_arc = |leg: &ProcedureLeg| matches!(leg.leg.path(), Path::Arc { .. });
    let mut back = legs.iter().rev();
    let to = back.find(|leg| leg.leg.role == FixRole::MissedApproachPoint)?;
    if is_arc(to) {
        return None;
    }
    let from = back.find(|leg| leg.leg.role == FixRole::Final || is_arc(leg))?;
    let (from, to) = (place(from)?, place(to)?);
    // Two fixes at one place have no course from one to the other.
    (from.distance_nm(to) > 0.1).then(|| wrap_360(to.course_deg(from) + 180.0))
}

/// Whether `end` is that of the runway `ident`, `04R`.
fn is_called(end: &RunwayEnd, ident: &str) -> bool {
    let wanted = ident.trim_start_matches("RW").trim_start_matches('0');
    end.ident.trim_start_matches('0') == wanted
}

/// The end of `airport`'s runway `ident`.
pub(super) fn runway_end<'a>(airport: &'a Airport, ident: &str) -> Option<&'a RunwayEnd> {
    let mut ends = airport.runways.iter().flat_map(|runway| &runway.ends);
    ends.find(|end| is_called(end, ident))
}

impl LoadedProcedure {
    /// The end of the runway it leads to, as a place to land at.
    pub(in crate::suite) fn runway_end(&self, db: &dyn NavDb) -> Option<Landing> {
        let airport = db.airport(&self.airport)?;
        let end = runway_end(&airport, self.runway.as_deref()?)?;
        Some(Landing {
            at: end.threshold,
            elevation: Some(Feet(end.elevation_ft)),
        })
    }

    /// Whether it leads to `end`, that of a runway of `airport`.
    #[must_use]
    pub fn leads_to(&self, airport: &str, end: &RunwayEnd) -> bool {
        let runway = self.runway.as_deref();
        self.airport == airport && runway.is_some_and(|runway| is_called(end, runway))
    }
}

impl Navigation {
    /// On the way to the final approach fix the aircraft is lower than the path is there:
    /// navigator's guide, table "Phase of Flight Annunciations". That it is told from where the
    /// approach is annunciated until the fix is assumed: behind it every aircraft is lower. A
    /// navigator that warns of terrain does not tell it; this one does not warn.
    pub(super) fn is_low_before_final(&self, fix: &GpsFix) -> bool {
        use ApproachGuidance::{LnavPlusV, LnavVnav, Lpv};
        let guidance = self.approach_guidance().filter(|_| self.is_as_published());
        let phase = self.guidance.map(|guidance| guidance.phase);
        if !matches!(guidance, Some(Lpv | LnavVnav | LnavPlusV))
            || phase != Some(FlightPhase::Approach)
            || !self.on_final()
            || self.past_final_fix()
        {
            return false;
        }
        let to = self.leg.as_ref().and_then(|leg| leg.to.place());
        let path = self.final_path.zip(to);
        let at_fix_ft = path.and_then(|(path, to)| path.height_ft(path.out_nm(to)));
        let below_ft = at_fix_ft.zip(fix.altitude_ft).map(|(path, own)| path - own);
        below_ft.is_some_and(|below_ft| below_ft > LOW_FT)
    }

    pub(super) fn vertical(&self, fix: &GpsFix) -> Option<GlidepathSignal> {
        let guidance = self.approach_guidance()?;
        if self.is_suspended() {
            return None;
        }
        if guidance == ApproachGuidance::Visual {
            return (!fix.integrity_lost)
                .then(|| self.final_path?.deviation(fix))
                .flatten();
        }
        if !self.has_path(fix) {
            return None;
        }
        self.final_path?.deviation(fix)
    }

    /// The deviation from the path of an approach whose first legs are being flown, before
    /// that path guides.
    pub(in crate::suite) fn vertical_ahead(&self, fix: &GpsFix) -> Option<GlidepathSignal> {
        let to = &self.leg.as_ref()?.to;
        let before = !self.on_final()
            && !to.role().is_missed()
            && to.origin == PointOrigin::Procedure(ProcedureKind::Approach);
        if !self.has_glidepath() || !before || self.is_suspended() || !self.has_path(fix) {
            return None;
        }
        self.final_path?.deviation(fix)
    }

    /// Altitude of the published descent over `at` on the plan's leg `index`, feet; none
    /// before the final segment, and where the approach has no vertical guidance or that has
    /// been lost.
    #[must_use]
    pub fn published_ft(&self, index: usize, at: LatLon) -> Option<f64> {
        let inbound = self.plan.is_fixed(index);
        let slope = self.has_glidepath() && self.is_as_published()
            || self
                .approach()
                .is_some_and(|loaded| loaded.guidance == ApproachGuidance::Ils);
        let path = self.final_path.filter(|_| inbound && slope)?;
        path.height_ft(path.out_nm(at))
    }

    /// The loaded approach is published with vertical satellite guidance.
    pub(super) fn has_glidepath(&self) -> bool {
        let loaded = self.approach();
        self.flies_procedures
            && loaded.is_some_and(|loaded| loaded.guidance.has_glidepath())
            && self.final_path.is_some_and(|path| path.descent.is_some())
    }
}
