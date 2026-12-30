//! The units beside the display in flights of the simulator: their knobs and keys, and their
//! screens in the drawn cockpit.

mod from_the_seat;
mod kept;
mod map;
mod satellites;

use std::rc::Rc;

use sim_core::ControlWork;
use sim_maplibre::SharedMapRuntime;
use sim_render::HeadlessGpu;
use sim3x_avionics::command::{RadioCommand, TunerId};
use sim3x_avionics::sensed::failures::{Failure, NavigatorFailure};
use sim3x_avionics::sensed::units::ComFault;
use sim3x_avionics::suite::fms::LegKind;
use sim3x_avionics::suite::nav::NavSource;
use sim3x_panel::pixels_blocking;
use sim3x_stack::Stack;
use simulate_app::{
    AvionicsPanel, FingerPhase, PanelFrame, ScreenPicture, ScreenPlace, ScreenTouch,
};

use super::disk::in_folder;
use super::*;

const PRESS: ControlWork = ControlWork::ToDetent(1);
const COM2: TunerId = TunerId::Com(1);

fn units(bench: &Bench) -> &Stack {
    deck(bench).unwrap().units()
}

/// The active and the standby frequency for speech that the second radio is on, kilohertz.
fn tuned(bench: &Bench) -> [u32; 2] {
    let com = units(bench).second_radio().unwrap().memory().com.channels;
    [com.active.khz(), com.standby.khz()]
}

/// What the display has of it.
fn shown(bench: &Bench) -> [u32; 2] {
    let [_, com] = &suite(bench).radios.com;
    [com.active_khz, com.standby_khz]
}

fn turn(bench: &mut Bench, knob: &str, clicks: i32) {
    assert!(bench.work(knob, ControlWork::Turn(clicks)), "{knob}");
    fly(bench, 0.1);
}

fn press(bench: &mut Bench, key: &str) {
    for work in [PRESS, ControlWork::Release] {
        assert!(bench.work(key, work), "{key}");
        fly(bench, 0.1);
    }
}

fn dial(bench: &mut Bench, code: &str) {
    for digit in code.chars() {
        press(bench, &format!("transponder.digit_{digit}"));
    }
}

fn radio(bench: &mut Bench, command: RadioCommand) {
    deck_mut(bench).command(Command::Radio(command)).unwrap();
}

#[test]
fn the_knobs_in_the_cockpit_tune_the_second_radio_and_the_display_has_it_too() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 0.2);
    let [active, standby] = shown(&bench);
    turn(&mut bench, "second_radio.tuning_large", 2);
    turn(&mut bench, "second_radio.tuning_small", 3);
    let turned = standby + 2_075;
    assert_eq!(tuned(&bench), [active, turned]);
    assert_eq!(shown(&bench), [active, turned]);
    press(&mut bench, "second_radio.transfer");
    assert_eq!(shown(&bench), [turned, active]);
    radio(&mut bench, RadioCommand::Standby(COM2, 124_700));
    assert_eq!(tuned(&bench), [turned, 124_700], "at once");
}

#[test]
fn a_code_dialled_in_the_cockpit_is_the_one_the_display_has() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 0.2);
    dial(&mut bench, "4271");
    press(&mut bench, "transponder.ident");
    let transponder = &suite(&bench).radios.transponder;
    assert_eq!(transponder.code, 0o4271);
    assert!(transponder.ident_s > 0.0);
    radio(&mut bench, RadioCommand::Code(0o0363));
    let kept = units(&bench).transponder().unwrap().memory();
    assert_eq!(kept.code.get(), 0o0363);
}

/// The flight that was taken back goes on as it went on before.
#[test]
fn the_units_go_back_with_the_flight() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 4.0);
    let before = (units(&bench).clone(), shown(&bench));
    dial(&mut bench, "42");
    turn(&mut bench, "second_radio.tuning_large", 5);
    fly(&mut bench, 1.0);
    let after = (units(&bench).clone(), shown(&bench));
    assert_ne!(after, before);
    bench.rewind_fully().unwrap();
    let code = |bench: &Bench| units(bench).transponder().unwrap().screen().unwrap();
    let begun = n642sp(Options::default());
    assert_eq!(tuned(&bench), tuned(&begun));
    assert_eq!(shown(&bench), shown(&begun));
    assert_eq!(code(&bench), code(&begun));
}

/// All of them, bit for bit, with a key that is held while the flight goes back.
#[test]
fn the_units_do_the_same_again_after_the_flight_went_back() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 1.0);
    assert!(bench.work("standby_display.power", PRESS));
    turn(&mut bench, "standby_display.setting", 3);
    turn(&mut bench, "second_radio.tuning_small", 2);
    fly(&mut bench, 3.0);
    bench.rewind(1.0).unwrap();
    let flown = |bench: &mut Bench| {
        turn(bench, "standby_display.setting", 2);
        turn(bench, "navigator.tuning_large", 1);
        dial(bench, "42");
        fly(bench, 3.0);
        units(bench).clone()
    };
    let begun = units(&bench).clone();
    assert!(begun.standby().unwrap().view().is_some());
    let first = flown(&mut bench);
    assert_eq!(
        first.standby().unwrap().view(),
        None,
        "held for long enough"
    );
    bench.rewind(3.6).unwrap();
    assert_eq!(*units(&bench), begun);
    assert_eq!(flown(&mut bench), first);
}

/// The screens of the cockpit as they are drawn.
struct Cockpit {
    bench: Bench,
    panel: DeckPanel,
    gpu: HeadlessGpu,
    /// What draws the maps of the app, if it has any.
    engine: Option<SharedMapRuntime>,
}

impl Cockpit {
    fn new() -> Self {
        let mut bench = n642sp(Options::default());
        fly(&mut bench, 0.5);
        let panel = DeckPanel::new(Rc::clone(&deck(&bench).unwrap().aboard));
        let gpu = pollster::block_on(HeadlessGpu::new()).unwrap();
        Self {
            bench,
            panel,
            gpu,
            engine: None,
        }
    }

    /// A finger is put on `screen` at `at_px` and lifted again: whether the panel took it.
    fn tap(&mut self, screen: &str, at_px: [f64; 2]) -> bool {
        let taken = [FingerPhase::Down, FingerPhase::Up].map(|phase| {
            let touch = ScreenTouch {
                screen,
                id: 7,
                phase,
                at_px,
            };
            let avionics = self.bench.avionics_mut().unwrap();
            self.panel.touch_screen(avionics, touch)
        });
        fly(&mut self.bench, 0.1);
        taken == [true; 2]
    }

    /// The names of the screens lit in a cockpit that has `places`, with the number of the
    /// picture on each.
    fn lit(&mut self, places: &[(&str, [u32; 2])]) -> Vec<(String, u64)> {
        let places = places.iter().map(|(name, size_px)| ScreenPlace {
            name: (*name).to_owned(),
            size_px: *size_px,
            in_view: true,
            in_view_ahead: true,
        });
        let frame = PanelFrame::new(&self.gpu.device, &self.gpu.queue, [1_280, 800])
            .with_cockpit_screens(places.collect());
        let frame = match &self.engine {
            Some(engine) => frame.with_maps(engine, None),
            None => frame,
        };
        self.panel.draw(self.bench.avionics().unwrap(), &frame);
        let screens = self.panel.cockpit_screens().into_iter();
        let lit = screens.map(|screen| match screen.picture {
            ScreenPicture::Texture { drawing, .. } => {
                assert_eq!(screen.primary, screen.name == "main_display");
                (screen.name.to_owned(), drawing)
            }
            _ => panic!("a picture from memory"),
        });
        lit.collect()
    }

    /// The mean of red, green and blue of the picture on the screen at `place`.
    fn mean_of(&mut self, place: (&str, [u32; 2])) -> f64 {
        let rows = self.pixels_of(place);
        let colours = rows.chunks(4).flat_map(|pixel| &pixel[..3]);
        colours.map(|part| f64::from(*part)).sum::<f64>() / (rows.len() / 4 * 3) as f64
    }

    /// Red, green, blue and one more of each pixel of that picture, row by row.
    fn pixels_of(&mut self, place: (&str, [u32; 2])) -> Vec<u8> {
        self.lit(&[place]);
        let screen = self.panel.cockpit_screens().into_iter().next().unwrap();
        let ScreenPicture::Texture { texture, .. } = screen.picture else {
            panic!("a picture from memory");
        };
        let gpu = (&self.gpu.device, &self.gpu.queue);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        pixels_blocking(gpu, &view, place.1).unwrap()
    }
}

const NAVIGATOR: (&str, [u32; 2]) = ("navigator", [600, 287]);
const RADIO: (&str, [u32; 2]) = ("second_radio", [480, 127]);
const TRANSPONDER: (&str, [u32; 2]) = ("transponder", [600, 124]);
const STANDBY: (&str, [u32; 2]) = ("standby_display", [640, 478]);
const DISPLAY: (&str, [u32; 2]) = ("main_display", [1_280, 768]);

fn names(lit: &[(String, u64)]) -> Vec<&str> {
    lit.iter().map(|(name, _)| name.as_str()).collect()
}

#[test]
fn each_unit_is_on_its_own_screen_where_the_cockpit_has_one() {
    let mut cockpit = Cockpit::new();
    let all = [RADIO, STANDBY, TRANSPONDER, DISPLAY, NAVIGATOR];
    let lit = cockpit.lit(&all);
    let beside = [
        "navigator",
        "second_radio",
        "transponder",
        "standby_display",
    ];
    assert_eq!(names(&lit), [&["main_display"][..], &beside].concat());
    assert_eq!(names(&cockpit.lit(&[TRANSPONDER])), ["transponder"]);
    assert_eq!(names(&cockpit.lit(&[])), [""; 0]);
}

/// A picture that is the same is not drawn again, and one with another frequency is.
#[test]
fn a_screen_follows_its_unit() {
    let mut cockpit = Cockpit::new();
    let first = cockpit.lit(&[RADIO, TRANSPONDER]);
    assert_eq!(cockpit.lit(&[RADIO, TRANSPONDER]), first);
    turn(&mut cockpit.bench, "second_radio.tuning_large", 1);
    let next = cockpit.lit(&[RADIO, TRANSPONDER]);
    assert_ne!(next[0], first[0]);
    assert_eq!(next[1], first[1]);
}

#[test]
fn a_unit_without_power_is_dark_and_the_others_are_not() {
    let mut cockpit = Cockpit::new();
    let fail = |cockpit: &mut Cockpit, failure| {
        let installation = &mut deck_mut(&mut cockpit.bench).installation;
        installation.failures.repair_all();
        installation.failures.fail(failure);
        fly(&mut cockpit.bench, 1.0);
    };
    fail(&mut cockpit, Failure::Com(2, ComFault::Silent));
    let all = [RADIO, TRANSPONDER, DISPLAY];
    assert_eq!(names(&cockpit.lit(&all)), ["main_display", "transponder"]);
    fail(&mut cockpit, Failure::TransponderPower);
    let lit = cockpit.lit(&all);
    assert_eq!(names(&lit), ["main_display", "second_radio"], "it starts");
}

/// A screen that gives off a twentieth of its light looks that dark in daylight, and as light as
/// any to eyes that are used to the night. In sRGB that is a quarter of white, and less of what is
/// darker.
#[test]
fn a_dimmed_screen_can_be_read_at_night_and_not_by_day() {
    let mut cockpit = Cockpit::new();
    press(&mut cockpit.bench, "standby_display.power");
    turn(&mut cockpit.bench, "standby_display.setting", -30);
    let light = units(&cockpit.bench).standby().unwrap().light();
    assert_eq!(light, Some(0.05));
    let [day, night] = [20_000.0, 0.1].map(|lux| {
        let suite = &mut deck_mut(&mut cockpit.bench).installation.suite;
        suite.sensed.cockpit_lux = Some(lux);
        cockpit.mean_of(STANDBY)
    });
    assert!(day < 0.25 * night && night > 20.0, "{day} {night}");
}

/// Taps on the picture of the navigator dial a frequency, which the display has too.
#[test]
fn the_navigator_is_worked_with_a_finger_on_its_screen() {
    let mut cockpit = Cockpit::new();
    let standby = |cockpit: &Cockpit| suite(&cockpit.bench).radios.com[0].standby_khz;
    let [window, one, two, five, enter] = [
        [541.0, 104.0],
        [118.0, 135.0],
        [197.0, 135.0],
        [434.0, 135.0],
        [540.0, 229.0],
    ];
    for at_px in [window, one, two, one, five, enter] {
        assert!(cockpit.tap("navigator", at_px));
    }
    assert_eq!(standby(&cockpit), 121_500);
    assert!(!cockpit.tap("second_radio", window), "that has no touch");
    assert_eq!(standby(&cockpit), 121_500);
}

/// An airport is entered on the picture of the navigator, and is in the plan of the display.
#[test]
fn a_plan_is_made_with_a_finger_on_the_navigator() {
    let mut cockpit = Cockpit::new();
    let planned = |cockpit: &Cockpit| {
        let points = suite(&cockpit.bench).fms.navigator.flown.plan.points();
        let idents = points.map(|point| point.ident.to_string());
        idents.collect::<Vec<_>>()
    };
    assert_eq!(planned(&cockpit), [""; 0]);
    let empty = {
        assert!(cockpit.tap("navigator", [221.0, 204.0]), "its page");
        cockpit.lit(&[NAVIGATOR])
    };
    let [add, k, b, e, d, enter] = [
        [212.0, 74.0],
        [305.0, 183.0],
        [161.0, 119.0],
        [328.0, 119.0],
        [273.0, 119.0],
        [539.0, 228.0],
    ];
    for at_px in [add, k, b, e, d, enter] {
        assert!(cockpit.tap("navigator", at_px), "{at_px:?}");
    }
    assert_eq!(planned(&cockpit), ["KBED"]);
    fly(&mut cockpit.bench, 0.1);
    assert_ne!(cockpit.lit(&[NAVIGATOR]), empty, "it stands in the list");
}

/// Flies direct to the airport KBED with the key beside the screen and with a finger on it.
fn fly_direct(cockpit: &mut Cockpit) {
    let bench = &mut cockpit.bench;
    for work in [PRESS, ControlWork::Release] {
        assert!(bench.work("navigator.direct_to", work));
        fly(bench, 0.1);
    }
    let [waypoint, k, b, e, d, enter] = [
        [280.0, 58.0],
        [305.0, 183.0],
        [161.0, 119.0],
        [328.0, 119.0],
        [273.0, 119.0],
        [539.0, 228.0],
    ];
    let activate = enter;
    for at_px in [waypoint, k, b, e, d, enter, activate] {
        assert!(cockpit.tap("navigator", at_px), "{at_px:?}");
    }
}

/// The display flies the course that is made at the navigator.
#[test]
fn a_direct_course_is_made_with_the_key_and_a_finger_on_the_navigator() {
    let mut cockpit = Cockpit::new();
    let flown = |cockpit: &Cockpit| {
        let leg = suite(&cockpit.bench).fms.navigator.flown.leg.as_ref();
        leg.map(|leg| (leg.kind, leg.to.ident().to_owned()))
    };
    assert_eq!(flown(&cockpit), None);
    fly_direct(&mut cockpit);
    let there = (LegKind::DirectTo, "KBED".to_owned());
    assert_eq!(flown(&cockpit), Some(there));
}

/// The keys of the page with the guidance work the needle of the display and the course that it
/// flies.
#[test]
fn the_needle_and_a_course_that_is_held_are_worked_with_a_finger_on_the_navigator() {
    let mut cockpit = Cockpit::new();
    fly_direct(&mut cockpit);
    let bench = &mut cockpit.bench;
    assert!(bench.work("navigator.home", PRESS));
    fly(bench, 0.7);
    assert!(bench.work("navigator.home", ControlWork::Release));
    fly(bench, 0.1);
    let source = |cockpit: &Cockpit| suite(&cockpit.bench).nav.source;
    let [cdi, obs] = [[115.0, 220.0], [431.0, 220.0]];
    for follows in [NavSource::Vloc(0), NavSource::Gps] {
        assert!(cockpit.tap("navigator", cdi));
        assert_eq!(source(&cockpit), follows);
    }
    let [two, seven, four] = [[197.0, 134.0], [197.0, 216.0], [357.0, 134.0]];
    for at_px in [obs, two, seven, four, [539.0, 228.0]] {
        assert!(cockpit.tap("navigator", at_px), "{at_px:?}");
    }
    let held = |cockpit: &Cockpit| suite(&cockpit.bench).fms.navigator.flown.obs_deg();
    assert!((held(&cockpit).unwrap() - 274.0).abs() < 1e-6);
    assert!(cockpit.tap("navigator", obs));
    assert_eq!(held(&cockpit), None);
}

#[test]
fn a_dark_navigator_takes_no_finger() {
    let mut cockpit = Cockpit::new();
    let installation = &mut deck_mut(&mut cockpit.bench).installation;
    installation
        .failures
        .fail(Failure::Com(1, ComFault::Silent));
    fly(&mut cockpit.bench, 1.0);
    let navigator = units(&cockpit.bench).navigator().unwrap();
    assert!(navigator.is_on(), "its radio alone has failed");
    let installation = &mut deck_mut(&mut cockpit.bench).installation;
    installation
        .failures
        .fail(Failure::Navigator(NavigatorFailure::Lost));
    fly(&mut cockpit.bench, 1.0);
    assert!(!cockpit.tap("navigator", [541.0, 104.0]));
    let lit = cockpit.lit(&[NAVIGATOR, RADIO]);
    assert_eq!(names(&lit), ["second_radio"]);
}

/// One altimeter setting, whichever of the two knobs is turned.
#[test]
fn the_knob_of_the_standby_display_sets_the_altimeter_of_the_display_too() {
    let mut bench = n642sp(Options::default());
    fly(&mut bench, 0.2);
    let settings = |bench: &Bench| {
        let own = units(bench).standby().unwrap().setting_inhg();
        [own, suite(bench).selections.baro_inhg]
    };
    assert_eq!(settings(&bench), [29.92, 29.92]);
    turn(&mut bench, "standby_display.setting", 5);
    fly(&mut bench, 0.2);
    assert_eq!(settings(&bench), [29.97, 29.97]);
    let baro = Command::Select(Select::Baro(30.11));
    deck_mut(&mut bench).command(baro).unwrap();
    fly(&mut bench, 0.2);
    assert_eq!(settings(&bench), [30.11, 30.11]);
}

/// Its key puts it out while the rest of the cockpit goes on, and the display misses it.
#[test]
fn the_standby_display_can_be_put_out_by_its_key() {
    let mut cockpit = Cockpit::new();
    let all = [STANDBY, TRANSPONDER];
    let both = ["transponder", "standby_display"];
    assert_eq!(names(&cockpit.lit(&all)), both);
    assert!(cockpit.bench.work("standby_display.power", PRESS));
    fly(&mut cockpit.bench, 6.0);
    let released = ControlWork::Release;
    assert!(cockpit.bench.work("standby_display.power", released));
    fly(&mut cockpit.bench, 0.2);
    assert_eq!(names(&cockpit.lit(&all)), ["transponder"]);
    assert_eq!(suite(&cockpit.bench).sensed.standby, None);
}
