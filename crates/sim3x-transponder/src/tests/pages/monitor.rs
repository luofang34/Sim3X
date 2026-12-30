//! The altitudes: 190-01499-00 Rev. H, sec. 3.3.

use super::*;
use crate::Watch;

fn at_feet(feet: Option<f64>) -> Inputs {
    Inputs {
        display: Some(ToTransponder {
            pressure_altitude: feet.map(altitude),
        }),
        ..at(Place::Air)
    }
}

/// A unit at 9,500 feet that watches over that altitude.
fn watching() -> Transponder {
    let mut unit = turned_to(parked(), 2, 1);
    unit.step(&at_feet(Some(9_500.0)), STEP_S);
    press_all(&mut unit, &[Key::Cursor, Key::Enter]);
    unit
}

fn watch(unit: &Transponder) -> Watch {
    match page(unit) {
        Page::AltitudeMonitor { watch, .. } => watch,
        other => panic!("{other:?}"),
    }
}

fn is_leaving(unit: &Transponder) -> bool {
    matches!(page(unit), Page::LeavingAltitude { .. })
}

/// Whether what the page shows comes and goes in the second after this.
fn flashes(unit: &Transponder, inputs: &Inputs) -> bool {
    let mut unit = *unit;
    let mut seen = Vec::new();
    for _ in 0..8 {
        unit.step(inputs, STEP_S);
        seen.push(match page(&unit) {
            Page::AltitudeMonitor { is_lit, .. } | Page::LeavingAltitude { is_lit } => is_lit,
            other => panic!("{other:?}"),
        });
    }
    seen.contains(&false)
}

#[test]
fn the_pressure_altitude_is_the_one_that_is_sent() {
    let mut unit = turned_to(parked(), 2, 0);
    for (feet, shown) in [(2_788.0, 2_790), (-94.0, -90), (0.0, 0)] {
        unit.step(&at_feet(Some(feet)), STEP_S);
        assert_eq!(page(&unit), Page::PressureAltitude(Some(shown)));
    }
    unit.step(&at_feet(None), STEP_S);
    assert_eq!(page(&unit), Page::PressureAltitude(None));
}

/// It is on by the cursor and ENT, at the altitude there is then, and off the same way.
#[test]
fn the_watch_is_set_to_the_altitude_at_which_it_is_switched_on() {
    let mut unit = turned_to(parked(), 2, 1);
    assert_eq!(watch(&unit), Watch::Off);
    assert_eq!(press(&mut unit, Key::Enter), Err(Refused::KeyInhibited));
    let mut unit = watching();
    assert_eq!(watch(&unit), Watch::By(Some(0)));
    unit.step(&at_feet(Some(9_412.0)), STEP_S);
    assert_eq!(watch(&unit), Watch::By(Some(-90)));
    unit.step(&at_feet(None), STEP_S);
    assert_eq!(watch(&unit), Watch::By(None));
    press_all(&mut unit, &[Key::Cursor, Key::Enter]);
    assert_eq!(watch(&unit), Watch::Off);
    let before = {
        press_all(&mut unit, &[Key::Cursor]);
        unit
    };
    assert_eq!(
        press(&mut unit, Key::Enter),
        Err(Refused::KeyInhibited),
        "no altitude"
    );
    assert_eq!(unit, before);
}

/// The guide's example: it trips at 9,250 and at 9,750 feet.
#[test]
fn leaving_the_altitude_is_said_for_two_seconds_and_then_the_page_of_the_watch_comes_up() {
    for gone in [9_250.0, 9_750.0, 12_000.0] {
        let mut unit = watching();
        press_all(&mut unit, &[Key::Function]);
        let inside = 9_500.0 + (gone - 9_500.0_f64).clamp(-249.0, 249.0);
        run(&mut unit, &at_feet(Some(inside)), 1.0);
        assert!(!is_leaving(&unit), "{inside}");
        unit.step(&at_feet(Some(gone)), STEP_S);
        for _ in 0..15 {
            assert!(is_leaving(&unit), "{gone}");
            unit.step(&at_feet(Some(gone)), STEP_S);
        }
        assert!(is_leaving(&unit));
        unit.step(&at_feet(Some(gone)), STEP_S);
        assert_eq!(watch(&unit), Watch::By(Some((gone - 9_500.0) as i32)));
        assert_eq!(place(&unit), [1, 3]);
    }
}

#[test]
fn clear_ends_the_flashing_and_the_watch_goes_on() {
    let gone = at_feet(Some(9_800.0));
    let back = at_feet(Some(9_700.0));
    let mut unit = watching();
    assert!(!flashes(&unit, &back));
    run(&mut unit, &gone, 0.25);
    assert!(is_leaving(&unit) && flashes(&unit, &gone));
    let mut at_once = unit;
    press_all(&mut at_once, &[Key::Clear]);
    assert_eq!(watch(&at_once), Watch::By(Some(300)));
    assert!(!flashes(&at_once, &gone));

    run(&mut unit, &gone, 2.0);
    assert!(!is_leaving(&unit) && flashes(&unit, &gone));
    press_all(&mut unit, &[Key::Clear]);
    assert!(!flashes(&unit, &gone));
    assert_eq!(
        watch(&unit),
        Watch::By(Some(300)),
        "it did not leave the page"
    );

    // Back within the limit it is as new.
    run(&mut unit, &back, 1.0);
    assert!(!flashes(&unit, &back));
    unit.step(&gone, STEP_S);
    assert!(is_leaving(&unit));
}

/// The installer can set another limit.
#[test]
fn the_limit_is_the_installers() {
    let mut setup = open();
    setup.pages.monitor.away_ft = 100.0;
    let mut unit = unit_with(setup);
    unit.step(&at_feet(Some(9_500.0)), STEP_S);
    let mut unit = turned_to(unit, 2, 1);
    press_all(&mut unit, &[Key::Cursor, Key::Enter]);
    unit.step(&at_feet(Some(9_600.0)), STEP_S);
    assert!(is_leaving(&unit));
}

/// Without a source for a temperature it has none, and no density altitude either.
#[test]
fn the_page_for_the_outside_air_is_there() {
    assert_eq!(
        page(&turned_to(parked(), 2, 2)),
        Page::OutsideAir {
            sat_c: None,
            dalt_ft: None,
        }
    );
}

#[test]
fn outside_air_shows_sat_and_density_altitude_when_available() {
    let mut unit = turned_to(parked(), 2, 2);
    let hot_high = Inputs {
        outside_air_c: Some(20.0),
        ..at_feet(Some(5_000.0))
    };
    unit.step(&hot_high, STEP_S);
    // ISA at 5,000 ft is ~5.09 °C; +14.91 °C -> ~6,770 ft DALT.
    assert_eq!(
        page(&unit),
        Page::OutsideAir {
            sat_c: Some(20),
            dalt_ft: Some(6_770),
        }
    );
    // Negative SAT without pressure altitude shows SAT only.
    let cold_no_alt = Inputs {
        outside_air_c: Some(-12.6),
        ..at_feet(None)
    };
    unit.step(&cold_no_alt, STEP_S);
    assert_eq!(
        page(&unit),
        Page::OutsideAir {
            sat_c: Some(-13),
            dalt_ft: None,
        }
    );
}

#[test]
fn leaving_altitude_raises_a_one_shot_voice_alert_edge() {
    let mut unit = watching();
    assert!(!unit.took_leaving_alert());
    unit.step(&at_feet(Some(9_800.0)), STEP_S);
    assert!(unit.is_leaving_altitude());
    assert!(unit.took_leaving_alert());
    assert!(!unit.took_leaving_alert());
    unit.step(&at_feet(Some(9_800.0)), STEP_S);
    assert!(!unit.took_leaving_alert());
    // Returns inside limit, then trips again -> raises alert again.
    run(&mut unit, &at_feet(Some(9_500.0)), 2.5);
    unit.step(&at_feet(Some(9_200.0)), STEP_S);
    assert!(unit.took_leaving_alert());
}
