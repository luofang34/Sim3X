//! Coupled round the corners of a plan, in wind.

mod gusts;

use super::*;
use crate::demo::STEP_S;
use crate::earth::LatLon;
use crate::navdata::{FixRole, ProcedureKind, ProcedureLeg};
use crate::suite::fms::{PlanLeg, PlanSource};

/// A turn from the parallel of the airport, at a fix ten miles before it.
struct Corner {
    name: &'static str,
    /// How far it turns, degrees, positive to the right.
    turn_deg: f64,
    /// Length of the leg behind it, nautical miles.
    next_nm: f64,
    tas_kt: f64,
    /// What the fix and the one behind it are.
    roles: [FixRole; 2],
    /// The bank it is planned with, degrees.
    bank_deg: f64,
}

/// The steepest bank the navigator steers with, degrees.
const LIMIT_DEG: f64 = 25.0;
const EN_ROUTE: [FixRole; 2] = [FixRole::Enroute; 2];
const ONTO_FINAL: [FixRole; 2] = [FixRole::Final, FixRole::MissedApproachPoint];

const CORNERS: [Corner; 5] = [
    Corner {
        name: "wide",
        turn_deg: 90.0,
        next_nm: 8.0,
        tas_kt: 140.0,
        roles: EN_ROUTE,
        bank_deg: 15.0,
    },
    Corner {
        name: "back",
        turn_deg: -115.0,
        next_nm: 8.0,
        tas_kt: 110.0,
        roles: EN_ROUTE,
        bank_deg: 15.0,
    },
    Corner {
        name: "steep",
        turn_deg: 90.0,
        next_nm: 1.2,
        tas_kt: 140.0,
        roles: EN_ROUTE,
        bank_deg: 22.0,
    },
    Corner {
        name: "onto the final course",
        turn_deg: -90.0,
        next_nm: 5.0,
        tas_kt: 120.0,
        roles: ONTO_FINAL,
        bank_deg: 15.0,
    },
    Corner {
        name: "steep onto the final course",
        turn_deg: 80.0,
        next_nm: 0.95,
        tas_kt: 120.0,
        roles: ONTO_FINAL,
        bank_deg: 22.0,
    },
];

fn insert(flier: &mut Flier, ident: &str, at: LatLon) {
    let mut point = point(ident, PointKind::Fix, 0.0, 0.0);
    point.at = at;
    let insert = PlanEdit::Insert(usize::MAX, Box::new(point));
    flier.send(Command::Plan(PlanCommand::Edit(insert)));
}

impl Corner {
    /// Four miles before it, coupled to the plan, in a wind of 30 knots toward `wind_deg`.
    fn approached(&self, source: PlanSource, wind_deg: f64) -> Flier {
        let mut flier = Flier::at(270.0, 14.0, 90.0);
        flier.tas_kt = self.tas_kt;
        flier.trim_for(self.tas_kt);
        let (east, north) = libm::sincos(wind_deg.to_radians());
        flier.wind = [30.0 * north, 30.0 * east];
        flier.send(Command::Plan(PlanCommand::Source(source)));
        let fix = FIELD.moved(270.0, 10.0);
        let inbound = wrap_180(fix.course_deg(FIELD.moved(270.0, 25.0)) + 180.0);
        insert(&mut flier, "FIRST", FIELD.moved(270.0, 25.0));
        insert(&mut flier, "TURN", fix);
        let last = fix.moved(inbound + self.turn_deg, self.next_nm);
        insert(&mut flier, "LAST", last);
        if source == PlanSource::Navigator {
            let points = &mut flier.suite.fms.navigator.flown.plan.legs;
            for (point, role) in points.iter_mut().skip(1).zip(self.roles) {
                let to = ProcedureLeg::to(point.point().unwrap().clone(), role);
                *point = PlanLeg::published(to, ProcedureKind::Approach);
            }
        }
        flier.send(Command::Plan(PlanCommand::ActivateLeg(1)));
        flier.fly(0.1);
        for key in [AfcsKey::Autopilot, AfcsKey::Altitude, AfcsKey::Navigation] {
            press(&mut flier, key);
        }
        flier.fly(40.0);
        assert_eq!(
            flier.suite.afcs.lateral(),
            Some(Lateral::Gps),
            "{}",
            self.name
        );
        flier
    }

    /// The steepest bank asked for and the farthest off the line, from there to the straight
    /// part of the last leg and ten seconds along it.
    fn flown(&self, flier: &mut Flier) -> (f64, f64) {
        let (mut steepest, mut farthest) = (0.0_f64, 0.0_f64);
        let mut straight_s = 0.0;
        while straight_s < 10.0 {
            flier.fly(STEP_S);
            let asked = flier
                .suite
                .afcs
                .director()
                .and_then(|on| on.commands)
                .unwrap()
                .roll_deg;
            let way = flier.suite.fms.guidance.unwrap();
            steepest = steepest.max(asked.abs());
            farthest = farthest.max(way.across_nm.unwrap().abs());
            let is_last = flier.suite.fms.active_index() == Some(2);
            if is_last && wrap_180(way.course_deg - way.shown_deg).abs() < 0.01 {
                straight_s += STEP_S;
            }
        }
        (steepest, farthest)
    }
}

const WINDS_DEG: [f64; 8] = [0.0, 45.0, 90.0, 135.0, 180.0, 225.0, 270.0, 315.0];

#[test]
fn a_corner_is_flown_within_the_limit_of_the_director_in_any_wind() {
    for corner in CORNERS {
        let mut most_deg = 0.0_f64;
        for wind_deg in WINDS_DEG {
            let mut flier = corner.approached(PlanSource::Navigator, wind_deg);
            let (steepest, farthest) = corner.flown(&mut flier);
            let told = std::format!("{}, wind toward {wind_deg}", corner.name);
            assert!(steepest < LIMIT_DEG - 1.0, "{told}: {steepest}");
            assert!(farthest < 0.02, "{told}: {farthest}");
            most_deg = most_deg.max(steepest);
        }
        // Where the wind is behind it the bank is the one the turn was planned with.
        let off = most_deg - corner.bank_deg;
        assert!(off.abs() < 1.5, "{}: {most_deg}", corner.name);
    }
}

#[test]
fn straight_lines_are_met_in_a_standard_rate_turn_begun_in_time() {
    for corner in CORNERS.iter().filter(|corner| corner.roles == EN_ROUTE) {
        for wind_deg in WINDS_DEG {
            let mut flier = corner.approached(PlanSource::Internal, wind_deg);
            let turning = |f: &Flier| f.suite.fms.active_index() == Some(2);
            assert!(flier.fly_until(200.0, turning));
            let begun = flier.suite.fms.guidance.unwrap().across_nm.unwrap();
            let mut over = 0.0_f64;
            for _ in 0..90 {
                flier.fly(1.0);
                let across = flier.suite.fms.guidance.unwrap().across_nm.unwrap();
                over = over.max(-across * begun.signum());
            }
            let left = flier.suite.fms.guidance.unwrap().across_nm.unwrap();
            let told = std::format!("{}, wind toward {wind_deg}", corner.name);
            assert!(over < 0.01, "{told}: {over} beyond it");
            assert!(left.abs() < 0.2, "{told}: {left} left");
        }
    }
}

#[test]
fn a_standard_rate_turn_is_begun_its_radius_before_a_right_angle() {
    // At three degrees a second the bank is atan(v * 0.05236 / 9.80665): 15.4 degrees at 100
    // knots (51.4 m/s), 21.0 at 140 (72.0 m/s). Three degrees less turn on a radius of
    // v * v / (9.80665 * tan(bank)): 1,230 m or 0.66 NM, and 1,625 m or 0.88 NM.
    for (tas_kt, before_nm) in [(100.0, 0.66), (140.0, 0.88)] {
        let corner = Corner {
            tas_kt,
            ..CORNERS[0]
        };
        let mut flier = corner.approached(PlanSource::Internal, 0.0);
        flier.wind = [0.0, 0.0];
        let turning = |f: &Flier| f.suite.fms.active_index() == Some(2);
        assert!(flier.fly_until(300.0, turning));
        // Of a right angle, as far before the fix as off the next line.
        let begun_nm = flier.suite.fms.guidance.unwrap().across_nm.unwrap().abs();
        assert!((begun_nm - before_nm).abs() < 0.015, "{tas_kt}: {begun_nm}");
    }
}
