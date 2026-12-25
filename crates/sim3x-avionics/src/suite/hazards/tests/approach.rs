//! Coming down to a runway, passing over it, and going around.

use alloc::vec::Vec;

use libm::{atan, pow, sin, tan};

use super::super::{HazardAlert, HazardKind};
use super::terrain::{alert, set_up};
use crate::demo::{FIELD, FIELD_FT, Flier};
use crate::earth::{FEET_PER_NM, LatLon};
use crate::navdata::{Airport, NavDb, Obstacle, PointKind};
use crate::suite::alerts::AlertLevel;
use crate::suite::settings::{LookAhead, Sensitivity, TerrainSetup};

/// Higher than the aircraft ever is here.
const HIGH_FT: f64 = 4_000.0;

/// Where the runway toward the east begins, half a mile before the middle of the airport.
fn runway() -> LatLon {
    FIELD.moved(270.0, 0.5)
}

/// How far `at` is before the beginning of the runway, on its centre line, nautical miles.
pub(super) fn before(at: LatLon) -> f64 {
    at.about(runway(), 270.0).along_nm
}

/// The pitch that sinks `slope_deg` at `kt`.
pub(super) fn pitch(slope_deg: f64, kt: f64) -> f64 {
    3.0 * pow(105.0 / kt, 2.0) - 1.0 - slope_deg
}

/// `out_nm` before the runway on the way down to it, `slope_deg` steep, at `kt`, looking as far
/// ahead as `look`, over ground as `relief` has it.
pub(super) fn coming_down(
    out_nm: f64,
    [slope_deg, kt]: [f64; 2],
    look: LookAhead,
    relief: fn(LatLon) -> f64,
) -> Flier {
    let mut flier = Flier::at(270.0, out_nm + 0.5, 90.0);
    flier.world.relief = Some(relief);
    flier.altitude_ft = way_down(&flier, slope_deg);
    flier.tas_kt = kt;
    flier.pitch_deg = pitch(slope_deg, kt);
    flier.hands = Some([0.0, flier.pitch_deg]);
    flier.vs_fpm = -tan(slope_deg.to_radians()) * FEET_PER_NM * kt / 60.0;
    set_up(
        &mut flier,
        TerrainSetup {
            look_ahead: look,
            ..TerrainSetup::default()
        },
    );
    flier
}

/// The height of the way down where the aircraft is: fifty feet where the runway begins.
fn way_down(flier: &Flier, slope_deg: f64) -> f64 {
    let slope = tan(slope_deg.to_radians()) * FEET_PER_NM;
    FIELD_FT + 50.0 + before(flier.at) * slope
}

/// Flies on down to a quarter of a mile before the runway, wandering about the way by
/// `wanders_deg`, and calls `look` each second.
fn fly_down(
    flier: &mut Flier,
    [slope_deg, kt, wanders_deg]: [f64; 3],
    mut look: impl FnMut(&Flier),
) {
    let mut turn = 0.0_f64;
    while before(flier.at) > 0.25 {
        let off = (flier.altitude_ft - way_down(flier, slope_deg)) / 60.0;
        let wander = wanders_deg * sin(turn);
        let nose = pitch(slope_deg, kt) - off.clamp(-1.0, 1.0) + wander;
        flier.hands = Some([0.0, nose]);
        flier.tas_kt = kt;
        flier.fly(1.0);
        turn += core::f64::consts::TAU / 20.0;
        look(flier);
    }
}

pub(super) fn flat(_: LatLon) -> f64 {
    FIELD_FT
}

/// A ridge right behind the airport, a mile from the beginning of the runway and higher than
/// the aircraft comes.
fn ridge_behind(at: LatLon) -> f64 {
    if before(at) < -1.2 { HIGH_FT } else { FIELD_FT }
}

/// The same nearer to the runway, so that it is in reach for longer before the silence begins.
fn ridge_close_behind(at: LatLon) -> f64 {
    if before(at) < -0.8 { HIGH_FT } else { FIELD_FT }
}

/// Every speed, every slope and every time to look ahead, on the way flown exactly and by hand.
#[test]
fn an_approach_to_a_runway_is_silent_whatever_lies_behind_it() {
    let looks = [
        LookAhead::Seconds60,
        LookAhead::Seconds90,
        LookAhead::Seconds120,
    ];
    for relief in [flat, ridge_behind] as [fn(LatLon) -> f64; 2] {
        for look in looks {
            for kt in [90.0, 120.0] {
                for (slope, wanders) in [(3.0, 0.0), (3.0, 0.8), (4.5, 0.0), (4.5, 0.8)] {
                    let mut flier = coming_down(8.0, [slope, kt], look, relief);
                    fly_down(&mut flier, [slope, kt, wanders], |flier| {
                        let out = before(flier.at);
                        let found = alert(flier);
                        assert_eq!(found, None, "{look:?} {kt} kt {slope} {wanders} {out} NM");
                    });
                }
            }
        }
    }
}

/// On the way down more than two miles before the runway, with the ridge near enough to be told
/// of.
fn before_the_ridge() -> Flier {
    let flier = coming_down(2.7, [3.0, 120.0], LookAhead::Seconds120, ridge_behind);
    assert!(before(flier.at) > 2.5);
    assert_eq!(alert(&flier), None);
    flier
}

#[test]
fn who_levels_off_or_climbs_away_is_told_of_the_ridge_at_once() {
    for climbs in [0.0, 5.0] {
        let mut flier = before_the_ridge();
        flier.hands = Some([0.0, pitch(-climbs, 120.0)]);
        // As long as the aircraft takes to stop sinking, and one look.
        flier.fly(4.0);
        assert!(flier.vs_fpm > -100.0);
        let found = alert(&flier).expect("an alert of the ridge");
        assert_eq!(found.kind, HazardKind::Terrain);
        assert!(before(found.at.unwrap()) < -1.0, "{found:?}");
    }
}

/// The ground rises behind the airport too, where the silence near the runway ends.
#[test]
fn a_go_around_over_the_runway_is_told_of_the_ridge_behind_the_airport() {
    fn far_ridge(at: LatLon) -> f64 {
        if before(at) < -5.0 { HIGH_FT } else { FIELD_FT }
    }
    let mut flier = coming_down(3.0, [3.0, 90.0], LookAhead::Seconds60, far_ridge);
    fly_down(&mut flier, [3.0, 90.0, 0.0], |flier| {
        assert_eq!(alert(flier), None);
    });
    flier.hands = Some([0.0, pitch(-3.0, 90.0)]);
    while alert(&flier).is_none() {
        assert!(before(flier.at) > -5.0, "nothing is said");
        flier.tas_kt = 90.0;
        flier.fly(1.0);
    }
    assert!(flier.vs_fpm > 0.0);
    let to_go = before(flier.at) + 5.0;
    assert!((1.0..1.7).contains(&to_go), "{to_go} NM before the ridge");
}

/// Sinks as an approach does, and is two thousand feet up where the runway begins.
#[test]
fn who_passes_over_the_airport_sinking_is_told_of_the_ridge() {
    let mut flier = before_the_ridge();
    flier.altitude_ft += 2_000.0;
    flier.fly(1.1);
    let found = alert(&flier).expect("an alert of the ridge");
    assert!(before(found.at.unwrap()) < -1.0, "{found:?}");
}

/// The way leads to the runway, but no approach is as steep.
#[test]
fn who_dives_at_the_runway_is_told_of_the_ridge() {
    let flier = coming_down(2.7, [7.0, 120.0], LookAhead::Seconds120, ridge_behind);
    let found = alert(&flier).expect("an alert of the ridge");
    assert!(before(found.at.unwrap()) < -1.0, "{found:?}");
}

/// The track leads over the beginning of the runway, but across it.
#[test]
fn who_crosses_the_runway_sinking_is_told_of_the_ridge() {
    fn south(at: LatLon) -> f64 {
        let place = at.about(runway(), 180.0);
        if place.along_nm > 0.7 {
            HIGH_FT
        } else {
            FIELD_FT
        }
    }
    let down = coming_down(3.0, [3.0, 120.0], LookAhead::Seconds120, south);
    let mut across = down;
    across.at = runway().moved(0.0, 3.0);
    across.heading_true = 180.0;
    across.fly(1.1);
    assert!(alert(&across).is_some());
}

/// Alerts of what stands on the last mile and a half before the runway, on the way down.
#[test]
fn what_stands_between_the_aircraft_and_the_runway_is_told_of() {
    fn hill(at: LatLon) -> f64 {
        let on_it = (1.4..1.6).contains(&before(at));
        if on_it { FIELD_FT + 500.0 } else { FIELD_FT }
    }
    fn bank(at: LatLon) -> f64 {
        let on_it = (0.25..0.35).contains(&before(at));
        if on_it { FIELD_FT + 200.0 } else { FIELD_FT }
    }
    for (relief, stands) in [(hill as fn(LatLon) -> f64, 1.5), (bank, 0.3)] {
        let mut flier = coming_down(6.0, [3.0, 120.0], LookAhead::Seconds120, relief);
        assert_eq!(alert(&flier), None);
        let mut told = None;
        fly_down(&mut flier, [3.0, 120.0, 0.0], |flier| {
            told = told.or(alert(flier).map(|found| (before(flier.at), found)));
        });
        let (out, found) = told.expect("an alert on the way down");
        assert!(out > 2.0 && found.kind == HazardKind::Terrain);
        let at = before(found.at.unwrap());
        assert!((at - stands).abs() < 0.11, "{at} {found:?}");
    }
    let mut flier = coming_down(2.3, [3.0, 120.0], LookAhead::Seconds120, flat);
    assert_eq!(alert(&flier), None);
    flier.world.obstacles.push(Obstacle {
        at: runway().moved(270.0, 0.3),
        top_msl_ft: FIELD_FT + 200.0,
        height_ft: 200.0,
        lighted: true,
    });
    flier.fly(1.1);
    let found = alert(&flier).expect("an alert of the mast");
    assert_eq!(found.kind, HazardKind::Obstacle);
}

/// Halfway down the last half mile half of what is wanted where it begins is left: ninety feet.
#[test]
fn a_mast_close_beneath_the_last_of_the_way_down_is_told_of() {
    for (beneath_ft, told) in [(80.0, true), (100.0, false)] {
        let mut flier = coming_down(3.0, [3.0, 120.0], LookAhead::Seconds120, flat);
        let way_ft = 50.0 + 0.25 * tan(3.0_f64.to_radians()) * FEET_PER_NM;
        flier.world.obstacles.push(Obstacle {
            at: runway().moved(270.0, 0.25),
            top_msl_ft: FIELD_FT + way_ft - beneath_ft,
            height_ft: way_ft - beneath_ft,
            lighted: true,
        });
        let mut found = None;
        fly_down(&mut flier, [3.0, 120.0, 0.0], |flier| {
            found = found.or(alert(flier));
        });
        let kind = told.then_some(HazardKind::Obstacle);
        assert_eq!(found.map(|found| found.kind), kind, "{beneath_ft} ft");
    }
}

/// Flies from 4.6 miles before the runway to a little more than two. `sinks` gives, second by second, how
/// steeply, as a part of the slope to the runway. Gives the alerts, one a second.
fn fly_in(relief: fn(LatLon) -> f64, sinks: impl Fn(f64) -> f64) -> Vec<Option<HazardAlert>> {
    let mut flier = coming_down(4.6, [3.0, 120.0], LookAhead::Seconds120, relief);
    let seconds = (0..70).map(f64::from);
    let alerts = seconds.map(|second| {
        let slope = (flier.altitude_ft - FIELD_FT) / (before(flier.at) + 0.165) / FEET_PER_NM;
        let steep = atan(slope * sinks(second)).to_degrees();
        flier.hands = Some([0.0, pitch(steep, 120.0)]);
        flier.tas_kt = 120.0;
        flier.fly(1.0);
        alert(&flier)
    });
    alerts.collect()
}

/// In gusts the aircraft seems to come down to the runway at one moment and to pass over it at
/// the next.
#[test]
fn in_gusts_an_alert_of_what_lies_behind_the_runway_does_not_come_and_go() {
    for every_s in [6.0, 9.0, 12.0, 16.0, 20.0, 30.0] {
        for (mean, swings) in [
            (0.7, 0.1),
            (0.7, 0.3),
            (0.75, 0.1),
            (0.75, 0.2),
            (0.75, 0.35),
        ] {
            let gusts =
                |second: f64| mean + swings * sin(second / every_s * core::f64::consts::TAU);
            let told: Vec<bool> = fly_in(ridge_close_behind, gusts)
                .iter()
                .map(Option::is_some)
                .collect();
            let changes = told.windows(2).filter(|pair| pair[0] != pair[1]).count();
            assert!(changes <= 1, "{every_s} s {mean} {swings}: {told:?}");
            // The smallest swings never lead over the runway, and all others do.
            assert!(!told[0] && (swings < 0.2 || told[69]));
            assert!(fly_in(flat, gusts).iter().all(Option::is_none));
        }
    }
}

/// Level for five seconds with the ridge in reach, and then down to the runway again.
#[test]
fn an_alert_of_what_lies_behind_the_runway_ends_fifteen_seconds_after_the_way_leads_there() {
    let level = 43..48;
    let told = fly_in(ridge_close_behind, |second| {
        let sinks = !level.contains(&(second as usize));
        f64::from(u8::from(sinks))
    });
    let told: Vec<usize> = (0..70).filter(|second| told[*second].is_some()).collect();
    let [first, last] = [told[0], told[told.len() - 1]];
    assert!(level.contains(&first), "{told:?}");
    assert!((61..64).contains(&last), "{told:?}");
    assert_eq!(told.len(), last - first + 1, "{told:?}");
}

/// Once the crew does not want alerts of the ground any more none is kept.
#[test]
fn an_alert_the_crew_switches_off_is_not_kept() {
    let mut flier = coming_down(3.0, [3.0, 120.0], LookAhead::Seconds120, ridge_close_behind);
    let slope_deg = flier.pitch_deg;
    flier.hands = Some([0.0, pitch(0.0, 120.0)]);
    assert!(flier.fly_until(5.0, |flier| alert(flier).is_some()));
    flier.hands = Some([0.0, slope_deg]);
    flier.fly(3.0);
    assert!(alert(&flier).is_some());
    let off = TerrainSetup {
        ground: Sensitivity::Off,
        look_ahead: LookAhead::Seconds120,
        ..TerrainSetup::default()
    };
    set_up(&mut flier, off);
    flier.fly(1.1);
    assert_eq!(alert(&flier), None);
}

/// Sinks from five miles before the runway on, `part` times as steeply as the way down to it,
/// until it is as low as the top of what lies `stands_nm` before the runway. Gives the seconds
/// from the first caution and from the first warning to that.
fn told_before(
    relief: fn(LatLon) -> f64,
    [part, kt, stands_nm]: [f64; 3],
    look: LookAhead,
) -> [Option<f64>; 2] {
    let mut flier = coming_down(5.0, [3.0, kt], look, relief);
    let mut told = [None; 2];
    while before(flier.at) > stands_nm {
        flier.hands = Some([0.0, pitch(3.0 * part, kt)]);
        flier.tas_kt = kt;
        flier.fly(1.0);
        let left_s = (before(flier.at) - stands_nm) / kt * 3_600.0;
        match alert(&flier).map(|found| found.level) {
            Some(AlertLevel::Warning) => told = told.map(|first| first.or(Some(left_s))),
            Some(_) => told[0] = told[0].or(Some(left_s)),
            None => {}
        }
    }
    told
}

/// That the way leads to the runway is not believed for long of an aircraft that sinks more
/// steeply than it does.
#[test]
fn who_sinks_too_steeply_for_the_runway_is_told_of_the_ground_before_it() {
    let slope = tan(3.0_f64.to_radians()) * FEET_PER_NM;
    for look in [LookAhead::Seconds60, LookAhead::Seconds120] {
        for kt in [90.0, 120.0] {
            for part in [1.2, 1.4, 1.7] {
                // Where it meets the ground.
                let short_nm = 5.0 - (5.0 * slope + 50.0) / (slope * part);
                let [caution, warning] = told_before(flat, [part, kt, short_nm], look);
                let told = alloc::format!("{look:?} {kt} kt {part}: {caution:?} {warning:?}");
                assert!(caution.is_some_and(|left_s| left_s > 45.0), "{told}");
                // Less steeply it nearly reaches the runway, and is near it when that shows.
                assert!(
                    part < 1.3 || warning.is_some_and(|left_s| left_s > 30.0),
                    "{told}"
                );
            }
        }
    }
}

#[test]
fn who_sinks_too_steeply_for_the_runway_is_warned_of_a_hill_before_it() {
    fn hill(at: LatLon) -> f64 {
        let on_it = (1.4..1.6).contains(&before(at));
        if on_it { FIELD_FT + 300.0 } else { FIELD_FT }
    }
    for look in [LookAhead::Seconds60, LookAhead::Seconds120] {
        for kt in [90.0, 120.0] {
            for part in [1.2, 1.4] {
                let [caution, warning] = told_before(hill, [part, kt, 1.6], look);
                let told = alloc::format!("{look:?} {kt} kt {part}: {caution:?} {warning:?}");
                assert!(caution.is_some_and(|left_s| left_s > 45.0), "{told}");
                assert!(warning.is_some_and(|left_s| left_s > 15.0), "{told}");
            }
        }
    }
}

/// Level, too low, and `nm` from the airport on the bearing `bearing`: whether anything is said.
fn told_at(bearing: f64, nm: f64) -> bool {
    let mut flier = Flier::at(bearing, nm, bearing);
    flier.world.relief = Some(|_| FIELD_FT);
    flier.altitude_ft = FIELD_FT + 80.0;
    flier.fly(1.1);
    alert(&flier).is_some_and(|found| found.level == AlertLevel::Warning)
}

/// Two miles from where a runway begins, and not from the middle of the airport.
#[test]
fn the_silence_near_a_runway_begins_two_miles_from_its_end() {
    assert!(!told_at(270.0, 2.4) && told_at(270.0, 2.6));
    // Beside the runway both ends are farther than the middle.
    assert!(!told_at(0.0, 1.8) && told_at(0.0, 1.9));
}

/// The runways of the airport near the demonstration's, or none.
fn field_at(at: LatLon, runways: bool) -> Airport {
    let mut field = Flier::touring().world.airport("KTST").unwrap();
    field.point.ident = "KNEW".into();
    field.point.at = at;
    if runways {
        for end in field.runways.iter_mut().flat_map(|runway| &mut runway.ends) {
            end.threshold = at.moved(end.course_deg, -0.3);
        }
    } else {
        field.runways.clear();
    }
    field
}

/// Where only the airport's point is known, the silence is measured from that, and nobody can
/// say that an aircraft is about to land.
#[test]
fn an_airport_whose_runways_are_not_known_is_a_point() {
    let there = FIELD.moved(270.0, 40.0);
    let to_it = |out_nm: f64, sinks: f64| {
        let mut flier = Flier::at(270.0, 40.0 + out_nm, 90.0);
        flier.world.fields.push(field_at(there, false));
        flier.world.relief = Some(|at| {
            let behind = at.about(FIELD.moved(270.0, 40.0), 90.0).along_nm > 0.7;
            if behind { HIGH_FT } else { FIELD_FT }
        });
        flier.hands = Some([0.0, pitch(sinks, 105.0)]);
        // The airports around are looked for every few seconds.
        flier.fly(5.0);
        flier.at = there.moved(270.0, out_nm);
        flier.altitude_ft = FIELD_FT + 50.0 + out_nm * 318.0;
        let terrain = TerrainSetup {
            look_ahead: LookAhead::Seconds120,
            ..TerrainSetup::default()
        };
        set_up(&mut flier, terrain);
        alert(&flier)
    };
    assert_eq!(to_it(2.0, 3.0), None);
    assert!(to_it(2.6, 3.0).is_some());
}

/// Another airport can be nearer to an aircraft than the one it comes down to.
#[test]
fn an_airport_passed_on_the_way_down_does_not_hide_the_runway() {
    let mut flier = coming_down(6.0, [3.0, 120.0], LookAhead::Seconds120, ridge_behind);
    // Its runway is too far for silence near it, and nearer than the one flown to.
    let beside = runway().moved(270.0, 2.6).moved(0.0, 2.2);
    flier.world.fields.push(field_at(beside, true));
    let mut passed = false;
    fly_down(&mut flier, [3.0, 120.0, 0.0], |flier| {
        let nearest = flier.world.nearest(PointKind::Airport, flier.at, 1);
        passed |= nearest[0].ident == "KNEW";
        assert_eq!(alert(flier), None, "{} NM", before(flier.at));
    });
    assert!(passed);
}
