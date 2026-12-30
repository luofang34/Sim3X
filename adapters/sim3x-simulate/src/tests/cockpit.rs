//! The display on its screen in the drawn cockpit, with the knobs and keys that are built in.

use std::rc::Rc;
use std::time::{Duration, Instant};

use sim_core::ControlWork;
use sim_render::HeadlessGpu;
use sim3x::face::SCREEN;
use sim3x_avionics::command::Select;
use sim3x_avionics::suite::DisplayPower;
use sim3x_avionics::suite::configuration::ConfigurationCommand;
use sim3x_panel::pixels_blocking;
use simulate_app::{
    AvionicsPanel, CockpitScreen, Finger, FingerPhase, PanelFrame, ScreenPicture, ScreenPlace,
    ScreenTouch, Unit,
};

use super::*;

const WINDOW: [u32; 2] = [1_280, 800];
const GLASS: [u32; 2] = [1_280, 768];

/// Where the crew looks from.
#[derive(Clone, Copy, PartialEq)]
enum From {
    /// Their seat, where they can read the screen.
    Seat,
    /// Their seat, from which they glance at something else.
    Aside,
    /// Outside, where they see it and cannot read it.
    Outside,
    /// An aircraft without the screen.
    Elsewhere,
}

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
        let mut cockpit = Self { bench, panel, gpu };
        cockpit.draw(From::Seat);
        assert_eq!(cockpit.panel.panel().unwrap().failure(), None);
        cockpit
    }

    fn draw(&mut self, from: From) {
        let screens = [("standby", [320, 240]), ("main_display", GLASS)];
        let screens = screens.map(|(name, size_px)| ScreenPlace {
            name: name.to_owned(),
            size_px,
            in_view: from == From::Seat,
            in_view_ahead: matches!(from, From::Seat | From::Aside),
        });
        let has = |place: &ScreenPlace| from != From::Elsewhere || place.name == "standby";
        let screens = screens.into_iter().filter(has).collect();
        let frame = PanelFrame::new(&self.gpu.device, &self.gpu.queue, WINDOW)
            .with_cockpit_screens(screens);
        self.panel.draw(self.bench.avionics().unwrap(), &frame);
    }

    fn attend(&mut self) {
        let avionics = self.bench.avionics_mut().unwrap();
        let unit = Unit {
            number: 1,
            avionics,
        };
        self.panel.attend(Some(unit));
    }

    fn is_in_window(&self) -> bool {
        !self.panel.quads().is_empty()
    }

    fn screen(&self) -> Option<CockpitScreen<'_>> {
        let mut screens = self.panel.cockpit_screens().into_iter();
        let screen = screens.next()?;
        assert_eq!((screen.name, screens.count()), ("main_display", 0));
        Some(screen)
    }

    /// The size of the picture and its number.
    fn picture(&self) -> Option<([u32; 2], u64)> {
        match self.screen()?.picture {
            ScreenPicture::Texture { texture, drawing } => {
                Some(([texture.width(), texture.height()], drawing))
            }
            _ => None,
        }
    }

    fn tap(&mut self, at_px: [f64; 2]) -> [bool; 2] {
        [FingerPhase::Down, FingerPhase::Up].map(|phase| {
            let touch = ScreenTouch {
                screen: "main_display",
                id: Finger::MOUSE,
                phase,
                at_px,
            };
            let avionics = self.bench.avionics_mut().unwrap();
            self.panel.touch_screen(avionics, touch)
        })
    }
}

/// One sees it where the aircraft has it, and nothing lies over the view outside.
#[test]
fn the_display_is_on_its_own_screen_and_not_in_the_window() {
    let mut cockpit = Cockpit::new();
    assert!(!cockpit.is_in_window());
    let (size, first) = cockpit.picture().unwrap();
    assert_eq!(size, GLASS);
    let screen = cockpit.screen().unwrap();
    let steps = screen.steps;
    assert!(screen.primary, "the crew flies by it");
    fly(&mut cockpit.bench, 0.5);
    cockpit.draw(From::Seat);
    assert!(cockpit.screen().unwrap().steps > steps, "it goes on");
    assert_ne!(cockpit.picture().unwrap().1, first, "with other pictures");
}

/// From outside the crew needs the panel in the window, and the screen stays lit.
#[test]
fn where_the_screen_cannot_be_read_the_panel_is_in_the_window() {
    let mut cockpit = Cockpit::new();
    cockpit.draw(From::Outside);
    assert!(cockpit.is_in_window());
    assert!(cockpit.picture().is_some());
    cockpit.draw(From::Seat);
    assert!(!cockpit.is_in_window());
    cockpit.draw(From::Elsewhere);
    assert!(cockpit.is_in_window(), "an aircraft without the screen");
    assert!(cockpit.picture().is_none());
}

/// It would cover the very radios that the pilot looks at.
#[test]
fn a_glance_aside_does_not_bring_the_panel_into_the_window() {
    let mut cockpit = Cockpit::new();
    cockpit.draw(From::Aside);
    assert!(!cockpit.is_in_window());
    assert!(cockpit.picture().is_some(), "the screen stays lit");
    cockpit.panel.next_size();
    cockpit.draw(From::Aside);
    assert!(cockpit.is_in_window(), "called, it comes all the same");
}

/// The key for the size goes from the cockpit to the lower part of the window, to all of it and
/// back.
#[test]
fn the_crew_can_call_the_panel_into_the_window() {
    let mut cockpit = Cockpit::new();
    for (in_window, fills, on_glass) in [
        (true, false, true),
        (true, true, false),
        (false, false, true),
    ] {
        cockpit.panel.next_size();
        cockpit.draw(From::Seat);
        assert_eq!(cockpit.is_in_window(), in_window);
        assert_eq!(cockpit.panel.fills_window(), fills);
        assert_eq!(cockpit.picture().is_some(), on_glass);
    }
}

#[test]
fn fingers_work_the_glass_only_while_it_is_there() {
    let mut cockpit = Cockpit::new();
    let page = [1_180.0, 740.0];
    let before = cockpit.picture();
    assert_eq!(cockpit.tap(page), [true; 2]);
    cockpit.draw(From::Seat);
    assert_ne!(cockpit.picture(), before);
    let in_window = Finger {
        id: Finger::MOUSE,
        phase: FingerPhase::Down,
        at_px: [640.0, 700.0],
    };
    let avionics = cockpit.bench.avionics_mut().unwrap();
    assert!(
        !cockpit.panel.touch(avionics, in_window),
        "nothing is there"
    );
    let avionics = cockpit.bench.avionics_mut().unwrap();
    assert!(!cockpit.panel.turn(avionics, [640.0, 700.0], 1.0));
    cockpit.draw(From::Elsewhere);
    assert_eq!(cockpit.tap(page), [false; 2]);
}

/// The simulator follows no finger on a panel that it no longer shows, so the servos would stay off.
#[test]
fn a_button_held_on_the_panel_is_let_go_when_the_panel_goes() {
    let mut cockpit = Cockpit::new();
    cockpit.draw(From::Outside);
    cockpit.attend();
    let disconnect = [1_300.0 - SCREEN.x, 47.0 - SCREEN.y];
    let finger = Finger {
        id: 7,
        phase: FingerPhase::Down,
        at_px: cockpit.panel.panel().unwrap().window_px_of(disconnect),
    };
    let avionics = cockpit.bench.avionics_mut().unwrap();
    assert!(cockpit.panel.touch(avionics, finger));
    let holds = |cockpit: &Cockpit| deck(&cockpit.bench).unwrap().yoke().disconnect;
    cockpit.attend();
    assert!(holds(&cockpit));
    cockpit.draw(From::Seat);
    cockpit.attend();
    assert!(!holds(&cockpit));
}

/// What lies on the glass has no room for the sources of its maps, which the simulator tells of.
#[test]
fn maps_on_the_glass_are_credited_beside_it() {
    let mut cockpit = Cockpit::new();
    let shown = cockpit.panel.panel().unwrap().attribution();
    assert_eq!(cockpit.panel.credits(), shown);
    cockpit.draw(From::Elsewhere);
    assert!(cockpit.panel.credits().is_empty());
}

/// The button is wired to the servos and to the avionics, not to a panel.
#[test]
fn the_button_on_the_yoke_lets_the_autopilot_go() {
    let equipment = install(Equipment::default(), Options::default());
    let bench = Bench::with_screen(equipment, WINDOW).unwrap();
    let mut bench = bench.expect("a graphics adapter");
    fly(&mut bench, 5.0);
    let key = Command::Afcs(AfcsKey::Autopilot);
    deck_mut(&mut bench).command(key).unwrap();
    fly(&mut bench, 0.2);
    assert!(suite(&bench).afcs.is_engaged());
    assert!(bench.work("yoke.disconnect", ControlWork::ToDetent(1)));
    fly(&mut bench, 0.2);
    assert!(deck(&bench).unwrap().yoke().disconnect);
    assert!(bench.work("yoke.disconnect", ControlWork::Release));
    fly(&mut bench, 0.2);
    assert!(!suite(&bench).afcs.is_engaged());
    assert!(!deck(&bench).unwrap().yoke().disconnect);
}

/// A knob in the cockpit is turned while the flight goes on, and the avionics hear of it.
#[test]
fn a_knob_built_into_the_cockpit_reaches_the_avionics() {
    let equipment = install(Equipment::default(), Options::default());
    let bench = Bench::with_screen(equipment, WINDOW).unwrap();
    let mut bench = bench.expect("a graphics adapter");
    fly(&mut bench, 0.5);
    bench.draw_blocking(2).unwrap();
    let heading = |bench: &Bench| suite(bench).selections.heading_deg;
    deck_mut(&mut bench)
        .command(Command::Select(Select::Heading(90.0)))
        .unwrap();
    fly(&mut bench, 0.2);
    let before = heading(&bench);
    assert!(bench.work("mode_controller.heading", ControlWork::Turn(5)));
    fly(&mut bench, 0.2);
    bench.attend();
    fly(&mut bench, 0.2);
    let turned = heading(&bench) - before;
    assert!((turned - 5.0).abs() < 0.01, "turned by {turned}");
}

/// The switch in the cockpit is on the bus that the panel lives on.
#[test]
fn the_avionics_switch_takes_the_panel_its_power_and_gives_it_back() {
    const SWITCH: &str = "elec.avionics";
    let mut cockpit = Cockpit::new();
    fly(&mut cockpit.bench, 5.0);
    let on_for_s = sensed(&cockpit.bench).uptime_s;
    assert!(cockpit.bench.work(SWITCH, ControlWork::ToDetent(0)));
    fly(&mut cockpit.bench, 1.0);
    assert_eq!(suite(&cockpit.bench).status.display, DisplayPower::Off);
    let lit = cockpit.picture().unwrap().1;
    cockpit.draw(From::Seat);
    let dark = cockpit.picture().unwrap().1;
    assert_ne!(dark, lit, "the screen shows that it is off");
    // Time stands still for it, whatever a finger does.
    let still = suite(&cockpit.bench).clone();
    cockpit.tap([640.0, 384.0]);
    fly(&mut cockpit.bench, 2.0);
    assert_eq!(*suite(&cockpit.bench), still);
    assert!(cockpit.bench.work(SWITCH, ControlWork::ToDetent(1)));
    fly(&mut cockpit.bench, 0.5);
    assert!(suite(&cockpit.bench).status.display.is_on());
    assert!(sensed(&cockpit.bench).uptime_s < on_for_s, "it starts anew");
    cockpit.draw(From::Seat);
    assert_ne!(cockpit.picture().unwrap().1, dark);
}

const MENU: &str = "main_display.menu";

impl Cockpit {
    fn work(&mut self, control: &str, work: ControlWork) {
        assert!(self.bench.work(control, work), "{control}");
        self.goes_on();
    }

    /// Works the switch of the avionics and goes on until its bus has followed.
    fn switch_avionics(&mut self, detent: u8) {
        self.work("elec.avionics", ControlWork::ToDetent(detent));
        for _ in 0..20 {
            self.goes_on();
        }
    }

    /// A frame of the simulator.
    fn goes_on(&mut self) {
        fly(&mut self.bench, FRAME_S);
        self.draw(From::Seat);
        self.attend();
    }

    /// Goes on for this long by the clock on the wall, by which a key is held.
    fn goes_on_for(&mut self, long: Duration) {
        let began = Instant::now();
        while began.elapsed() < long {
            self.goes_on();
        }
    }

    fn display(&self) -> DisplayPower {
        suite(&self.bench).status.display
    }

    /// Presses `control`, lets go of it and sees what came of that.
    fn press(&mut self, control: &str) {
        self.work(control, ControlWork::ToDetent(1));
        self.work(control, ControlWork::Release);
        self.goes_on();
    }

    /// Touches the screen, and says whether it looks otherwise for that.
    fn changes_with(&mut self, at_px: [f64; 2]) -> bool {
        let before = self.pixels();
        assert_eq!(self.tap(at_px), [true; 2]);
        self.goes_on();
        self.pixels() != before
    }

    fn pixels(&self) -> Vec<u8> {
        let (screen, size) = self.panel.panel().unwrap().screen();
        pixels_blocking((&self.gpu.device, &self.gpu.queue), screen, size).unwrap()
    }
}

/// Longer than a key has to be held.
const HELD: Duration = Duration::from_millis(900);

/// 190-01115-01 Rev. BA, sec. 31.2, has the key held while the power comes on. A hand that has
/// only a mouse closes the switch first, and then holds the key.
#[test]
fn the_menu_key_held_after_the_switch_or_before_it_leads_to_the_configuration_mode() {
    for key_first in [false, true] {
        let mut cockpit = Cockpit::new();
        cockpit.switch_avionics(0);
        assert_eq!(cockpit.display(), DisplayPower::Off);
        if key_first {
            cockpit.work(MENU, ControlWork::ToDetent(1));
            cockpit.goes_on_for(HELD);
            cockpit.switch_avionics(1);
        } else {
            cockpit.switch_avionics(1);
            assert_eq!(cockpit.display(), DisplayPower::On);
            cockpit.work(MENU, ControlWork::ToDetent(1));
            cockpit.goes_on_for(HELD);
        }
        cockpit.goes_on();
        let set_up = cockpit.display().configuration();
        let papers = suite(&cockpit.bench).aircraft.mass.empty_aircraft();
        assert_eq!(set_up.map(|it| it.empty), Some(papers), "{key_first}");
        cockpit.work(MENU, ControlWork::Release);
        // The switch still takes the display its power, and what is not saved goes with it.
        let weight = Command::Configure(ConfigurationCommand::EmptyWeight(1_712.5));
        deck_mut(&mut cockpit.bench).command(weight).unwrap();
        cockpit.switch_avionics(0);
        assert_eq!(cockpit.display(), DisplayPower::Off);
        cockpit.switch_avionics(1);
        assert_eq!(cockpit.display(), DisplayPower::On);
        assert_eq!(suite(&cockpit.bench).load.empty, None);
    }
}

/// Each finger is where the pages of the mode have their buttons, so it finds them only if the
/// screen in the cockpit shows those pages.
#[test]
fn the_empty_aircraft_is_weighed_anew_with_one_hand_in_the_cockpit() {
    let mut cockpit = Cockpit::new();
    cockpit.switch_avionics(0);
    cockpit.switch_avionics(1);
    cockpit.work(MENU, ControlWork::ToDetent(1));
    cockpit.goes_on_for(HELD);
    cockpit.work(MENU, ControlWork::Release);
    assert!(!cockpit.changes_with([107.0, 130.0]), "a page without use");
    assert!(cockpit.changes_with([107.0, 304.0]), "that of the weights");
    let empty_weight = [1_089.0, 143.0];
    let digits = [
        [550.0, 252.0],
        [550.0, 434.0],
        [640.0, 252.0],
        [640.0, 524.0],
    ];
    let enter = [780.0, 624.0];
    for button in [empty_weight].into_iter().chain(digits).chain([enter]) {
        assert!(cockpit.changes_with(button), "{button:?}");
    }
    let empty = |cockpit: &Cockpit| {
        cockpit
            .display()
            .configuration()
            .map(|it| it.empty.weight_lb)
    };
    assert_eq!(empty(&cockpit), Some(1_720.0));
    cockpit.press("main_display.back");
    assert!(cockpit.changes_with([960.0, 656.0]), "it asks");
    assert!(cockpit.display().configuration().is_some(), "not yet");
    assert!(cockpit.changes_with([732.0, 438.0]), "yes");
    assert!(cockpit.display().is_dark(), "it starts again");
    fly(&mut cockpit.bench, 26.0);
    cockpit.goes_on();
    assert_eq!(cockpit.display(), DisplayPower::On);
    let weighed = suite(&cockpit.bench).load.empty;
    assert_eq!(weighed.map(|it| it.weight_lb), Some(1_720.0));
}
