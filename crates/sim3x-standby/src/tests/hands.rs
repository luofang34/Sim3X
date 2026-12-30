//! The menu and what is selected there.

use super::*;
use crate::MenuItem::{Altitude, Back, Heading as HeadingItem, Page as PageItem};
use crate::{Ground, MenuItem, Page, Window};

/// One in level flight, 3,000 feet high on a heading of 078, for long.
fn flying() -> Bench {
    let mut bench = Bench::on(true);
    bench.wait(1.0);
    bench
}

/// One on which the menu has led to this.
fn selecting(item: MenuItem) -> Bench {
    let mut bench = flying();
    bench.push();
    bench.turn(if item == HeadingItem { 1 } else { 2 });
    bench.push();
    bench
}

fn climb_to(bench: &mut Bench, feet: f64) {
    if let Some(air) = &mut bench.inputs.air {
        air.pressure_alt_ft = feet;
    }
    bench.wait(STEP_S);
}

/// Sec. 1.5.2 and fig. 1-15.
#[test]
fn the_knob_opens_the_menu_goes_through_it_and_selects() {
    let mut bench = flying();
    assert_eq!(bench.view().window, None);
    let setting = bench.view().setting;
    bench.push();
    assert_eq!(bench.view().window, Some(Window::Menu(Back)));
    for (clicks, at) in [
        (1, HeadingItem),
        (1, Altitude),
        (1, PageItem),
        (1, PageItem),
        (-2, HeadingItem),
    ] {
        bench.turn(clicks);
        assert_eq!(bench.view().window, Some(Window::Menu(at)));
    }
    bench.push();
    assert_eq!(bench.view().window, Some(Window::Heading));
    bench.push();
    assert_eq!(bench.view().window, None, "the push is done with it");
    bench.push();
    bench.turn(i32::MAX);
    bench.turn(i32::MIN);
    bench.push();
    assert_eq!(bench.view().window, None, "back");
    assert_eq!(bench.view().setting, setting, "the altimeter stands");
}

/// Sec. 1.5.1, 2.2, 2.2.2 and figs. 1-14 to 1-16.
#[test]
fn hsi_page_switches_turns_heading_bug_syncs_on_hold_and_respects_setup() {
    let mut bench = flying();
    assert_eq!(bench.view().page, Page::Pfd);
    bench.push();
    bench.turn(3);
    assert_eq!(bench.view().window, Some(Window::Menu(PageItem)));
    bench.push();
    assert_eq!(bench.view().page, Page::Hsi);
    assert_eq!(bench.view().window, None);

    // Direct knob turn on HSI adjusts heading bug instead of altimeter setting.
    let setting = bench.view().setting;
    bench.turn(-13);
    assert_eq!(bench.view().heading_bug, Some(65));
    assert_eq!(bench.view().setting, setting);

    // Short press opens the HSI menu, and long press syncs heading bug without opening menu.
    bench.hold_knob(limits().syncs_after_s + 2.0 * STEP_S);
    assert_eq!(bench.view().heading_bug, Some(78));
    assert_eq!(bench.view().window, None);

    // Menu switches back to PFD.
    bench.push();
    assert_eq!(bench.view().window, Some(Window::Menu(Back)));
    bench.turn(3);
    assert_eq!(bench.view().window, Some(Window::Menu(PageItem)));
    bench.push();
    assert_eq!(bench.view().page, Page::Pfd);

    // Disabling HSI in setup omits Page from the menu.
    bench.unit.setup.hsi_disabled = true;
    bench.push();
    bench.turn(i32::MAX);
    assert_eq!(bench.view().window, Some(Window::Menu(Altitude)));
}

/// Sec. 1.4.1.2: power cycle returns to PFD, and missing heading falls back to ground track.
#[test]
fn hsi_page_tracks_ground_without_heading_and_resets_to_pfd_when_dark() {
    let mut bench = flying();
    bench.unit.setup.hears_navigator = true;
    bench.inputs.hears_navigator = true;
    bench.inputs.heading = None;
    bench.inputs.ground = Some(Ground {
        speed_kt: 110.0,
        track_deg: 248.6,
    });
    bench.wait(STEP_S);
    bench.push();
    bench.turn(3);
    bench.push();
    assert_eq!(bench.view().page, Page::Hsi);
    bench.hold_knob(limits().syncs_after_s + 2.0 * STEP_S);
    assert_eq!(bench.view().heading_bug, Some(249));
    bench.inputs.is_broken = true;
    bench.wait(STEP_S);
    bench.inputs.is_broken = false;
    bench.wait(STEP_S);
    assert_eq!(bench.view().page, Page::Pfd);
}

/// Sec. 2.1.5.
#[test]
fn a_heading_is_selected_with_the_knob_and_the_present_one_by_holding_it() {
    let mut bench = selecting(HeadingItem);
    assert_eq!(bench.view().heading_bug, None);
    bench.turn(-13);
    assert_eq!(bench.view().heading_bug, Some(65), "from where it points");
    bench.turn(-66);
    assert_eq!(bench.view().heading_bug, Some(359));
    bench.turn(1);
    assert_eq!(bench.view().heading_bug, Some(360));
    bench.hold_knob(limits().syncs_after_s + 2.0 * STEP_S);
    assert_eq!(bench.view().heading_bug, Some(78));
    let window = bench.view().window;
    assert_eq!(window, Some(Window::Heading), "to let go is no push");
}

/// Sec. 2.1.5: without a magnetometer it goes by its track.
#[test]
fn without_a_heading_a_track_is_selected() {
    let mut bench = selecting(HeadingItem);
    bench.unit.setup.hears_navigator = true;
    bench.inputs.hears_navigator = true;
    bench.inputs.heading = None;
    bench.inputs.ground = Some(Ground {
        speed_kt: 100.0,
        track_deg: 248.6,
    });
    bench.wait(STEP_S);
    bench.hold_knob(limits().syncs_after_s + 2.0 * STEP_S);
    assert_eq!(bench.view().heading_bug, Some(249));
}

/// Sec. 2.1.3.
#[test]
fn an_altitude_is_selected_with_the_knob_and_the_present_one_by_holding_it() {
    let mut bench = selecting(Altitude);
    let feet = |bench: &Bench| bench.view().altitude_bug.map(|bug| bug.feet);
    climb_to(&mut bench, 3_044.0);
    assert_eq!(feet(&bench), None);
    bench.turn(5);
    assert_eq!(feet(&bench), Some(3_500));
    bench.turn(-600);
    assert_eq!(feet(&bench), Some(-1_000));
    bench.hold_knob(limits().syncs_after_s + 2.0 * STEP_S);
    assert_eq!(feet(&bench), Some(3_040));
    bench.push();
    assert_eq!(feet(&bench), Some(3_040));
}

/// The push that opens it is not the one that takes over the present value.
#[test]
fn a_knob_that_stays_in_selects_nothing() {
    let mut bench = flying();
    bench.push();
    bench.turn(1);
    bench.hold_knob(3.0 * limits().syncs_after_s);
    assert_eq!(bench.view().window, Some(Window::Heading));
    assert_eq!(bench.view().heading_bug, None);
}

/// Sec. 2.1.3.2.
#[test]
fn the_selected_altitude_flashes_as_the_aircraft_comes_near_and_is_yellow_when_it_leaves() {
    let mut bench = flying();
    climb_to(&mut bench, 1_500.0);
    bench.unit.hear_altitude(3_000.0);
    // Whether it has been away in the seconds after the aircraft came there, and in those that
    // follow, and whether it is yellow.
    let mut at = |feet: f64| {
        climb_to(&mut bench, feet);
        let mut flashes = || {
            let mut was_away = false;
            for _ in 0..40 {
                bench.wait(STEP_S);
                was_away |= !bench.view().altitude_bug.unwrap().is_lit;
            }
            was_away
        };
        let early = flashes();
        flashes();
        let late = flashes();
        [early, late, bench.view().altitude_bug.unwrap().was_left]
    };
    assert_eq!(at(1_600.0), [false; 3]);
    assert_eq!(at(2_010.0), [true, false, false], "1,000 feet away");
    assert_eq!(at(2_850.0), [true, false, false], "200 feet away");
    assert_eq!(at(3_190.0), [false; 3]);
    assert_eq!(at(3_210.0), [true, false, true], "it has left");
    assert_eq!(at(3_190.0), [true, false, false], "it is back");
    bench.unit.hear_altitude(5_000.0);
    bench.wait(STEP_S);
    assert!(!bench.view().altitude_bug.unwrap().was_left);
}

/// What the display selects is selected here, and what it sets is marked for a while.
#[test]
fn it_hears_what_the_display_selects_and_sets() {
    let mut bench = flying();
    bench.unit.hear_heading(0.2);
    bench.unit.hear_altitude(5_500.0);
    bench.unit.hear_setting(30.04);
    bench.unit.hear_heading(f64::NAN);
    bench.unit.hear_altitude(f64::INFINITY);
    bench.wait(STEP_S);
    let view = bench.view();
    assert_eq!(view.heading_bug, Some(360));
    assert_eq!(view.altitude_bug.map(|bug| bug.feet), Some(5_500));
    assert!(view.setting_is_followed);
    bench.wait(limits().marks_for_s);
    assert!(!bench.view().setting_is_followed);
    bench.unit.hear_setting(30.05);
    bench.turn(1);
    assert!(!bench.view().setting_is_followed, "the knob here sets it");
    for (told, has) in [(90.0, 90), (360.0, 360), (0.0, 360)] {
        bench.unit.hear_heading(told);
        assert_eq!(bench.unit.selected_heading(), Some(has));
    }
}

/// Dark, it hears nothing and knows nothing of what was selected.
#[test]
fn what_was_selected_is_gone_with_the_picture() {
    let mut bench = selecting(HeadingItem);
    bench.turn(4);
    bench.inputs.is_broken = true;
    bench.wait(STEP_S);
    bench.unit.hear_heading(90.0);
    bench.unit.hear_altitude(4_000.0);
    bench.push();
    bench.turn(3);
    bench.inputs.is_broken = false;
    bench.wait(STEP_S);
    let view = bench.view();
    assert_eq!((view.heading_bug, view.altitude_bug), (None, None));
    assert_eq!(view.window, None);
}
