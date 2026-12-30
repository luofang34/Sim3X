//! The panel of the flight deck in the simulator's window, and what else a frame has to do
//! for it: its sound, its card and its picture on other devices.

#[cfg(not(target_arch = "wasm32"))]
mod elsewhere;
mod glass;
mod maps;
mod units;

use std::any::Any;
use std::rc::Rc;

use avionics_screens::Fitting;
use sim_avionics_bay::InstalledAvionics;
use sim_glass::TouchPhase;
use sim_render::OverlayQuad;
use sim3x_panel::{CrewAction, GlassSize, Panel, PanelError, Shown, standard_margin_px};
use sim3x_speaker::Speaker;
use simulate_app::{
    AvionicsPanel, CockpitScreen, Finger, FingerPhase, PanelFrame, ScreenTouch, Unit,
};
use tracing::{error, info};

use crate::aboard::Aboard;
use crate::controls::MAIN_DISPLAY;
use crate::flight_deck::FlightDeck;
use glass::Glass;
use units::UnitScreens;
#[cfg(test)]
pub(crate) use {elsewhere::files, maps::charts};

/// Avionics that have been on this long were switched on well before the flight begins: the
/// crew has passed the start-up page.
const STARTED_LONG_AGO_S: f64 = 300.0;

/// The panel in the simulator's window.
pub(crate) struct DeckPanel {
    aboard: Rc<Aboard>,
    fitting: Fitting<Panel, PanelError>,
    glass: Glass,
    units: UnitScreens,
    speaker: Speaker,
    #[cfg(not(target_arch = "wasm32"))]
    elsewhere: elsewhere::Elsewhere,
}

impl DeckPanel {
    pub(crate) fn new(aboard: Rc<Aboard>) -> Self {
        Self {
            #[cfg(not(target_arch = "wasm32"))]
            elsewhere: elsewhere::Elsewhere::new(aboard.options.link),
            aboard,
            fitting: Fitting::default(),
            glass: Glass::default(),
            units: UnitScreens::default(),
            speaker: Speaker::new(),
        }
    }

    /// The panel, once it is built.
    pub(crate) fn panel(&self) -> Option<&Panel> {
        self.fitting.ready()
    }

    /// Where other devices reach it now.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn address(&self) -> Option<std::net::SocketAddr> {
        self.elsewhere.address()
    }

    /// How many units beside the display have maps now.
    #[cfg(test)]
    pub(crate) fn units_with_maps(&self) -> usize {
        self.units.with_maps()
    }

    /// Lets `hand` work the panel, and has `deck` do what it asks for.
    fn work(
        &mut self,
        deck: &mut FlightDeck,
        hand: impl FnOnce(&mut Panel, Shown<'_>) -> Vec<CrewAction>,
    ) {
        if let Some(panel) = self.fitting.ready_mut() {
            for action in hand(panel, (deck.suite(), deck.database())) {
                deck.work(action);
            }
        }
    }

    /// Plays what is new since the last frame. A paused flight holds no tone, and a flight
    /// taken back is heard again from there.
    fn sound(&mut self, number: u32, deck: &FlightDeck) {
        let volume = self.aboard.options.volume;
        if volume > 0.0 {
            self.speaker.hear(number, deck.suite(), volume);
        }
    }

    /// Goes on with the files on the card, and with the panel on other devices.
    #[cfg(not(target_arch = "wasm32"))]
    fn around_the_window(&mut self, deck: &mut FlightDeck) {
        // Every display has been shown since the last frame that this comes.
        if deck.suite().updates.restart {
            info!("the panel starts again with the databases that were installed");
            deck.start_again();
            // There may be charts among them.
            self.drop_maps();
        }
        let asked = self
            .aboard
            .with_storage(|storage| storage.step_blocking(deck.suite()));
        self.aboard.keep_units_blocking(deck.suite(), deck.units());
        if let Some(command) = asked.flatten() {
            // A card that is refused is told of on the panel.
            deck.ask(command);
        }
        self.elsewhere.step(deck, || self.aboard.directories());
    }
}

/// The panel of avionics that have been on for `uptime_s` seconds.
async fn switch_on(device: wgpu::Device, uptime_s: f64) -> Result<Panel, PanelError> {
    let mut panel = Panel::new(&device).await?;
    if uptime_s > STARTED_LONG_AGO_S {
        panel.pass_startup();
    }
    Ok(panel)
}

/// The avionics behind a trait of the simulator, which gives a panel those of its own maker
/// alone.
fn own(avionics: &mut dyn InstalledAvionics) -> Option<&mut FlightDeck> {
    let avionics: &mut dyn Any = avionics;
    avionics.downcast_mut()
}

impl AvionicsPanel for DeckPanel {
    fn attend(&mut self, unit: Option<Unit<'_>>) {
        let number = unit.as_ref().map(|unit| unit.number);
        let deck = unit.and_then(|unit| own(unit.avionics));
        let (Some(number), Some(deck)) = (number, deck) else {
            self.speaker.rest();
            self.fitting = Fitting::default();
            self.glass = Glass::default();
            self.units = UnitScreens::default();
            #[cfg(not(target_arch = "wasm32"))]
            self.elsewhere.leave();
            // The hands that held the yoke's buttons hold them no longer.
            self.aboard.leave_yoke();
            return;
        };
        self.sound(number, deck);
        // The simulator follows no finger on what it does not show.
        if self.glass.has_left_window() {
            self.work(deck, Panel::fingers_off);
        }
        self.work(deck, Panel::held);
        for (handle, how) in deck.take_hands() {
            self.work(deck, |panel, shown| panel.move_handle(handle, how, shown));
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.around_the_window(deck);
    }

    fn draw(&mut self, avionics: &dyn InstalledAvionics, frame: &PanelFrame<'_>) {
        let avionics: &dyn Any = avionics;
        let Some(deck) = avionics.downcast_ref::<FlightDeck>() else {
            return;
        };
        self.units.draw(deck, frame);
        let suite = deck.suite();
        let (device, uptime_s) = (frame.device.clone(), suite.sensed.uptime_s);
        if let Err(error) = self.fitting.ask(|| switch_on(device, uptime_s)) {
            error!(%error, "the panel cannot be drawn");
        }
        let Some(panel) = self.fitting.ready_mut() else {
            return;
        };
        if panel.wants_maps() {
            panel.use_maps(maps::for_the_panel(frame, deck.database()));
        }
        let window = frame.window_px;
        panel.stand_in(window, frame.margins_px(standard_margin_px(window)));
        self.glass.look(frame, panel);
        let gpu = (frame.device, frame.queue);
        panel.draw(gpu, (suite, deck.database()));
        self.glass.drawn(panel.is_flown_by(suite), deck.steps());
        #[cfg(not(target_arch = "wasm32"))]
        self.aboard
            .with_storage(|storage| storage.picture_blocking(panel, gpu));
    }

    fn quads(&self) -> Vec<OverlayQuad<'_>> {
        let panel = self.panel().filter(|_| self.glass.is_in_window());
        panel.map(Panel::quads).into_iter().flatten().collect()
    }

    fn cockpit_screens(&self) -> Vec<CockpitScreen<'_>> {
        let screen = self.panel().and_then(|panel| self.glass.screen(panel));
        screen.into_iter().chain(self.units.screens()).collect()
    }

    fn credits(&self) -> Vec<&str> {
        let panel = self.panel().filter(|_| self.glass.is_lit());
        let mut credits = panel.map(Panel::attribution).unwrap_or_default();
        for credit in self.units.credits() {
            if !credits.contains(&credit) {
                credits.push(credit);
            }
        }
        credits
    }

    fn touch(&mut self, avionics: &mut dyn InstalledAvionics, finger: Finger) -> bool {
        let (id, phase, at_px) = (finger_id(finger.id), phase(finger.phase), finger.at_px);
        let taken = self.glass.is_in_window()
            && self
                .panel()
                .is_some_and(|panel| panel.takes(id, phase, at_px));
        if let Some(deck) = own(avionics).filter(|_| taken) {
            self.work(deck, |panel, shown| panel.finger(id, phase, at_px, shown));
        }
        taken
    }

    fn touch_screen(
        &mut self,
        avionics: &mut dyn InstalledAvionics,
        touch: ScreenTouch<'_>,
    ) -> bool {
        let Some(deck) = own(avionics) else {
            return false;
        };
        let (id, phase) = (finger_id(touch.id), phase(touch.phase));
        if touch.screen != MAIN_DISPLAY {
            return self
                .units
                .touch(deck, touch.screen, (id, phase, touch.at_px));
        }
        let is_lit = self.glass.is_lit();
        if is_lit {
            self.work(deck, |panel, shown| {
                panel.finger_on_screen(id, phase, touch.at_px, shown)
            });
        }
        is_lit
    }

    fn turn(
        &mut self,
        avionics: &mut dyn InstalledAvionics,
        at_px: [f64; 2],
        notches: f64,
    ) -> bool {
        let there =
            self.glass.is_in_window() && self.panel().is_some_and(|panel| panel.covers(at_px));
        if let Some(deck) = own(avionics).filter(|_| there) {
            self.work(deck, |panel, shown| panel.scroll(at_px, notches, shown));
        }
        there
    }

    fn next_size(&mut self) {
        if let Some(panel) = self.fitting.ready_mut() {
            self.glass.next_size(panel);
            let (size, in_window) = (panel.size(), self.glass.is_in_window());
            info!(?size, in_window, "resized the panel");
        }
    }

    fn fills_window(&self) -> bool {
        let is_whole = |panel: &Panel| panel.size() == GlassSize::Whole;
        self.glass.is_in_window() && self.panel().is_some_and(is_whole)
    }

    fn drop_maps(&mut self) {
        self.units.drop_maps();
        if let Some(panel) = self.fitting.ready_mut() {
            panel.drop_maps();
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn shown_elsewhere(&self) -> bool {
        self.elsewhere.has_stations()
    }
}

const fn phase(of: FingerPhase) -> TouchPhase {
    match of {
        FingerPhase::Down => TouchPhase::Down,
        FingerPhase::Move => TouchPhase::Move,
        FingerPhase::Up => TouchPhase::Up,
        FingerPhase::Cancel => TouchPhase::Cancel,
    }
}

/// A finger's number on the panel, which has room for few at a time, whose low bits differ.
/// The mouse is no finger's.
fn finger_id(id: u64) -> u32 {
    if id == Finger::MOUSE {
        return u32::MAX;
    }
    (id & u64::from(u32::MAX >> 1)) as u32
}
