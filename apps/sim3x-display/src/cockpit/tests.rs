//! The panel's program and a cockpit's screen, on one computer.

use sim3x_cockpit::{Control, Glass, Picture, Screen};

use super::*;

mod delay;
mod sharing;

const SIZE: [u32; 2] = [1_024, 768];
/// Any port of this computer.
const NOWHERE: &str = "127.0.0.1:0";

fn unit(folder: &std::path::Path) -> Unit {
    let arguments = Arguments {
        emergency_glide: true,
        ..Arguments::default()
    };
    let session = Session::begin(folder.to_owned(), 0, arguments);
    let sound = Sound::new(Stand::Cockpit, folder);
    let tiles = folder.join("tiles");
    Unit::new(NOWHERE.parse().unwrap(), (session, sound), tiles).unwrap()
}

/// Goes on until the screen has a new picture.
fn picture(unit: &mut Unit, screen: &Screen) -> Picture {
    let end = Instant::now() + Duration::from_secs(30);
    while Instant::now() < end {
        unit.step_blocking().unwrap();
        if let Glass::New(picture) = screen.look() {
            return picture;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("no picture comes");
}

fn pixel(picture: &Picture, [x, y]: [usize; 2]) -> [u8; 3] {
    let at = (y * SIZE[0] as usize + x) * 4;
    picture.rgba()[at..at + 3].try_into().unwrap()
}

#[test]
fn the_cockpit_is_shown_the_panel_and_works_it() {
    let folder = tempfile::tempdir().unwrap();
    let mut unit = unit(folder.path());
    let screen = Screen::open(unit.server.address(), SIZE).unwrap();
    let first = picture(&mut unit, &screen);
    assert_eq!(first.size(), SIZE);
    if let Some(to) = std::env::var_os("SIM3X_COCKPIT_PICTURE") {
        let [width, height] = SIZE;
        let kind = image::ColorType::Rgba8;
        image::save_buffer(to, first.rgba(), width, height, kind).unwrap();
    }
    // The screen of the panel is dark at the start, and the case below it is not black.
    assert_ne!(pixel(&first, [512, 760]), [0; 3]);

    // A knob of the cockpit turns the selected heading of the avionics.
    let selected = |unit: &Unit| {
        let (suite, _) = unit.session.shown().unwrap();
        suite.selections.heading_deg
    };
    let before = selected(&unit);
    screen.say(Said::Control(Control::Heading, Worked::Turned(5)));
    let end = Instant::now() + Duration::from_secs(10);
    while selected(&unit) == before {
        assert!(Instant::now() < end, "the knob turns nothing");
        unit.step_blocking().unwrap();
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_wheel_over_the_map_turns_its_knob() {
    let folder = tempfile::tempdir().unwrap();
    let mut unit = unit(folder.path());
    let screen = Screen::open(unit.server.address(), SIZE).unwrap();
    picture(&mut unit, &screen);
    let knob = unit.easel.pixel_of(place_of(Control::RightInner).unwrap());
    // In the middle of the map, and at its edges.
    for on_glass in [[780.0, 300.0], [1_010.0, 60.0], [20.0, 500.0]] {
        assert_eq!(unit.wheel_place(on_glass), knob, "{on_glass:?}");
    }
    // Another knob beside the glass is turned itself.
    let other = unit.easel.pixel_of(place_of(Control::LeftOuter).unwrap());
    assert_eq!(unit.wheel_place(other), other);
}

#[test]
fn a_finger_is_lifted_when_the_cockpit_goes() {
    let folder = tempfile::tempdir().unwrap();
    let mut unit = unit(folder.path());
    let screen = Screen::open(unit.server.address(), SIZE).unwrap();
    picture(&mut unit, &screen);
    let touch = Said::Touch {
        phase: Phase::Down,
        at: [500.0, 300.0],
    };
    screen.say(touch);
    let end = Instant::now() + Duration::from_secs(10);
    while unit.down.is_empty() {
        assert!(Instant::now() < end, "no finger comes");
        unit.step_blocking().unwrap();
    }
    drop(screen);
    while !unit.down.is_empty() {
        assert!(Instant::now() < end, "the finger stays");
        unit.step_blocking().unwrap();
    }
}

/// A page is told with a pixel without colour that it is as before, so none may be the
/// panel's own.
#[test]
fn every_pixel_of_the_panel_is_opaque() {
    let folder = tempfile::tempdir().unwrap();
    let mut unit = unit(folder.path());
    let screen = Screen::open(unit.server.address(), SIZE).unwrap();
    let is_opaque = |picture: &Picture| {
        let pixels = picture.rgba().as_chunks::<4>().0;
        pixels.iter().all(|pixel| pixel[3] == u8::MAX)
    };
    let mut before = picture(&mut unit, &screen);
    assert!(is_opaque(&before));
    // The key that goes on from there, and one for a list over the map.
    for at in [[512.0, 597.0], [200.0, 707.0]] {
        for phase in [Phase::Down, Phase::Up] {
            screen.say(Said::Touch { phase, at });
            let end = Instant::now() + Duration::from_millis(150);
            while Instant::now() < end {
                unit.step_blocking().unwrap();
            }
        }
        let mut after = picture(&mut unit, &screen);
        for _ in 0..10 {
            assert!(is_opaque(&after));
            after = picture(&mut unit, &screen);
        }
        assert!(before.rgba() != after.rgba(), "{at:?} does nothing");
        before = after;
    }
}

/// Whether a window's display that may be heard would be, beside this one.
fn leaves_the_floor(folder: &std::path::Path) -> bool {
    let file = std::fs::File::open(folder.join("speaks.lock")).unwrap();
    file.try_lock_shared().is_ok()
}

#[test]
fn it_is_heard_for_as_long_as_a_cockpit_shows_it() {
    let folder = tempfile::tempdir().unwrap();
    let mut unit = unit(folder.path());
    unit.step_blocking().unwrap();
    assert!(unit.session.heard().is_some(), "there is something to hear");
    assert!(leaves_the_floor(folder.path()), "no cockpit is there");
    let screen = Screen::open(unit.server.address(), SIZE).unwrap();
    picture(&mut unit, &screen);
    unit.step_blocking().unwrap();
    assert!(!leaves_the_floor(folder.path()), "it speaks");
    drop(screen);
    let end = Instant::now() + Duration::from_secs(10);
    while !leaves_the_floor(folder.path()) {
        assert!(Instant::now() < end, "it goes on speaking");
        unit.step_blocking().unwrap();
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Goes on until the start-up page is gone, for on that page MENU leads to the configuration
/// mode.
fn pass_startup(unit: &mut Unit) {
    unit.easel.panel().pass_startup();
    let end = Instant::now() + Duration::from_secs(30);
    let is_passed = |unit: &mut Unit| {
        let (suite, _) = unit.session.shown().unwrap();
        unit.easel.panel().is_flown_by(suite)
    };
    while !is_passed(unit) {
        assert!(Instant::now() < end, "the start-up page stays");
        unit.step_blocking().unwrap();
    }
}

/// Has MENU pressed and let go while the panel does nothing, and goes on for two seconds.
/// Whether there is a picture of the screen then, which is what holding that key asks for.
fn is_photographed(held: Duration) -> bool {
    let folder = tempfile::tempdir().unwrap();
    let mut unit = unit(folder.path());
    let screen = Screen::open(unit.server.address(), SIZE).unwrap();
    picture(&mut unit, &screen);
    pass_startup(&mut unit);
    screen.say(Said::Control(Control::Menu, Worked::Pressed));
    std::thread::sleep(held);
    screen.say(Said::Control(Control::Menu, Worked::Released));
    // Long enough for either to count as held, if it is measured from here.
    std::thread::sleep(Duration::from_secs(1));
    let end = Instant::now() + Duration::from_secs(2);
    while Instant::now() < end {
        unit.step_blocking().unwrap();
    }
    let pictures = folder.path().join("card/screenshots");
    std::fs::read_dir(pictures).is_ok_and(|mut files| files.next().is_some())
}

#[test]
fn a_key_was_held_as_long_as_it_was_however_late_the_panel_is() {
    assert!(is_photographed(Duration::from_secs(1)), "held");
    assert!(!is_photographed(Duration::ZERO), "only pressed");
}
