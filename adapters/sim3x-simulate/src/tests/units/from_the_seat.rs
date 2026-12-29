//! The units as the pilot has them from the seat: a finger where the screen is seen in the
//! window, and the switch of the avionics.

use simulate_app::Finger;

use super::*;

const WINDOW: [u32; 2] = [1_280, 800];
/// The window of the standby frequency on the navigator's screen, and the keys behind it that
/// dial 121.5 and enter it.
const TUNES: [[f64; 2]; 6] = [
    [541.0, 104.0],
    [118.0, 135.0],
    [197.0, 135.0],
    [118.0, 135.0],
    [434.0, 135.0],
    [540.0, 229.0],
];

/// The simulator's window on a flight of N642SP, the head turned to where the navigator is.
fn at_the_navigator() -> Bench {
    let equipment = install(Equipment::default(), Options::default());
    let bench = Bench::with_screen(equipment, WINDOW).unwrap();
    let mut bench = bench.expect("a graphics adapter");
    fly(&mut bench, 0.5);
    bench.draw_blocking(1).unwrap();
    let is_seen = |bench: &Bench| {
        TUNES
            .iter()
            .all(|at| bench.seen_at("navigator", *at).is_some())
    };
    for right in 0..6 {
        for down in 0..5 {
            bench.look(f64::from(right) * 10.0, f64::from(down) * -10.0);
            if is_seen(&bench) {
                bench.draw_blocking(1).unwrap();
                return bench;
            }
        }
    }
    panic!("the navigator is not to be seen");
}

/// A tap on the navigator where the pilot sees `at_px` of its picture: whether it was taken.
fn tap(bench: &mut Bench, at_px: [f64; 2]) -> bool {
    let at_px = bench.seen_at("navigator", at_px).unwrap();
    let taken = [FingerPhase::Down, FingerPhase::Up].map(|phase| {
        bench.touch(Finger {
            id: 3,
            phase,
            at_px,
        })
    });
    fly(bench, 0.1);
    assert_eq!(taken[0], taken[1]);
    taken[0]
}

fn lit(bench: &mut Bench) -> Vec<String> {
    bench.draw_blocking(1).unwrap();
    let screens = panel(bench).cockpit_screens().into_iter();
    screens.map(|screen| screen.name.to_owned()).collect()
}

#[test]
fn a_finger_from_the_seat_tunes_the_navigator_until_the_switch_takes_its_power() {
    let mut bench = at_the_navigator();
    let standby = |bench: &Bench| suite(bench).radios.com[0].standby_khz;
    for at_px in TUNES {
        assert!(tap(&mut bench, at_px), "{at_px:?}");
    }
    assert_eq!(standby(&bench), 121_500);
    let all_lit = lit(&mut bench);
    assert!(all_lit.iter().any(|name| name == "navigator"));

    let kept = units(&bench).kept();
    assert!(bench.work("elec.avionics", ControlWork::ToDetent(0)));
    fly(&mut bench, 1.0);
    let has_power = |bench: &Bench| {
        let units = units(bench);
        let radio = units.second_radio().unwrap().view().is_some();
        let navigator = units.navigator().unwrap().is_on();
        [navigator, radio, units.transponder().unwrap().is_on()]
    };
    assert_eq!(has_power(&bench), [false; 3]);
    let on_battery = units(&bench).standby().unwrap();
    assert!(on_battery.view().is_some(), "it has a battery of its own");
    let dark = lit(&mut bench);
    for name in ["navigator", "second_radio", "transponder"] {
        assert!(!dark.iter().any(|lit| lit == name), "{name}");
    }
    assert!(!tap(&mut bench, TUNES[0]), "it is dark");

    assert!(bench.work("elec.avionics", ControlWork::ToDetent(1)));
    fly(&mut bench, 10.0);
    assert_eq!(has_power(&bench), [true; 3]);
    assert_eq!(lit(&mut bench), all_lit);
    let again = units(&bench).kept();
    assert_eq!(again.navigator, kept.navigator);
    assert_eq!(again.second_radio, kept.second_radio);
    let [mut again, kept] = [again, kept].map(|kept| kept.transponder.unwrap());
    // The aircraft is in the air, where its trip timer goes on (190-01499-00 Rev. H, sec. 3.2).
    let trip_s = std::mem::replace(&mut again.pages.trip_s, kept.pages.trip_s);
    assert!(trip_s > kept.pages.trip_s);
    assert_eq!(again, kept);
}
