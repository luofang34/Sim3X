use alloc::borrow::ToOwned;

use super::{MARGIN_FT, Nearness, Standing, standing};
use crate::demo::{FIELD, Flier};
use crate::navdata::{Airspace, AirspaceClass};
use crate::sensed::GpsFix;

/// Three miles round the field, up to 2500 feet.
fn space() -> Airspace {
    Airspace {
        name: "TEST CLASS D".to_owned(),
        class: AirspaceClass::D,
        floor_ft: 0.0,
        ceiling_ft: 2_500.0,
        outline: (0..60_u8)
            .map(|side| FIELD.moved(f64::from(side) * 6.0, 3.0))
            .collect(),
        agency: None,
    }
}

/// An aircraft at 120 knots, `nm` west of the field, flying `track`.
fn flying(nm: f64, track: f64, altitude_ft: f64) -> GpsFix {
    GpsFix {
        at: FIELD.moved(270.0, nm),
        altitude_ft: Some(altitude_ft),
        ground_speed_kt: 120.0,
        track_deg: track,
        vertical_fpm: Some(0.0),
        accuracy_ft: 10.0,
        height_accuracy_ft: None,
        augmented: true,
        integrity_lost: false,
    }
}

/// How the airspace stands to it.
fn seen(nm: f64, track: f64, altitude_ft: f64) -> Option<Standing> {
    let fix = flying(nm, track, altitude_ft);
    standing(&space(), &fix, altitude_ft, MARGIN_FT)
}

#[test]
fn an_airspace_is_ahead_near_both_or_round_the_aircraft() {
    let of = |nm, track| seen(nm, track, 2_000.0).map(|standing| standing.nearness);
    assert_eq!(of(20.0, 90.0), Some(Nearness::Ahead));
    assert_eq!(of(4.5, 90.0), Some(Nearness::NearAndAhead));
    assert_eq!(of(4.5, 360.0), Some(Nearness::Near));
    assert_eq!(of(1.0, 90.0), Some(Nearness::Inside));
    // Too far to be entered within ten minutes, and flown past.
    assert_eq!((of(24.0, 90.0), of(12.0, 360.0)), (None, None));
    // Its edge is three miles from the field: near it is two miles more, and twenty miles
    // more are flown in ten minutes.
    let near = (of(4.9, 360.0), of(5.1, 360.0));
    assert_eq!(near, (Some(Nearness::Near), None));
    let ahead = (of(22.9, 90.0), of(23.1, 90.0));
    assert_eq!(ahead, (Some(Nearness::Ahead), None));
}

#[test]
fn the_time_to_entry_is_told() {
    // Seventeen miles to the edge at two a minute.
    let seconds = seen(20.0, 90.0, 2_000.0).unwrap().entry_s.unwrap();
    assert!((seconds - 510.0).abs() < 2.0, "{seconds}");
}

#[test]
fn an_airspace_the_aircraft_flies_over_is_not_ahead() {
    assert_eq!(seen(20.0, 90.0, 4_000.0), None);
    assert_eq!(seen(20.0, 90.0, 2_700.0), None, "at the margin");
}

/// An aircraft that climbs or sinks a little is in it, so it is told as early as one at the height
/// of the airspace: "Setting Airspace Alerts", 190-02177-03 Rev. B.
#[test]
fn an_airspace_close_above_or_below_is_ahead_when_the_track_leads_there() {
    let above = |nm, track| seen(nm, track, 2_600.0).unwrap();
    let of = |nm, track| above(nm, track).nearness;
    assert_eq!(of(20.0, 90.0), Nearness::Ahead);
    assert_eq!(of(4.5, 90.0), Nearness::NearAndAhead);
    assert_eq!(of(4.5, 360.0), Nearness::Near);
    let seconds = above(20.0, 90.0).entry_s.unwrap();
    assert!((seconds - 510.0).abs() < 2.0, "{seconds}");
    // Over it already, it is near and no more.
    let over = above(1.0, 90.0);
    assert_eq!((over.nearness, over.entry_s), (Nearness::Near, None));

    let high = Airspace {
        floor_ft: 2_000.0,
        ..space()
    };
    let below = |altitude_ft, margin_ft| {
        let fix = flying(20.0, 90.0, altitude_ft);
        standing(&high, &fix, altitude_ft, margin_ft).map(|standing| standing.nearness)
    };
    let ahead = Some(Nearness::Ahead);
    assert_eq!([1_801.0, 1_800.0].map(|ft| below(ft, 200.0)), [ahead, None]);
    assert_eq!([301.0, 300.0].map(|ft| below(1_700.0, ft)), [ahead, None]);
}

#[test]
fn an_aircraft_that_stands_still_enters_nothing() {
    let mut flier = Flier::at(270.0, 3.5, 90.0);
    flier.fly(1.0);
    let mut fix = flier.suite.sensed.gps.unwrap();
    fix.ground_speed_kt = 0.0;
    let standing = standing(&space(), &fix, 2_000.0, MARGIN_FT).unwrap();
    assert_eq!(
        (standing.nearness, standing.entry_s),
        (Nearness::Near, None)
    );
}

#[test]
fn how_far_above_an_airspace_it_is_near_is_for_whoever_asks() {
    let fix = GpsFix {
        at: FIELD,
        altitude_ft: Some(2_700.0),
        ground_speed_kt: 120.0,
        track_deg: 90.0,
        vertical_fpm: Some(0.0),
        accuracy_ft: 10.0,
        height_accuracy_ft: None,
        augmented: true,
        integrity_lost: false,
    };
    let within = |margin_ft| standing(&space(), &fix, 2_700.0, margin_ft);
    assert_eq!(within(200.0), None);
    let near = within(201.0).unwrap();
    assert_eq!((near.nearness, near.entry_s), (Nearness::Near, None));
}

#[test]
fn what_the_aircraft_is_in_is_told_before_what_it_enters_and_that_before_what_is_near() {
    let of = |nm, track| seen(nm, track, 2_000.0).unwrap();
    let mut all = [of(4.5, 360.0), of(20.0, 90.0), of(4.5, 90.0), of(1.0, 90.0)];
    all.sort_by(Standing::sooner);
    let nearness = all.map(|standing| standing.nearness);
    let order = [
        Nearness::Inside,
        Nearness::NearAndAhead,
        Nearness::Ahead,
        Nearness::Near,
    ];
    assert_eq!(nearness, order);
}
