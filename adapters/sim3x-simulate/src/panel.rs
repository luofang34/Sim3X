//! The panel of the flight deck in the simulator's window, and what else a frame has to do
//! for it: its sound, its card and its picture on other devices.

#[cfg(not(target_arch = "wasm32"))]
mod elsewhere;
mod fitting;
mod maps;

use std::any::Any;
use std::rc::Rc;

use sim_avionics_bay::InstalledAvionics;
use sim_glass::TouchPhase;
use sim_render::OverlayQuad;
use sim3x_avionics::sensed::Yoke;
use sim3x_panel::{CrewAction, GlassSize, Panel, Shown, standard_margin_px};
use sim3x_speaker::Speaker;
use simulate_app::{AvionicsPanel, Finger, FingerPhase, PanelFrame, Unit};
use tracing::info;

use crate::aboard::Aboard;
use crate::flight_deck::FlightDeck;
use fitting::Fitting;

/// The panel in the simulator's window.
pub(crate) struct DeckPanel {
    aboard: Rc<Aboard>,
    fitting: Fitting,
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
            speaker: Speaker::new(),
        }
    }

    /// The panel, once it is built.
    pub(crate) fn panel(&self) -> Option<&Panel> {
        self.fitting.panel()
    }

    /// Where other devices reach it now.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn address(&self) -> Option<std::net::SocketAddr> {
        self.elsewhere.address()
    }

    /// Lets `hand` work the panel, and has `deck` do what it asks for.
    fn work(
        &mut self,
        deck: &mut FlightDeck,
        hand: impl FnOnce(&mut Panel, Shown<'_>) -> Vec<CrewAction>,
    ) {
        if let Some(panel) = self.fitting.panel_mut() {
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
        if let Some(command) = asked.flatten() {
            // A card that is refused is told of on the panel.
            deck.command(command).ok();
        }
        self.elsewhere.step(deck, || self.aboard.directories());
    }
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
            self.fitting = Fitting::None;
            #[cfg(not(target_arch = "wasm32"))]
            self.elsewhere.leave();
            // The hands that held the yoke's buttons hold them no longer.
            self.aboard.yoke.set(Yoke::default());
            return;
        };
        self.sound(number, deck);
        self.work(deck, Panel::held);
        #[cfg(not(target_arch = "wasm32"))]
        self.around_the_window(deck);
    }

    fn draw(&mut self, avionics: &dyn InstalledAvionics, frame: &PanelFrame<'_>) {
        let avionics: &dyn Any = avionics;
        let Some(deck) = avionics.downcast_ref::<FlightDeck>() else {
            return;
        };
        let suite = deck.suite();
        self.fitting.ask(frame.device, suite.sensed.uptime_s);
        let Some(panel) = self.fitting.panel_mut() else {
            return;
        };
        if panel.wants_maps() {
            panel.use_maps(maps::for_the_panel(frame, &self.aboard));
        }
        let window = frame.window_px;
        panel.stand_in(window, frame.margins_px(standard_margin_px(window)));
        let gpu = (frame.device, frame.queue);
        panel.draw(gpu, (suite, deck.database()));
        #[cfg(not(target_arch = "wasm32"))]
        self.aboard
            .with_storage(|storage| storage.picture_blocking(panel, gpu));
    }

    fn quads(&self) -> Vec<OverlayQuad<'_>> {
        self.panel()
            .map(Panel::quads)
            .into_iter()
            .flatten()
            .collect()
    }

    fn touch(&mut self, avionics: &mut dyn InstalledAvionics, finger: Finger) -> bool {
        let phase = match finger.phase {
            FingerPhase::Down => TouchPhase::Down,
            FingerPhase::Move => TouchPhase::Move,
            FingerPhase::Up => TouchPhase::Up,
            FingerPhase::Cancel => TouchPhase::Cancel,
        };
        let (id, at_px) = (finger_id(finger.id), finger.at_px);
        let taken = self
            .panel()
            .is_some_and(|panel| panel.takes(id, phase, at_px));
        if let Some(deck) = own(avionics).filter(|_| taken) {
            self.work(deck, |panel, shown| panel.finger(id, phase, at_px, shown));
        }
        taken
    }

    fn turn(
        &mut self,
        avionics: &mut dyn InstalledAvionics,
        at_px: [f64; 2],
        notches: f64,
    ) -> bool {
        let there = self.panel().is_some_and(|panel| panel.covers(at_px));
        if let Some(deck) = own(avionics).filter(|_| there) {
            self.work(deck, |panel, shown| panel.scroll(at_px, notches, shown));
        }
        there
    }

    fn next_size(&mut self) {
        if let Some(panel) = self.fitting.panel_mut() {
            let size = panel.next_size();
            info!(?size, "resized the panel");
        }
    }

    fn fills_window(&self) -> bool {
        self.panel()
            .is_some_and(|panel| panel.size() == GlassSize::Whole)
    }

    fn drop_maps(&mut self) {
        if let Some(panel) = self.fitting.panel_mut() {
            panel.drop_maps();
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn shown_elsewhere(&self) -> bool {
        self.elsewhere.has_stations()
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
