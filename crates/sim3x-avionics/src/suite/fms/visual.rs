//! Visual approach procedures synthesized from runway geometry (190-01004-03 Rev. P, sec. 6.13).
//!
//! Each runway end receives a straight-in advisory approach aligned with its extended centerline
//! using a default 3.0° glidepath angle and 50 ft threshold crossing height. Advisory vertical
//! guidance requires valid terrain data and no terrain or obstacle penetration within 3 NM of the
//! threshold; lateral guidance is always available.

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;
use libm::tan;

use crate::earth::{FEET_PER_NM, wrap_360};
use crate::navdata::{
    AltitudeLimit, ApproachGuidance, FixRole, Ident, NavDb, NavPoint, PointKind, ProcedureHead,
    ProcedureKind, ProcedureLeg, RunwayEnd,
};

use super::approach::{FinalDescent, FinalPath, runway_end};

/// Prefix used for synthesized visual approach keys and titles.
pub const VISUAL_PREFIX: &str = "VISUAL ";
/// Default visual approach glidepath angle, degrees.
pub const VISUAL_GPA_DEG: f64 = 3.0;
/// Default visual approach threshold crossing height, feet.
pub const VISUAL_TCH_FT: f64 = 50.0;
/// Distance from the threshold to the synthesized straight-in final fix, nautical miles.
pub const STRAIGHT_IN_NM: f64 = 3.0;
/// Maximum distance from the threshold over which vertical guidance obstructions are checked.
const OBSTACLE_MAX_NM: f64 = 28.0;
/// Distance within which an obstruction suppresses advisory vertical guidance, nautical miles.
const OBSTACLE_CLEAR_MIN_NM: f64 = 3.0;
/// Spacing between terrain samples along the final approach centerline, nautical miles.
const SAMPLE_STEP_NM: f64 = 0.5;
/// Number of terrain samples from 0.5 NM through 28.0 NM.
const TERRAIN_STEPS: u32 = 56;
/// Half-width of the centerline corridor checked for obstacles, nautical miles.
const OBSTACLE_CORRIDOR_NM: f64 = 0.5;

/// Whether `key` names a synthesized visual approach.
#[must_use]
pub fn is_visual_key(key: &str) -> bool {
    key.starts_with(VISUAL_PREFIX)
}

/// Returns a synthesized visual approach head for every runway end of `airport`.
#[must_use]
pub fn visual_approaches(airport: &str, db: &dyn NavDb) -> Vec<ProcedureHead> {
    let Some(info) = db.airport(airport) else {
        return Vec::new();
    };
    let ends = info.runways.iter().flat_map(|runway| &runway.ends);
    ends.map(head_for).collect()
}

/// Builds the straight-in final fix and threshold legs for a synthesized visual approach `key` at
/// `airport`, returning `None` if `key` does not match a runway end there.
#[must_use]
pub fn visual_legs(
    airport: &str,
    key: &str,
    db: &dyn NavDb,
) -> Option<(ProcedureHead, Vec<ProcedureLeg>)> {
    let runway_ident = key.strip_prefix(VISUAL_PREFIX)?;
    let info = db.airport(airport)?;
    let end = runway_end(&info, runway_ident)?;
    let recip_deg = wrap_360(end.course_deg + 180.0);
    let slope_ft_per_nm = tan(VISUAL_GPA_DEG.to_radians()) * FEET_PER_NM;
    let threshold_ft = end.elevation_ft + VISUAL_TCH_FT;
    let faf_alt_ft = threshold_ft + STRAIGHT_IN_NM * slope_ft_per_nm;
    let faf_ident = Ident::new(&format!("VFF{}", end.ident)).ok()?;
    let rw_ident = Ident::new(&format!("RW{}", end.ident)).ok()?;
    let faf_pos = end.threshold.moved(recip_deg, STRAIGHT_IN_NM);
    let mut faf_leg = ProcedureLeg::to(
        NavPoint::new(faf_ident, PointKind::Fix, faf_pos),
        FixRole::Final,
    );
    faf_leg.leg.altitude = Some(AltitudeLimit::At(faf_alt_ft));
    let mut rw_leg = ProcedureLeg::to(
        NavPoint::new(rw_ident, PointKind::Fix, end.threshold),
        FixRole::MissedApproachPoint,
    );
    rw_leg.leg.altitude = Some(AltitudeLimit::At(threshold_ft));
    rw_leg.leg.angle_deg = visual_vertical_limit_nm(end, db).map(|_| -VISUAL_GPA_DEG);
    Some((head_for(end), vec![faf_leg, rw_leg]))
}

/// Distance from the threshold, nautical miles, over which advisory vertical guidance is clear of
/// terrain and obstacles along `end`'s final approach path.
///
/// Returns `None` when terrain data is missing inside the 3 NM inner segment or when terrain or an
/// obstacle penetrates the 3.0° glidepath within 3 NM. Obstructions beyond 3 NM shorten the clear
/// distance up to a maximum of 28 NM.
#[must_use]
pub fn visual_vertical_limit_nm(end: &RunwayEnd, db: &dyn NavDb) -> Option<f64> {
    let recip_deg = wrap_360(end.course_deg + 180.0);
    let slope_ft_per_nm = tan(VISUAL_GPA_DEG.to_radians()) * FEET_PER_NM;
    let threshold_ft = end.elevation_ft + VISUAL_TCH_FT;
    let mut limit_nm = OBSTACLE_MAX_NM;

    for step in 1..=TERRAIN_STEPS {
        let dist_nm = f64::from(step) * SAMPLE_STEP_NM;
        let sample = end.threshold.moved(recip_deg, dist_nm);
        let Some(terrain_ft) = db.terrain_ft(sample) else {
            if dist_nm <= OBSTACLE_CLEAR_MIN_NM {
                return None;
            }
            limit_nm = limit_nm.min(dist_nm - SAMPLE_STEP_NM);
            break;
        };
        let glide_ft = threshold_ft + dist_nm * slope_ft_per_nm;
        if terrain_ft > glide_ft {
            if dist_nm <= OBSTACLE_CLEAR_MIN_NM {
                return None;
            }
            limit_nm = limit_nm.min(dist_nm);
            break;
        }
    }

    for obs in db.obstacles(end.threshold, OBSTACLE_MAX_NM) {
        let rel = obs.at.about(end.threshold, end.course_deg);
        let out_nm = -rel.along_nm;
        if !(0.0..=OBSTACLE_MAX_NM).contains(&out_nm) || rel.across_nm.abs() > OBSTACLE_CORRIDOR_NM
        {
            continue;
        }
        let glide_ft = threshold_ft + out_nm * slope_ft_per_nm;
        if obs.top_msl_ft > glide_ft {
            if out_nm <= OBSTACLE_CLEAR_MIN_NM {
                return None;
            }
            limit_nm = limit_nm.min(out_nm);
        }
    }

    (limit_nm >= OBSTACLE_CLEAR_MIN_NM).then_some(limit_nm)
}

/// The final path for a synthesized visual approach to `end`.
pub(super) fn visual_final_path(end: &RunwayEnd, db: &dyn NavDb) -> FinalPath {
    let descent = visual_vertical_limit_nm(end, db).map(|_| FinalDescent {
        altitude_ft: end.elevation_ft + VISUAL_TCH_FT,
        angle_deg: VISUAL_GPA_DEG,
    });
    FinalPath {
        end: end.threshold,
        course_deg: end.course_deg,
        descent,
        width: None,
    }
}

fn head_for(end: &RunwayEnd) -> ProcedureHead {
    let title = format!("{VISUAL_PREFIX}{}", end.ident);
    ProcedureHead {
        key: title.clone(),
        title,
        kind: ProcedureKind::Approach,
        runway: Some(end.ident.clone()),
        guidance: ApproachGuidance::Visual,
        also: Vec::new(),
        transitions: Vec::new(),
    }
}
