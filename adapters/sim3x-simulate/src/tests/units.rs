//! The units beside the display in flights of the simulator: their knobs and keys, and their
//! screens in the drawn cockpit.

use std::rc::Rc;

use sim_core::ControlWork;
use sim_render::HeadlessGpu;
use sim3x_avionics::command::{RadioCommand, TunerId};
use sim3x_avionics::sensed::failures::Failure;
use sim3x_avionics::sensed::units::ComFault;
use sim3x_stack::Stack;
use simulate_app::{AvionicsPanel, PanelFrame, ScreenPicture, ScreenPlace};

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
    let before = (*units(&bench), shown(&bench));
    dial(&mut bench, "42");
    turn(&mut bench, "second_radio.tuning_large", 5);
    fly(&mut bench, 1.0);
    let after = (*units(&bench), shown(&bench));
    assert_ne!(after, before);
    bench.rewind_fully().unwrap();
    let code = |bench: &Bench| units(bench).transponder().unwrap().screen().unwrap();
    let begun = n642sp(Options::default());
    assert_eq!(tuned(&bench), tuned(&begun));
    assert_eq!(shown(&bench), shown(&begun));
    assert_eq!(code(&bench), code(&begun));
}

#[test]
fn the_units_keep_what_they_were_set_to_when_the_flight_begins_again() {
    let folder = tempfile::tempdir().unwrap();
    let mut bench = n642sp(in_folder(folder.path()));
    fly(&mut bench, 0.2);
    dial(&mut bench, "4271");
    turn(&mut bench, "second_radio.tuning_large", 2);
    turn(&mut bench, "second_radio.volume", -10);
    let kept = units(&bench).kept();
    bench.restart().unwrap();
    assert_eq!(units(&bench).kept(), kept);
    fly(&mut bench, 0.2);
    assert_eq!(shown(&bench), tuned(&bench));
    bench.close();
    // The next run has what the display wrote down of them.
    let again = n642sp(in_folder(folder.path()));
    assert_eq!(tuned(&again), shown(&again));
    let transponder = units(&again).transponder().unwrap().memory();
    assert_eq!(transponder.code.get(), 0o4271);
}

/// The screens of the cockpit as they are drawn.
struct Cockpit {
    bench: Bench,
    panel: DeckPanel,
    gpu: HeadlessGpu,
}

impl Cockpit {
    fn new() -> Self {
        let mut bench = n642sp(Options::default());
        fly(&mut bench, 0.5);
        let panel = DeckPanel::new(Rc::clone(&deck(&bench).unwrap().aboard));
        let gpu = pollster::block_on(HeadlessGpu::new()).unwrap();
        Self { bench, panel, gpu }
    }

    /// The names of the screens lit in a cockpit that has `places`, with the number of the
    /// picture on each.
    fn lit(&mut self, places: &[(&str, [u32; 2])]) -> Vec<(String, u64)> {
        let places = places.iter().map(|(name, size_px)| ScreenPlace {
            name: (*name).to_owned(),
            size_px: *size_px,
            in_view: true,
        });
        let frame = PanelFrame::new(&self.gpu.device, &self.gpu.queue, [1_280, 800])
            .with_cockpit_screens(places.collect());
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
}

const RADIO: (&str, [u32; 2]) = ("second_radio", [480, 127]);
const TRANSPONDER: (&str, [u32; 2]) = ("transponder", [600, 124]);
const DISPLAY: (&str, [u32; 2]) = ("main_display", [1_280, 768]);

fn names(lit: &[(String, u64)]) -> Vec<&str> {
    lit.iter().map(|(name, _)| name.as_str()).collect()
}

#[test]
fn each_unit_is_on_its_own_screen_where_the_cockpit_has_one() {
    let mut cockpit = Cockpit::new();
    let all = [RADIO, TRANSPONDER, DISPLAY];
    let lit = cockpit.lit(&all);
    assert_eq!(names(&lit), ["main_display", "second_radio", "transponder"]);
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
