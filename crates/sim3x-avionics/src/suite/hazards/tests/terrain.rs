use super::super::{HazardAlert, HazardKind};
use super::{all_heard, heard};
use crate::command::{AlertCommand, Command, Setting};
use crate::demo::{FIELD, FIELD_FT, Flier};
use crate::navdata::{NavDb, NavPoint, Obstacle, PointKind, UserSymbol};
use crate::sensed::Sensed;
use crate::suite::alerts::{AlertLevel, Sound};
use crate::suite::fms::{PlanCommand, PlanEdit, UserCommand};
use crate::suite::settings::{CautionElevation, HazardSetup, LookAhead, Sensitivity, TerrainSetup};

pub(super) fn set_up(flier: &mut Flier, terrain: TerrainSetup) {
    flier.send(Command::Set(Setting::Hazards(HazardSetup {
        terrain,
        ..HazardSetup::default()
    })));
    // The way ahead is looked at each second.
    flier.fly(1.1);
}

/// West of the airport and level, with a tower `miles` ahead whose top is `below_ft` under
/// the aircraft.
fn toward_a_tower(miles: f64, below_ft: f64) -> Flier {
    let mut flier = Flier::at(270.0, 30.0, 90.0);
    let tower = Obstacle {
        at: FIELD.moved(270.0, 30.0 - miles),
        top_msl_ft: flier.altitude_ft - below_ft,
        height_ft: 1_200.0,
        lighted: true,
    };
    flier.world.obstacles.push(tower);
    flier
}

/// Far from every airport and level, with high ground `miles` ahead that is `below_ft` under
/// the aircraft.
fn toward_high_ground(miles: f64, below_ft: f64) -> Flier {
    const HIGH_FT: f64 = 2_000.0;
    let mut flier = Flier::at(270.0, 28.8 + miles, 90.0);
    flier.altitude_ft = HIGH_FT + below_ft;
    flier.world.relief = Some(|at| {
        let edge = FIELD.moved(270.0, 28.8);
        if at.lon_deg > edge.lon_deg {
            HIGH_FT
        } else {
            FIELD_FT
        }
    });
    flier
}

pub(super) fn alert(flier: &Flier) -> Option<HazardAlert> {
    flier.suite.hazards.terrain
}

#[test]
fn the_caution_elevation_is_how_far_below_is_cautioned_of() {
    let cases = [
        (CautionElevation::Below1000, [true, true, true, true, false]),
        (
            CautionElevation::Below750,
            [true, true, false, false, false],
        ),
        (
            CautionElevation::Below500,
            [true, false, false, false, false],
        ),
    ];
    for (caution, expected) in cases {
        let below = [480.0, 730.0, 770.0, 980.0, 1_020.0];
        for (below_ft, given) in below.into_iter().zip(expected) {
            for (kind, mut flier) in [
                (HazardKind::Obstacle, toward_a_tower(1.2, below_ft)),
                (HazardKind::Terrain, toward_high_ground(1.2, below_ft)),
            ] {
                let setup = TerrainSetup {
                    caution,
                    ..TerrainSetup::default()
                };
                set_up(&mut flier, setup);
                let found = alert(&flier).map(|alert| (alert.kind, alert.level));
                let wanted = given.then_some((kind, AlertLevel::Caution));
                assert_eq!(found, wanted, "{below_ft} under with {caution:?}");
            }
        }
    }
}

/// The climb is counted for the half minute of a warning, as a sink is, and not for the way
/// beyond.
#[test]
fn a_climb_that_clears_a_tower_is_silent_and_one_too_weak_for_it_is_told() {
    fn climbs(sensed: &mut Sensed, fpm: f64) {
        sensed.gps.as_mut().unwrap().vertical_fpm = Some(fpm);
    }
    let rates: [fn(&mut Sensed); 3] = [|_| {}, |s| climbs(s, 500.0), |s| climbs(s, 700.0)];
    let (caution, warning) = (Some(AlertLevel::Caution), Some(AlertLevel::Warning));
    let cases = [
        // In 41 seconds; 250 and 350 feet are gained in thirty.
        ((1.2, 700.0), [caution, caution, None]),
        // In 55 seconds: 640 feet would be gained in all of them.
        ((1.6, 600.0), [caution; 3]),
        // In twenty seconds, and higher than the aircraft: 165 and 230 feet are gained.
        ((0.6, -100.0), [warning, warning, caution]),
    ];
    for ((miles, below_ft), expected) in cases {
        let levels = rates.map(|rate| {
            let mut flier = toward_a_tower(miles, below_ft);
            flier.fault = rate;
            set_up(&mut flier, TerrainSetup::default());
            alert(&flier).map(|alert| alert.level)
        });
        assert_eq!(levels, expected, "{miles} nm, {below_ft} under");
    }
}

#[test]
fn the_look_ahead_time_is_how_early_the_first_alert_comes() {
    // At 105 knots a mile takes 34 seconds.
    for (look_ahead, miles) in [
        (LookAhead::Seconds60, 1.6),
        (LookAhead::Seconds90, 2.5),
        (LookAhead::Seconds120, 3.3),
    ] {
        let setup = TerrainSetup {
            look_ahead,
            ..TerrainSetup::default()
        };
        let mut near = toward_a_tower(miles, 0.0);
        set_up(&mut near, setup);
        assert!(alert(&near).is_some(), "{look_ahead:?}");
        let mut far = toward_a_tower(miles + 0.5, 0.0);
        set_up(&mut far, setup);
        assert!(alert(&far).is_none(), "{look_ahead:?}");
    }
}

#[test]
fn the_sensitivity_chooses_among_the_alerts() {
    // Passed over too low, met in most of a minute, met in a quarter of one.
    let (low, ahead, close) = ((1.2, 600.0), (1.5, 0.0), (0.6, 0.0));
    let cases = [
        (Sensitivity::High, [true, true, true]),
        (Sensitivity::Medium, [false, true, true]),
        (Sensitivity::Low, [false, false, true]),
        (Sensitivity::Off, [false, false, false]),
    ];
    for (obstacles, expected) in cases {
        for ((miles, below), given) in [low, ahead, close].into_iter().zip(expected) {
            let mut flier = toward_a_tower(miles, below);
            let setup = TerrainSetup {
                obstacles,
                ..TerrainSetup::default()
            };
            set_up(&mut flier, setup);
            assert_eq!(
                alert(&flier).is_some(),
                given,
                "{miles} nm at {obstacles:?}"
            );
        }
    }
}

#[test]
fn each_of_the_three_has_a_sensitivity_of_its_own() {
    let mut flier = Flier::at(90.0, 9.0, 90.0);
    flier.world.ridge_ft = 2_950.0;
    let deaf = TerrainSetup {
        ground: Sensitivity::Off,
        ..TerrainSetup::default()
    };
    set_up(&mut flier, deaf);
    assert_eq!(alert(&flier), None);
    set_up(&mut flier, TerrainSetup::default());
    assert_eq!(alert(&flier).unwrap().kind, HazardKind::Terrain);
    flier.world.ridge_ft = 0.0;
    flier.at = FIELD.moved(270.0, 20.0);
    flier.altitude_ft = 700.0;
    flier.vs_fpm = -3_000.0;
    flier.hands = Some([0.0, -20.0]);
    set_up(&mut flier, deaf);
    let found = alert(&flier).unwrap();
    assert_eq!(
        (found.kind, found.word()),
        (HazardKind::DescentRate, "TERRAIN")
    );
}

#[test]
fn inhibited_alerts_are_not_given_at_all() {
    let mut flier = toward_a_tower(0.8, 0.0);
    let inhibited = TerrainSetup {
        alerts: false,
        ..TerrainSetup::default()
    };
    set_up(&mut flier, inhibited);
    flier.fly(3.0);
    assert_eq!(alert(&flier), None);
    assert!(all_heard(&flier).is_empty());
}

#[test]
fn the_phrases_grow_more_pressing_on_the_way() {
    let mut flier = toward_a_tower(2.5, 0.0);
    flier.fly(80.0);
    let mut said = all_heard(&flier);
    said.dedup();
    assert_eq!(
        said,
        [
            Sound::CautionObstacleAhead,
            Sound::ObstaclePullUp,
            Sound::ObstacleTwicePullUp,
        ]
    );
    let mut low = toward_a_tower(1.5, 600.0);
    low.fly(3.0);
    assert_eq!(all_heard(&low), [Sound::CautionObstacle]);
}

#[test]
fn a_silenced_alert_speaks_again_when_it_grows_worse() {
    let mut flier = toward_a_tower(1.6, 0.0);
    flier.fly(9.0);
    assert_eq!(
        heard(&flier, Sound::CautionObstacleAhead),
        2,
        "it repeats itself"
    );
    flier.send(Command::Alert(AlertCommand::SilenceTerrain));
    flier.fly(9.0);
    assert!(alert(&flier).is_some() && flier.suite.hazards.terrain_silenced);
    assert_eq!(heard(&flier, Sound::CautionObstacleAhead), 2);
    let warned = |f: &Flier| alert(f).is_some_and(|a| a.level == AlertLevel::Warning);
    assert!(flier.fly_until(20.0, warned));
    assert_eq!(heard(&flier, Sound::ObstaclePullUp), 1);
    assert!(!flier.suite.hazards.terrain_silenced);
}

#[test]
fn an_approach_flown_well_is_not_cautioned_against() {
    let mut flier = Flier::at(270.0, 9.0, 90.0);
    down_the_glide_path(&mut flier, |flier| {
        let above = flier.altitude_ft - FIELD_FT;
        assert_eq!(alert(flier), None, "{above} ft up");
    });
}

/// Flies an ordinary approach of three degrees to the airport in the east, and calls `look`
/// each second.
pub(super) fn down_the_glide_path(flier: &mut Flier, mut look: impl FnMut(&mut Flier)) {
    let above = |f: &Flier| f.altitude_ft - FIELD_FT;
    let path = |f: &Flier| f.at.distance_nm(FIELD) * 318.0 + 50.0;
    flier.altitude_ft = FIELD_FT + path(flier);
    while flier.at.distance_nm(FIELD) > 0.8 {
        let off = (above(flier) - path(flier)) / 60.0;
        flier.hands = Some([0.0, -1.0 - off.clamp(-3.0, 4.0)]);
        flier.fly(1.0);
        look(flier);
    }
    assert!(above(flier) < 500.0, "{}", above(flier));
}

/// Terrain and obstacles that cannot be read right are no ground for an alert or a call.
#[test]
fn nothing_watches_the_ground_while_the_terrain_aboard_has_failed() {
    let mut flier = toward_a_tower(1.2, 0.0);
    set_up(&mut flier, TerrainSetup::default());
    assert!(alert(&flier).is_some());
    flier.fault = |sensed| sensed.terrain_failed = true;
    flier.fly(1.1);
    assert_eq!(alert(&flier), None);
    flier.fault = |_| {};
    flier.fly(1.1);
    assert!(alert(&flier).is_some());

    let calls = [false, true].map(|failed| {
        let mut flier = Flier::at(270.0, 4.5, 90.0);
        let field = crate::navdata::NavDb::named(&flier.world, "KTST", FIELD).remove(0);
        let there = alloc::boxed::Box::new(field);
        flier.send(Command::Plan(PlanCommand::DirectTo(there, None)));
        flier.altitude_ft = FIELD_FT + 800.0;
        if failed {
            flier.fault = |sensed| sensed.terrain_failed = true;
        }
        flier.fly(0.1);
        flier.hands = Some([0.0, -3.0]);
        let high_ft = |flier: &Flier| flier.altitude_ft - FIELD_FT;
        if flier.fly_until(60.0, |f| heard(f, Sound::FiveHundred) > 0) {
            let called_at = high_ft(&flier);
            assert!((480.0..=500.0).contains(&called_at), "{called_at}");
            flier.fly(20.0);
        }
        assert!(flier.altitude_ft < FIELD_FT + 400.0);
        heard(&flier, Sound::FiveHundred)
    });
    assert_eq!(calls, [1, 0]);
}

/// A mile before high ground, with the height of the ground not known within `reach_nm` of
/// a place `ahead_nm` ahead.
fn toward_a_ridge(ridge_ft: f64, [ahead_nm, reach_nm]: [f64; 2]) -> Flier {
    let mut flier = Flier::at(90.0, 9.0, 90.0);
    flier.world.ridge_ft = ridge_ft;
    let middle = flier.at.moved(90.0, ahead_nm);
    flier.world.uncharted = alloc::vec![(middle, reach_nm)];
    set_up(&mut flier, TerrainSetup::default());
    flier
}

/// No alert can be given of ground whose height is not known, so the crew is told that it is
/// there. It must not hide the ground that is known.
#[test]
fn unknown_ground_ahead_is_told_and_known_ground_beside_it_warns_all_the_same() {
    let nowhere = [60.0, 0.2];
    let plain = toward_a_ridge(2_950.0, nowhere);
    let known = alert(&plain).unwrap();
    assert!(!all_heard(&plain).is_empty() && !plain.suite.hazards.uncharted_ahead);
    // Before the ridge, and beyond its edge.
    for hole in [[0.5, 0.2], [1.5, 0.2]] {
        let holed = toward_a_ridge(2_950.0, hole);
        assert!(holed.suite.hazards.uncharted_ahead, "{hole:?}");
        let found = alert(&holed).unwrap();
        assert_eq!((found.kind, found.level), (known.kind, known.level));
        assert_eq!(all_heard(&holed), all_heard(&plain), "{hole:?}");
    }
    let holed = toward_a_ridge(0.0, [0.5, 0.2]);
    assert_eq!(alert(&holed), None);
    assert!(holed.suite.hazards.uncharted_ahead);
    // Past the end of the look ahead, and beside the way.
    let far = toward_a_ridge(0.0, [4.0, 0.2]);
    assert!(!far.suite.hazards.uncharted_ahead);
    let mut beside = toward_a_ridge(0.0, nowhere);
    beside.world.uncharted = alloc::vec![(beside.at.moved(0.0, 2.0), 0.5)];
    beside.fly(1.1);
    assert!(!beside.suite.hazards.uncharted_ahead);
}

#[test]
fn five_hundred_is_called_above_the_destination_and_no_other_airport() {
    let descend = |plan: &[&str], failed: bool| {
        let mut flier = Flier::at(270.0, 4.5, 90.0);
        if failed {
            flier.fault = |sensed| sensed.terrain_failed = true;
        }
        for (index, ident) in plan.iter().enumerate() {
            let point = crate::navdata::NavDb::named(&flier.world, ident, FIELD).remove(0);
            let insert = PlanCommand::Edit(PlanEdit::Insert(index, alloc::boxed::Box::new(point)));
            flier.send(Command::Plan(insert));
        }
        flier.altitude_ft = FIELD_FT + 800.0;
        flier.fly(0.1);
        flier.hands = Some([0.0, -3.0]);
        let high_ft = |flier: &Flier| flier.altitude_ft - FIELD_FT;
        if flier.fly_until(60.0, |f| heard(f, Sound::FiveHundred) > 0) {
            let called_at = high_ft(&flier);
            assert!((480.0..=500.0).contains(&called_at), "{called_at}");
            flier.fly(20.0);
        }
        assert!(flier.altitude_ft < FIELD_FT + 400.0);
        heard(&flier, Sound::FiveHundred)
    };
    assert_eq!(descend(&["KFAR", "KTST"], false), 1);
    assert_eq!(descend(&["KTST", "KFAR"], false), 0);
    assert_eq!(descend(&[], false), 0);
    // The heights of the database cannot be believed.
    assert_eq!(descend(&["KFAR", "KTST"], true), 0);
}

/// Stores a waypoint with `symbol`.
fn store(flier: &mut Flier, at: crate::earth::LatLon, symbol: UserSymbol) -> NavPoint {
    let mut point = NavPoint::new(crate::demo::called("BARN"), PointKind::User, at);
    point.symbol = symbol;
    let kept = alloc::boxed::Box::new(point.clone());
    flier.send(Command::Plan(PlanCommand::User(UserCommand::Store(kept))));
    point
}

#[test]
fn a_stored_waypoint_with_the_symbol_of_an_airport_is_one_to_land_at() {
    for symbol in UserSymbol::ALL {
        let mut flier = toward_a_tower(0.8, 0.0);
        flier.altitude_ft = 1_200.0;
        for tower in &mut flier.world.obstacles {
            tower.top_msl_ft = 1_200.0;
        }
        let strip = flier.at.moved(90.0, 1.0);
        let known = flier.world.nearest(PointKind::Airport, flier.at, 1);
        assert!(known[0].at.distance_nm(flier.at) > 10.0);
        store(&mut flier, strip, symbol);
        flier.fly(1.1);
        let lands = symbol == UserSymbol::Airport;
        assert_eq!(alert(&flier).is_none(), lands, "{symbol:?}");
    }
}

#[test]
fn an_approach_to_a_stored_airport_is_not_cautioned_against() {
    for (symbol, cautioned) in [(UserSymbol::Airport, false), (UserSymbol::Flag, true)] {
        // Five hundred feet over the ground, less than three miles before the strip.
        let mut flier = Flier::at(270.0, 30.0, 90.0);
        let strip = flier.at.moved(90.0, 2.7);
        store(&mut flier, strip, symbol);
        flier.altitude_ft = flier.world.terrain_ft(flier.at).unwrap() + 700.0;
        flier.fly(1.1);
        assert_eq!(alert(&flier).is_some(), cautioned, "{symbol:?}");
    }
}

#[test]
fn five_hundred_is_called_above_a_stored_airport_even_without_its_elevation() {
    for (symbol, calls) in [(UserSymbol::Airport, 1), (UserSymbol::Town, 0)] {
        let mut flier = Flier::at(270.0, 30.0, 90.0);
        let strip = flier.at.moved(90.0, 4.0);
        let point = store(&mut flier, strip, symbol);
        assert_eq!(point.elevation_ft, None);
        let ground = flier.world.terrain_ft(strip).unwrap();
        let there = alloc::boxed::Box::new(point);
        flier.send(Command::Plan(PlanCommand::DirectTo(there, None)));
        flier.altitude_ft = ground + 800.0;
        flier.fly(0.1);
        flier.hands = Some([0.0, -3.0]);
        let high_ft = |flier: &Flier| flier.altitude_ft - ground;
        if flier.fly_until(60.0, |f| heard(f, Sound::FiveHundred) > 0) {
            let called_at = high_ft(&flier);
            assert!((480.0..=500.0).contains(&called_at), "{called_at}");
            flier.fly(20.0);
        }
        assert!(flier.altitude_ft < ground + 400.0);
        assert_eq!(heard(&flier, Sound::FiveHundred), calls, "{symbol:?}");
    }
}

#[test]
fn the_place_of_a_warning_is_where_the_ground_is_met() {
    let mut flier = Flier::touring();
    // Before a hill, lower than its top.
    flier.at = FIELD.moved(270.0, 28.5);
    flier.altitude_ft = 700.0;
    flier.fly(3.0);
    let at = flier.suite.hazards.terrain.unwrap().at.unwrap();
    let ground = |at| flier.world.terrain_ft(at).unwrap();
    assert!(
        ground(at) > flier.altitude_ft,
        "{} {}",
        ground(at),
        flier.altitude_ft
    );
    // On the track, and nothing before it stands as high but for the last step.
    let fix = flier.suite.sensed.gps.unwrap();
    let met = at.about(fix.at, fix.track_deg);
    assert!(met.across_nm.abs() < 0.001, "{met:?}");
    let on_track = |nm: f64| ground(fix.at.moved(fix.track_deg, nm));
    let first = (0..500).map(|step| f64::from(step) * 0.01);
    let first = first
        .into_iter()
        .find(|nm| on_track(*nm) > flier.altitude_ft);
    let late = met.along_nm - first.unwrap();
    assert!((-0.01..=0.05).contains(&late), "{late} NM behind the first");
}

#[test]
fn terrain_that_cannot_be_read_right_gives_no_alert() {
    let mut flier = toward_a_tower(1.2, 0.0);
    set_up(&mut flier, TerrainSetup::default());
    assert!(alert(&flier).is_some());
    flier.fault = |sensed| sensed.terrain_failed = true;
    flier.fly(1.1);
    assert_eq!(alert(&flier), None);
    flier.fault = |_| {};
    flier.fly(1.1);
    assert!(alert(&flier).is_some());
}

/// S7-038: terrain alerting requires a 3-D GPS fix (altitude present).
#[test]
fn terrain_gives_no_alert_without_a_3d_gps_fix() {
    use crate::sensed::{Reception, Satellite};
    let mut flier = toward_a_tower(1.2, 0.0);
    set_up(&mut flier, TerrainSetup::default());
    assert!(alert(&flier).is_some());
    flier.fault = |sensed| {
        let sat = |prn| Satellite {
            prn,
            signal_db_hz: Some(35.0),
            reception: Reception::Used,
            ..Satellite::default()
        };
        sensed.satellites = (1..=3).map(sat).collect();
    };
    flier.fly(1.1);
    assert_eq!(flier.suite.flight.above_ground_ft, None);
    assert_eq!(alert(&flier), None);
    flier.fault = |_| {};
    flier.fly(1.1);
    assert!(flier.suite.flight.above_ground_ft.is_some() && alert(&flier).is_some());
}
