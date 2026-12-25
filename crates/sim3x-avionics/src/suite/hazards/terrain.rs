//! Looking at the ground and the obstacles ahead.

use libm::ceil;

use crate::earth::{AlongAcross, LatLon};
use crate::navdata::NavDb;
use crate::suite::alerts::AlertLevel;
use crate::suite::settings::{Sensitivity, TerrainSetup};

use super::runways::{Descent, Runways};
use super::{HazardAlert, HazardKind, Surroundings, sink};

/// Farthest apart two places are at which the ground is looked at, along the way and across it,
/// nautical miles: three seconds of arc. The database does not say how fine its heights are. In
/// high country a look this fine misses a few feet of the highest ground, and seldom more than
/// twenty.
const STEP_NM: f64 = 0.05;
/// Clearance below which the aircraft is taken to meet what is ahead, feet.
const MEETS_FT: f64 = 100.0;
/// A warning is given for the nearer half of the way looked along, and is pressing in the
/// nearer half of that.
const WARNING_PART: f64 = 0.5;
/// Below this height over the ground, near a runway, nothing is said.
const LANDING_FT: f64 = 1_500.0;
/// How near that runway begins, nautical miles.
const LANDING_NM: f64 = 2.0;
/// Clearance wanted for each mile from the nearest runway, feet: half the slope of an ordinary
/// approach, so that one flown well is not cautioned against.
const APPROACH_FT_PER_NM: f64 = 160.0;
/// How far before the runway the aircraft comes down to the clearance begins to go down to
/// nothing, nautical miles. An approach of three degrees is fifty feet up where the runway
/// begins, lower than anything else may be passed over.
const SHORT_FINAL_NM: f64 = 0.5;
/// Ground speed below which nothing is looked at, knots.
const SLOW_KT: f64 = 40.0;
/// Half the width of the way looked along beside the aircraft, nautical miles, and how much
/// of the distance is added to it.
const WAY_NM: [f64; 2] = [0.15, 0.05];

/// Half the width of the way `along_nm` ahead, nautical miles.
fn half_width_nm(along_nm: f64) -> f64 {
    let [beside, widening] = WAY_NM;
    beside + along_nm * widening
}

impl Sensitivity {
    fn gives(self, alert: &HazardAlert) -> bool {
        let warning = alert.level == AlertLevel::Warning;
        match self {
            Self::Off => false,
            Self::Low => warning,
            Self::Medium => warning || alert.pressing,
            Self::High => true,
        }
    }
}

/// Keeps the most urgent alert of those that are wanted.
struct Found(Option<HazardAlert>);

impl Found {
    fn add(&mut self, alert: Option<HazardAlert>, wanted: Sensitivity) {
        let Some(alert) = alert.filter(|alert| wanted.gives(alert)) else {
            return;
        };
        if self.0.is_none_or(|was| alert.urgency() > was.urgency()) {
            self.0 = Some(alert);
        }
    }
}

/// The way ahead of the aircraft and the clearance it wants.
struct Way<'a> {
    fix: &'a crate::sensed::GpsFix,
    runways: Runways,
    /// The way down to the runway it is about to land on.
    descent: Option<Descent>,
    caution_ft: f64,
    seconds: f64,
}

impl Way<'_> {
    /// How far ahead is looked, nautical miles: not beyond the runway the aircraft comes down
    /// to.
    fn reach_nm(&self) -> f64 {
        let reach_nm = self.fix.ground_speed_kt * self.seconds / 3_600.0;
        self.descent
            .map_or(reach_nm, |descent| descent.along_nm.min(reach_nm))
    }

    /// The part of the usual clearance that is wanted `along_nm` ahead.
    fn clearance_part(&self, along_nm: f64) -> f64 {
        self.descent.map_or(1.0, |descent| {
            ((descent.along_nm - along_nm) / SHORT_FINAL_NM).clamp(0.0, 1.0)
        })
    }

    /// The clearance wanted at `place`, of which `part` is left, feet.
    fn wanted_ft(&self, place: AlongAcross, part: f64) -> f64 {
        // It goes down evenly from what is wanted where the last of the way begins.
        let least_nm = if part < 1.0 { SHORT_FINAL_NM } else { 0.0 };
        let nm = self.runways.distance_nm(place);
        let usual = nm.map(|nm| MEETS_FT + nm.max(least_nm) * APPROACH_FT_PER_NM);
        usual.map_or(self.caution_ft, |ft| ft.min(self.caution_ft)) * part
    }

    /// How long the aircraft takes for `along_nm`, seconds.
    fn seconds_to(&self, along_nm: f64) -> f64 {
        along_nm / self.fix.ground_speed_kt * 3_600.0
    }

    /// Where the aircraft will be, and how high. It is taken to climb or to sink on as it does
    /// now up to the time of a warning, and to fly level from there. That a climb is trusted as
    /// long as a sink is our own: TSO-C151b, appendix 1, 3.1.2 goes by the vertical path as it
    /// is projected and names no time. A descent to a runway leads there: that it is flown a
    /// little steeper at this moment is not taken for the way ahead.
    fn place(&self, ahead_s: f64) -> (LatLon, f64) {
        let nm = self.fix.ground_speed_kt * ahead_s / 3_600.0;
        let goes_on_s = ahead_s.min(self.seconds * WARNING_PART);
        let height = self.fix.altitude_ft + self.fix.vertical_fpm / 60.0 * goes_on_s;
        let height = self
            .descent
            .map_or(height, |descent| descent.height_ft(nm).max(height));
        (self.fix.at.moved(self.fix.track_deg, nm), height)
    }

    /// The alert of something at `at`, which is `place` about the track, whose top is at
    /// `top_ft`.
    fn judge(
        &self,
        kind: HazardKind,
        (at, top_ft): (LatLon, f64),
        place: AlongAcross,
    ) -> Option<HazardAlert> {
        let ahead_s = self.seconds_to(place.along_nm);
        let (_, height) = self.place(ahead_s);
        let clearance = height - top_ft;
        if clearance >= self.caution_ft {
            return None;
        }
        let part = self.clearance_part(place.along_nm);
        if clearance >= self.wanted_ft(place, part) {
            return None;
        }
        let meets = clearance < MEETS_FT * part;
        let warning_s = self.seconds * WARNING_PART;
        let warning = meets && ahead_s <= warning_s;
        Some(HazardAlert {
            kind,
            level: if warning {
                AlertLevel::Warning
            } else {
                AlertLevel::Caution
            },
            pressing: if warning {
                ahead_s <= warning_s / 2.0
            } else {
                meets
            },
            at: Some(at),
        })
    }
}

/// Whether the crew wants an alert of what is ahead to be given.
pub(super) fn wanted(setup: &TerrainSetup, alert: &HazardAlert) -> bool {
    match alert.kind {
        HazardKind::Terrain => setup.ground,
        HazardKind::Obstacle => setup.obstacles,
        HazardKind::DescentRate => setup.descent_rate,
    }
    .gives(alert)
}

/// What a look at the way ahead finds.
#[derive(Debug, Default)]
pub(super) struct Look {
    /// It ended at the runway the aircraft comes down to.
    pub(super) to_runway: bool,
    /// The most urgent hazard.
    pub(super) alert: Option<HazardAlert>,
    /// The line of the track leads over ground whose height is not known. No alert is given of
    /// that ground, and those of the ground beside it are given all the same.
    pub(super) uncharted: bool,
}

/// Looks at the way ahead.
pub(super) fn look(around: &Surroundings<'_>, setup: &TerrainSetup, db: &dyn NavDb) -> Look {
    let moving = |fix: &&crate::sensed::GpsFix| fix.ground_speed_kt >= SLOW_KT;
    let Some(fix) = around.fix.filter(moving).filter(|_| !around.on_ground) else {
        return Look::default();
    };
    let mut found = Found(None);
    found.add(sink::alert(around), setup.descent_rate);
    let runways = Runways::around(fix, around, db);
    let landing = runways
        .distance_nm(AlongAcross::default())
        .is_some_and(|nm| nm < LANDING_NM)
        && around.above_ground_ft.is_none_or(|ft| ft < LANDING_FT);
    if landing {
        return Look {
            alert: found.0,
            ..Look::default()
        };
    }
    let way = Way {
        fix,
        descent: runways.descent(fix, half_width_nm),
        runways,
        caution_ft: setup.caution.ft(),
        seconds: setup.look_ahead.seconds(),
    };
    let mut uncharted = false;
    if setup.ground != Sensitivity::Off {
        let looked = ground(&way, setup.ground, db);
        found.add(looked.alert, setup.ground);
        uncharted = looked.uncharted;
    }
    if setup.obstacles != Sensitivity::Off {
        for obstacle in db.obstacles(fix.at, way.reach_nm().max(0.5)) {
            let place = obstacle.at.about(fix.at, fix.track_deg);
            if !(0.0..=way.reach_nm()).contains(&place.along_nm)
                || place.across_nm.abs() > half_width_nm(place.along_nm)
            {
                continue;
            }
            let top = (obstacle.at, obstacle.top_msl_ft);
            found.add(way.judge(HazardKind::Obstacle, top, place), setup.obstacles);
        }
    }
    Look {
        to_runway: way.descent.is_some(),
        alert: found.0,
        uncharted,
    }
}

/// What was found of the ground at some of the places looked at.
struct Met {
    found: Found,
    /// Where the aircraft would first hit, or come closest when it would pass over, and how far
    /// above the ground it would be there, feet.
    closest: Option<(f64, LatLon)>,
}

impl Met {
    const NOTHING: Self = Self {
        found: Found(None),
        closest: None,
    };

    /// Takes in ground that stands `top_ft` high at `at`, which the aircraft reaches in `ahead_s`
    /// at `height`.
    fn add(
        &mut self,
        (at, top_ft): (LatLon, f64),
        height: f64,
        alert: Option<HazardAlert>,
        wanted: Sensitivity,
    ) {
        let clearance = height - top_ft;
        if self
            .closest
            .is_none_or(|(least, _)| least > 0.0 && clearance < least)
        {
            self.closest = Some((clearance, at));
        }
        self.found.add(alert, wanted);
    }

    fn alert(self) -> Option<HazardAlert> {
        let at = self.closest.map(|(_, at)| at);
        self.found.0.map(|alert| HazardAlert { at, ..alert })
    }
}

/// The most urgent alert of the ground ahead. Its place is on the track, unless the ground
/// beside the track is the more urgent.
fn ground(way: &Way<'_>, wanted: Sensitivity, db: &dyn NavDb) -> Look {
    let mut uncharted = false;
    let [mut on_track, mut beside] = [Met::NOTHING; 2];
    let right_deg = way.fix.track_deg + 90.0;
    for along_nm in places(way.reach_nm()) {
        let (middle, height) = way.place(way.seconds_to(along_nm));
        let judge = |top, across_nm| {
            let place = AlongAcross {
                along_nm,
                across_nm,
            };
            way.judge(HazardKind::Terrain, top, place)
        };
        if let Some(top_ft) = db.terrain_ft(middle) {
            let top = (middle, top_ft);
            on_track.add(top, height, judge(top, 0.0), wanted);
        } else {
            uncharted = true;
        }
        for nm in places(half_width_nm(along_nm)).skip(1) {
            for across_nm in [nm, -nm] {
                let at = middle.moved(right_deg, across_nm);
                if let Some(top_ft) = db.terrain_ft(at) {
                    let top = (at, top_ft);
                    beside.add(top, height, judge(top, across_nm), wanted);
                }
            }
        }
    }
    let mut found = Found(None);
    for met in [on_track, beside] {
        found.add(met.alert(), wanted);
    }
    Look {
        alert: found.0,
        uncharted,
        ..Look::default()
    }
}

/// Distances from nothing to `far_nm`, both included, no more than a step apart.
fn places(far_nm: f64) -> impl Iterator<Item = f64> {
    let steps = ceil(far_nm / STEP_NM).max(1.0);
    (0..=steps as u32).map(move |step| far_nm * f64::from(step) / steps)
}
