//! The light, the contrast and the position: 190-01499-00 Rev. H, sec. 3.4.

use super::*;
use crate::{Fix, Level};

fn lit(share: f64) -> Inputs {
    Inputs {
        cockpit_light: Some(share),
        ..at(Place::Ground)
    }
}

fn level(unit: &Transponder) -> Level {
    match page(unit) {
        Page::Backlight(level) | Page::Contrast(level) => level,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_screen_is_as_light_as_the_cockpit_wants_with_the_offset_of_the_crew() {
    let mut unit = turned_to(parked(), 3, 0);
    assert_eq!((unit.light(), level(&unit).percent), (None, 100));
    unit.step(&lit(0.5), STEP_S);
    let level_of = |percent, offset, is_chosen| Level {
        percent,
        offset,
        is_chosen,
    };
    assert_eq!(level(&unit), level_of(50, 0, false));
    press_all(&mut unit, &[Key::Cursor, UP, UP, UP]);
    assert_eq!(level(&unit), level_of(65, 15, true));
    assert_eq!(unit.light(), Some(0.65));
    press_all(&mut unit, &[DOWN, Key::Enter]);
    assert_eq!(level(&unit), level_of(60, 10, false));
    press_all(&mut unit, &[DOWN]);
    assert_eq!(place(&unit), [1, 4], "without the cursor it turns the page");

    let mut again = Transponder::new(open(), unit.memory());
    again.step(&lit(0.5), STEP_S);
    assert_eq!(again.light(), Some(0.6), "it is kept");
    again.step(&DARK, STEP_S);
    assert_eq!(again.light(), None);
}

#[test]
fn an_offset_has_its_ends_and_never_makes_the_screen_unreadable() {
    let mut unit = turned_to(parked(), 3, 0);
    unit.step(&lit(0.1), STEP_S);
    press_all(&mut unit, &[Key::Cursor]);
    press_all(&mut unit, &[DOWN; 30]);
    assert_eq!(level(&unit).offset, -50);
    assert_eq!(unit.light(), Some(0.05));
    press_all(&mut unit, &[UP; 60]);
    assert_eq!(level(&unit).offset, 50);
    unit.step(&lit(f64::NAN), STEP_S);
    assert_eq!(unit.light(), None);
}

#[test]
fn the_contrast_has_an_offset_of_its_own() {
    let mut unit = turned_to(parked(), 3, 1);
    press_all(&mut unit, &[Key::Cursor, UP, UP, UP]);
    let expected = Level {
        percent: 65,
        offset: 15,
        is_chosen: true,
    };
    assert_eq!(level(&unit), expected);
    let kept = unit.memory().pages;
    assert_eq!((kept.light_offset, kept.contrast_offset), (0, 15));
}

#[test]
fn the_page_of_the_position_says_how_it_is_found_and_from_which_source() {
    let mut unit = turned_to(parked(), 3, 3);
    let of = |kind: Option<Option<PositionKind>>| Inputs {
        position: kind.map(|kind| PositionReport { kind, ..position() }),
        ..at(Place::Ground)
    };
    let kinds = [
        (Some(Some(PositionKind::Differential)), Fix::Corrected),
        (Some(Some(PositionKind::Unaugmented)), Fix::Satellites),
        (Some(None), Fix::Satellites),
        (None, Fix::None),
    ];
    for (kind, fix) in kinds {
        unit.step(&of(kind), STEP_S);
        let is_chosen = false;
        assert_eq!(page(&unit), Page::Position { fix, is_chosen });
        let mut unit = unit;
        press_all(&mut unit, &[Key::Cursor, Key::Enter]);
        let is_in_use = kind.is_some();
        assert_eq!(page(&unit), Page::PositionSource { is_in_use });
        for key in [UP, DOWN, Key::Enter] {
            assert_eq!(
                press(&mut unit, key),
                Err(Refused::KeyInhibited),
                "the only one"
            );
        }
        press_all(&mut unit, &[Key::Clear]);
        assert_eq!(page(&unit), Page::Position { fix, is_chosen });
    }
}
