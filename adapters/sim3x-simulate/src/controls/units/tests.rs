//! The knobs and keys of the units, worked in the cockpit.

use sim3x_avionics::Suite;
use sim3x_avionics::aircraft::c172s;
use sim3x_avionics::sensed::Sensed;
use sim3x_avionics::sensed::failures::Failures;
use sim3x_lines::SupplyInput;
use sim3x_stack::aircraft::n642sp;
use sim3x_stack::{Feeds, Kept, Told};
use sim3x_transponder::{Figures, Page};

use super::*;

const STEP_S: f64 = 0.02;

/// The units of N642SP with hands on them.
#[derive(Debug, Clone, PartialEq)]
struct Bench {
    on_units: OnUnits,
    stack: Stack,
    volts: f64,
}

impl Bench {
    fn new() -> Self {
        let radios = Suite::new(c172s("N12345")).radios;
        let signals: Vec<Signal> = named(&n642sp()).map(|it| it.signal()).collect();
        let mut bench = Self {
            on_units: OnUnits::told(&n642sp(), &signals),
            stack: Stack::new(&n642sp(), &Kept::default(), &radios).unwrap(),
            volts: 28.0,
        };
        bench.stand(&[], 6.0);
        bench
    }

    /// For `seconds` all stands at rest but what is `moved`.
    fn stand(&mut self, moved: &[(&str, f64)], seconds: f64) {
        let stands = |control: PanelControl| {
            let id = control.id();
            let moved = moved.iter().find(|(name, _)| *name == id);
            Some(moved.map_or(0.0, |(_, value)| *value))
        };
        let values: Vec<_> = named(&n642sp()).map(stands).collect();
        for (name, _) in moved {
            assert!(
                named(&n642sp()).any(|control| control.id() == *name),
                "{name}"
            );
        }
        let feeds = Feeds::all(SupplyInput::Volts(self.volts));
        for _ in 0..(seconds / STEP_S).round() as usize {
            self.on_units.step(&values, &mut self.stack);
            let mut told = Told {
                clear_is_down: self.on_units.clear_is_held(),
                ..Told::only(feeds)
            };
            told.standby.power_is_down = self.on_units.standby_power_is_held();
            told.standby.knob_is_down = self.on_units.standby_knob_is_held();
            let mut sensed = Sensed::default();
            self.stack
                .step(&told, &Failures::default(), &mut sensed, STEP_S);
        }
    }

    /// `key` is pressed for a moment.
    fn press(&mut self, key: &str) {
        self.stand(&[(key, 1.0)], STEP_S);
        self.stand(&[], STEP_S);
    }

    /// The active and the standby frequency for speech, kilohertz.
    fn com(&self) -> [u32; 2] {
        let com = self.stack.second_radio().unwrap().memory().com.channels;
        [com.active.khz(), com.standby.khz()]
    }

    fn code(&self) -> u16 {
        self.stack.transponder().unwrap().memory().code.get()
    }
}

/// Models of aircraft place them by these names.
#[test]
fn they_have_the_names_that_aircraft_call_them_by() {
    let named: Vec<PanelControl> = named(&n642sp()).collect();
    let of = |unit: &str| -> Vec<&str> {
        let on_it = named.iter().filter(|control| control.unit == unit);
        on_it.map(|control| control.name.as_str()).collect()
    };
    let radio = "volume volume_push tuning_large tuning_small tuning_push upper_soft lower_soft \
                 transfer menu monitor";
    assert_eq!(of("second_radio"), radio.split(' ').collect::<Vec<_>>());
    let navigator = "volume volume_push tuning_large tuning_small tuning_push home direct_to";
    assert_eq!(of("navigator"), navigator.split(' ').collect::<Vec<_>>());
    let transponder = "on standby altitude ident off vfr function enter cursor clear digit_0 \
                       digit_1 digit_2 digit_3 digit_4 digit_5 digit_6 digit_7 digit_8 digit_9";
    assert_eq!(
        of("transponder"),
        transponder.split(' ').collect::<Vec<_>>()
    );
    assert_eq!(of("standby_display"), ["setting", "setting_push", "power"]);
    assert_eq!(PanelControl::first_repeated(&named), None);
}

/// One unit can be taken without the other.
#[test]
fn an_aircraft_has_the_keys_of_the_units_it_has() {
    let only = Fitting {
        transponder: n642sp().transponder,
        ..Fitting::default()
    };
    assert!(named(&only).all(|control| control.unit == TRANSPONDER));
    assert_eq!(named(&only).count(), 20);
    assert_eq!(named(&Fitting::default()).count(), 0);
}

#[test]
fn the_knobs_tune_the_second_radio_and_its_key_brings_the_frequency_into_use() {
    let mut bench = Bench::new();
    let [active, standby] = bench.com();
    let turned = [
        ("second_radio.tuning_large", 2.0),
        ("second_radio.tuning_small", -1.0),
    ];
    bench.stand(&turned, 0.1);
    let tuned = standby + 2_000 - 25;
    assert_eq!(bench.com(), [active, tuned], "each click once");
    let transfer = [&turned[..], &[("second_radio.transfer", 1.0)]].concat();
    bench.stand(&transfer, STEP_S);
    bench.stand(&turned, STEP_S);
    assert_eq!(bench.com(), [tuned, active]);
}

/// A key held long enough does what it does when held, and nothing more when it is let go.
#[test]
fn a_key_of_the_second_radio_can_be_held() {
    let mut bench = Bench::new();
    bench.press("second_radio.transfer");
    let [active, standby] = bench.com();
    assert_ne!(active, 121_500);
    bench.stand(&[("second_radio.transfer", 1.0)], 3.0);
    assert_eq!(bench.com()[0], 121_500, "the emergency frequency");
    let held = bench.com();
    bench.stand(&[], STEP_S);
    assert_eq!(bench.com(), held, "was {active} and {standby}");
}

#[test]
fn the_keys_of_the_transponder_dial_a_code_and_choose_the_mode() {
    let mut bench = Bench::new();
    for key in ["digit_4", "digit_2", "digit_7", "digit_1"] {
        bench.press(&format!("transponder.{key}"));
    }
    assert_eq!(bench.code(), 0o4271);
    bench.press("transponder.vfr");
    assert_eq!(bench.code(), 0o1200);
    bench.press("transponder.standby");
    let memory = |bench: &Bench| bench.stack.transponder().unwrap().memory();
    assert_eq!(memory(&bench).mode, TransponderMode::Standby);
    bench.press("transponder.off");
    assert!(!bench.stack.transponder().unwrap().is_on());
    bench.press("transponder.altitude");
    assert!(bench.stack.transponder().unwrap().is_on());
    assert_eq!(memory(&bench).mode, TransponderMode::Altitude);
}

/// 190-01499-00 Rev. H, table 2-4.
#[test]
fn the_function_keys_of_the_transponder_work_its_pages() {
    let mut bench = Bench::new();
    let page = |bench: &Bench| bench.stack.transponder().unwrap().screen().unwrap().page;
    assert!(matches!(page(&bench), Page::FlightId(_)));
    bench.press("transponder.function");
    assert_eq!(page(&bench), Page::UpCounter(0));
    bench.press("transponder.enter");
    bench.stand(&[], 2.5);
    assert_eq!(page(&bench), Page::UpCounter(2), "it was started");
    bench.press("transponder.digit_9");
    assert!(matches!(page(&bench), Page::DownCounter { .. }));
    bench.press("transponder.cursor");
    assert_eq!(page(&bench), Page::DownCounterEntry([None; 6]));
    bench.press("transponder.clear");
    bench.press("transponder.digit_8");
    assert!(matches!(page(&bench), Page::UpCounter(_)));
}

#[test]
fn the_transponder_hears_that_the_key_for_clearing_is_held() {
    let mut bench = Bench::new();
    let entered = |bench: &Bench| match bench.stack.transponder().unwrap().screen()?.figures {
        Figures::Entry(places) => Some(places.iter().flatten().count()),
        Figures::InUse(_) => None,
    };
    for key in ["digit_4", "digit_2", "digit_7"] {
        bench.press(&format!("transponder.{key}"));
    }
    assert_eq!(entered(&bench), Some(3));
    bench.stand(&[("transponder.clear", 1.0)], STEP_S);
    assert!(bench.on_units.clear_is_held());
    assert_eq!(entered(&bench), Some(2));
    bench.stand(&[("transponder.clear", 1.0)], 3.0);
    assert_eq!(entered(&bench), Some(0), "back at the first place");
    bench.stand(&[], STEP_S);
    assert!(!bench.on_units.clear_is_held());
}

/// Knobs turn and keys move without power, and nothing of that is made up for later.
#[test]
fn hands_on_a_dark_unit_do_nothing() {
    let mut bench = Bench::new();
    let (com, code) = (bench.com(), bench.code());
    bench.volts = 0.0;
    bench.stand(&[], 2.0);
    let turned = ("second_radio.tuning_large", 4.0);
    bench.stand(&[turned, ("transponder.digit_1", 1.0)], 0.1);
    bench.volts = 28.0;
    bench.stand(&[turned], 6.0);
    assert_eq!((bench.com(), bench.code()), (com, code));
    bench.stand(&[("second_radio.tuning_large", 5.0)], STEP_S);
    assert_eq!(bench.com(), [com[0], com[1] + 1_000]);
}

/// A flight that is taken back has the knobs as they stood and the keys that were held.
#[test]
fn a_copy_goes_on_as_the_original_does() {
    let mut bench = Bench::new();
    let held = [
        ("second_radio.transfer", 1.0),
        ("second_radio.volume", -3.0),
        ("transponder.clear", 1.0),
    ];
    bench.stand(&held, 0.5);
    let mut copy = bench.clone();
    for bench in [&mut bench, &mut copy] {
        bench.stand(&held, 2.0);
        bench.stand(&[("second_radio.volume", 1.0)], 0.2);
    }
    assert_eq!(bench, copy);
}

#[test]
fn an_aircraft_that_tells_of_none_is_no_fault() {
    let mut bench = Bench::new();
    let before = bench.stack.clone();
    bench.on_units = OnUnits::told(&n642sp(), &[]);
    bench.on_units.step(&[], &mut bench.stack);
    assert_eq!(bench.stack, before);
}

#[test]
fn the_knobs_of_the_navigator_tune_the_first_radio() {
    let mut bench = Bench::new();
    let tuned = |bench: &Bench| {
        let com = bench
            .stack
            .navigator()
            .unwrap()
            .memory()
            .radios
            .com
            .channels;
        [com.active.khz(), com.standby.khz()]
    };
    let [active, standby] = tuned(&bench);
    bench.stand(&[("navigator.tuning_large", 1.0)], STEP_S);
    bench.stand(
        &[
            ("navigator.tuning_large", 1.0),
            ("navigator.tuning_small", 2.0),
        ],
        STEP_S,
    );
    assert_eq!(tuned(&bench), [active, standby + 1_050]);
    assert_eq!(bench.com(), Bench::new().com(), "the second one is alone");
}

/// The press of a knob is one that is held and let go, as the unit goes by both.
#[test]
fn the_navigator_is_told_when_its_keys_go_down_and_when_they_are_let_go() {
    let mut bench = Bench::new();
    let knobs = |bench: &Bench| match bench.stack.navigator().unwrap().screen() {
        Some(sim3x_navigator::Screen::Page(view)) => (view.knobs, view.radio.side),
        other => panic!("{other:?}"),
    };
    let at_rest = knobs(&bench);
    bench.stand(&[("navigator.volume_push", 1.0)], 1.0);
    assert_ne!(knobs(&bench).0, at_rest.0, "it says what holding does");
    bench.stand(&[], STEP_S);
    assert_eq!(knobs(&bench), at_rest);
    bench.press("navigator.tuning_push");
    assert_eq!(knobs(&bench).1, sim3x_navigator::Side::Nav);
}

/// The knob sets the altimeter, a hundredth of an inch with each click, and its push opens the menu,
/// in which it sets what was chosen there (190-01112-12 Rev. M, sec. 1.5.2).
#[test]
fn the_knob_of_the_standby_display_sets_its_altimeter_and_works_its_menu() {
    use sim3x_standby::{MenuItem, Window};

    let mut bench = Bench::new();
    let set = |bench: &Bench| bench.stack.standby().unwrap().setting_inhg();
    let window = |bench: &Bench| bench.stack.standby().unwrap().view().unwrap().window;
    assert_eq!(set(&bench), 29.92);
    let turned = |to: f64| ("standby_display.setting", to);
    bench.stand(&[turned(4.0)], STEP_S);
    assert_eq!(set(&bench), 29.96);
    // Pressed while it stands where it was turned to.
    let push = |bench: &mut Bench, at: f64| {
        bench.stand(&[turned(at), ("standby_display.setting_push", 1.0)], STEP_S);
        bench.stand(&[turned(at)], STEP_S);
    };
    push(&mut bench, 4.0);
    assert_eq!(window(&bench), Some(Window::Menu(MenuItem::Back)));
    bench.stand(&[turned(5.0)], STEP_S);
    push(&mut bench, 5.0);
    assert_eq!(window(&bench), Some(Window::Heading));
    bench.stand(&[turned(2.0)], STEP_S);
    let heading = bench.stack.standby().unwrap().selected_heading();
    assert_eq!(heading, Some(357), "three to the left of north");
    push(&mut bench, 2.0);
    assert_eq!((window(&bench), set(&bench)), (None, 29.96));
}

/// 190-01112-12 Rev. M, sec. 1.4.2.
#[test]
fn a_press_of_the_key_of_the_standby_display_lets_the_knob_set_its_light() {
    let mut bench = Bench::new();
    let light = |bench: &Bench| bench.stack.standby().unwrap().light();
    assert_eq!(light(&bench), None);
    bench.press("standby_display.power");
    bench.stand(&[("standby_display.setting", -4.0)], STEP_S);
    assert_eq!(light(&bench), Some(0.8));
}

/// Without the bus it lives on, until its key has been held.
#[test]
fn the_key_of_the_standby_display_puts_it_out_and_on() {
    let mut bench = Bench::new();
    bench.volts = 0.0;
    bench.stand(&[], 1.0);
    let is_lit = |bench: &Bench| bench.stack.standby().unwrap().view().is_some();
    assert!(is_lit(&bench) && !bench.stack.transponder().unwrap().is_on());
    let power = ("standby_display.power", 1.0);
    bench.stand(&[power], 4.0);
    assert!(is_lit(&bench) && bench.on_units.standby_power_is_held());
    bench.stand(&[power], 2.0);
    assert!(!is_lit(&bench));
    bench.stand(&[], 1.0);
    bench.press("standby_display.power");
    assert!(is_lit(&bench));
}
