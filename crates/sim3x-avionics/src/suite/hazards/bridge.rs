//! Thin bridge from Sim3X hazard types and `NavDb` to `avionics-terrain`.

use alloc::vec::Vec;
use core::ops::ControlFlow;

use avionics_base::earth::LatLon;
use avionics_base::memory::Ident;
use avionics_base::navdata::{
    Airport, Ended, Found, NavDb as CoreNavDb, NavDbError, NavPoint, Obstacle, PointKind, Runway,
    RunwayEnd, RunwayLights, RunwaySurface, Site, Usage,
};
use avionics_terrain::{
    AlertLevel as CoreLevel, Call, CautionElevation as CoreCaution, HazardAlert as CoreAlert,
    HazardKind as CoreKind, LookAhead as CoreLookAhead, LookOutcome, Ownship,
    Sensitivity as CoreSensitivity, TerrainSetup as CoreSetup,
};

use super::{HazardAlert, HazardKind, Surroundings};
use crate::navdata::{NavDb, PointKind as SimKind};
use crate::suite::alerts::{AlertLevel, Sound};
use crate::suite::settings::{CautionElevation, LookAhead, Sensitivity, TerrainSetup};

#[derive(Default)]
pub(super) struct Look {
    pub(super) to_runway: bool,
    pub(super) alert: Option<HazardAlert>,
    pub(super) uncharted: bool,
}

pub(super) fn look(around: &Surroundings<'_>, setup: &TerrainSetup, db: &dyn NavDb) -> Look {
    let Some(fix) = around.fix else {
        return Look::default();
    };
    let ownship = Ownship {
        at: fix.at,
        altitude_ft: fix.altitude_ft,
        above_ground_ft: around.above_ground_ft,
        track_deg: fix.track_deg,
        ground_speed_kt: fix.ground_speed_kt,
        vertical_fpm: fix.vertical_fpm,
        air_vs_fpm: around.vs_fpm,
        on_ground: around.on_ground,
        terrain_failed: around.terrain_failed,
    };
    let user_airports: Vec<LatLon> = around
        .user_points
        .iter()
        .filter(|point| point.is_airport())
        .map(|point| point.at)
        .collect();
    let outcome: LookOutcome =
        avionics_terrain::look(&ownship, &user_airports, &core_setup(setup), &DbBridge(db));
    Look {
        to_runway: outcome.to_runway,
        alert: outcome.alert.map(from_core_alert),
        uncharted: outcome.uncharted,
    }
}

pub(super) fn is_wanted(setup: &TerrainSetup, alert: &HazardAlert) -> bool {
    avionics_terrain::is_wanted(&core_setup(setup), &to_core_alert(*alert))
}

pub(super) const fn core_alert(alert: HazardAlert) -> CoreAlert {
    to_core_alert(alert)
}

pub(super) const fn sound_of(call: Call) -> Sound {
    match call {
        Call::CautionTerrain => Sound::CautionTerrain,
        Call::CautionTerrainAhead => Sound::CautionTerrainAhead,
        Call::TerrainPullUp => Sound::TerrainPullUp,
        Call::TerrainTwicePullUp => Sound::TerrainTwicePullUp,
        Call::CautionObstacle => Sound::CautionObstacle,
        Call::CautionObstacleAhead => Sound::CautionObstacleAhead,
        Call::ObstaclePullUp => Sound::ObstaclePullUp,
        Call::ObstacleTwicePullUp => Sound::ObstacleTwicePullUp,
        Call::CautionSinkRate => Sound::CautionSinkRate,
        Call::SinkRatePullUp => Sound::SinkRatePullUp,
        Call::PullUp => Sound::PullUp,
    }
}

const fn core_setup(setup: &TerrainSetup) -> CoreSetup {
    CoreSetup {
        alerts: setup.alerts,
        caution: match setup.caution {
            CautionElevation::Below500 => CoreCaution::Below500,
            CautionElevation::Below750 => CoreCaution::Below750,
            CautionElevation::Below1000 => CoreCaution::Below1000,
        },
        look_ahead: match setup.look_ahead {
            LookAhead::Seconds60 => CoreLookAhead::Seconds60,
            LookAhead::Seconds90 => CoreLookAhead::Seconds90,
            LookAhead::Seconds120 => CoreLookAhead::Seconds120,
        },
        ground: core_sensitivity(setup.ground),
        obstacles: core_sensitivity(setup.obstacles),
        descent_rate: core_sensitivity(setup.descent_rate),
        profile: setup.profile,
    }
}

const fn core_sensitivity(value: Sensitivity) -> CoreSensitivity {
    match value {
        Sensitivity::Off => CoreSensitivity::Off,
        Sensitivity::Low => CoreSensitivity::Low,
        Sensitivity::Medium => CoreSensitivity::Medium,
        Sensitivity::High => CoreSensitivity::High,
    }
}

const fn from_core_alert(alert: CoreAlert) -> HazardAlert {
    HazardAlert {
        kind: match alert.kind {
            CoreKind::Terrain => HazardKind::Terrain,
            CoreKind::Obstacle => HazardKind::Obstacle,
            CoreKind::DescentRate => HazardKind::DescentRate,
        },
        level: match alert.level {
            CoreLevel::Caution => AlertLevel::Caution,
            CoreLevel::Warning => AlertLevel::Warning,
        },
        pressing: alert.pressing,
        at: alert.at,
    }
}

const fn to_core_alert(alert: HazardAlert) -> CoreAlert {
    CoreAlert {
        kind: match alert.kind {
            HazardKind::Terrain => CoreKind::Terrain,
            HazardKind::Obstacle => CoreKind::Obstacle,
            HazardKind::DescentRate => CoreKind::DescentRate,
        },
        level: match alert.level {
            AlertLevel::Warning => CoreLevel::Warning,
            AlertLevel::Safe | AlertLevel::Advisory | AlertLevel::Caution => CoreLevel::Caution,
        },
        pressing: alert.pressing,
        at: alert.at,
    }
}

struct DbBridge<'a>(&'a dyn NavDb);

impl CoreNavDb for DbBridge<'_> {
    fn nearest(
        &self,
        kind: PointKind,
        near: LatLon,
        most: usize,
        each: &mut dyn FnMut(&NavPoint) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        let sim_kind = match kind {
            PointKind::Airport => SimKind::Airport,
            _ => return Ok(WHOLE),
        };
        for point in self.0.nearest(sim_kind, near, most) {
            let ident = ident_of(&point.ident);
            let mut converted = NavPoint::new(ident, PointKind::Airport, point.at);
            converted.elevation_ft = point.elevation_ft;
            if each(&converted).is_break() {
                break;
            }
        }
        Ok(WHOLE)
    }

    fn airport(&self, ident: &str, take: &mut dyn FnMut(&Airport<'_>)) -> Result<bool, NavDbError> {
        let Some(airport) = self.0.airport(ident) else {
            return Ok(false);
        };
        let runways: Vec<Runway<'_>> = airport
            .runways
            .iter()
            .map(|runway| Runway {
                length_ft: runway.length_ft,
                width_ft: runway.width_ft,
                surface: RunwaySurface::Unknown,
                lights: RunwayLights::Unknown,
                ends: runway.ends.each_ref().map(|end| RunwayEnd {
                    ident: &end.ident,
                    threshold: end.threshold,
                    course_deg: end.course_deg,
                    elevation_ft: end.elevation_ft,
                    displaced_ft: end.displaced_ft,
                    traffic: None,
                }),
            })
            .collect();
        let point = NavPoint::new(
            ident_of(&airport.point.ident),
            PointKind::Airport,
            airport.point.at,
        );
        let core_airport = Airport {
            point,
            city: &airport.city,
            usage: Usage::Unknown,
            site: Site::Land,
            fuel: airport.fuel,
            fuels: &[],
            runways: &runways,
            frequencies: &[],
            time_zone: None,
        };
        take(&core_airport);
        Ok(true)
    }

    fn obstacles(
        &self,
        near: LatLon,
        radius_nm: f64,
        most: usize,
        each: &mut dyn FnMut(&Obstacle) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        for obstacle in self.0.obstacles(near, radius_nm).into_iter().take(most) {
            let core_obstacle = Obstacle {
                at: obstacle.at,
                top_msl_ft: obstacle.top_msl_ft,
                height_ft: obstacle.height_ft,
                lighted: obstacle.lighted,
            };
            if each(&core_obstacle).is_break() {
                break;
            }
        }
        Ok(WHOLE)
    }

    fn terrain_ft(&self, at: LatLon) -> Result<Option<f64>, NavDbError> {
        Ok(self.0.terrain_ft(at))
    }
}

const WHOLE: Found = Found {
    ended: Ended::All,
    left_out: 0,
    covered: true,
};

fn ident_of(text: &str) -> Ident {
    let mut end = text.len().min(16);
    while end > 0 && !text.is_char_boundary(end) {
        end = end.saturating_sub(1);
    }
    text.get(..end)
        .and_then(|cut| Ident::new(cut).ok())
        .unwrap_or(Ident::EMPTY)
}
