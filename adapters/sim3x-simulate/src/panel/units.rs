//! The screens of the units beside the display, which the crew sees in the drawn cockpit alone.

use avionics_screens::{CockpitDisplay, Fitting};
use sim_glass::{Faces, GlassError, TouchPhase, UnitFrame};
use sim_glass_screen::Offer;
use sim3x_avionics::suite::settings::DisplaySetup;
use sim3x_navigator::Action;
use sim3x_stack::Stack;
use sim3x_unit_faces::{NavigatorFingers, UnitFaces};
use simulate_app::{CockpitScreen, PanelFrame};
use tracing::{debug, error};

use crate::controls::{NAVIGATOR, SECOND_RADIO, STANDBY_DISPLAY, TRANSPONDER};
use crate::flight_deck::FlightDeck;

/// What stands on the screen of a unit: nothing in an aircraft that has no such unit.
type Shows = fn(&mut UnitFaces, &Stack) -> Result<Option<UnitFrame>, GlassError>;

/// Those that Sim3X has a picture for, by what aircraft call their screens.
const SHOWN: [(&str, Shows); 4] = [
    (NAVIGATOR, |faces, stack| {
        let navigator = stack.navigator();
        navigator.map_or(Ok(None), |it| faces.of_navigator(it))
    }),
    (SECOND_RADIO, |faces, stack| {
        let radio = stack.second_radio();
        radio.map_or(Ok(None), |it| faces.of_second_radio(it))
    }),
    (TRANSPONDER, |faces, stack| {
        let transponder = stack.transponder();
        transponder.map_or(Ok(None), |it| faces.of_transponder(it))
    }),
    (STANDBY_DISPLAY, |faces, stack| {
        let standby = stack.standby();
        standby.map_or(Ok(None), |it| faces.of_standby(it))
    }),
];

/// The screen of one unit.
struct UnitScreen {
    display: CockpitDisplay,
    shows: Shows,
    /// Its last picture could not be drawn, which the log has been told.
    is_faulty: bool,
}

/// The screens.
pub(super) struct UnitScreens {
    faces: Fitting<UnitFaces, GlassError>,
    screens: [UnitScreen; SHOWN.len()],
    on_navigator: NavigatorFingers,
}

impl Default for UnitScreens {
    fn default() -> Self {
        Self {
            faces: Fitting::default(),
            screens: SHOWN.map(|(name, shows)| UnitScreen {
                display: CockpitDisplay::new(name),
                shows,
                is_faulty: false,
            }),
            on_navigator: NavigatorFingers::default(),
        }
    }
}

impl UnitScreens {
    /// Has on each screen of this `frame` what its unit in the `deck` shows now.
    pub(super) fn draw(&mut self, deck: &FlightDeck, frame: &PanelFrame<'_>) {
        let making = || async { Faces::load().map(UnitFaces::new) };
        if let Err(error) = self.faces.ask(making) {
            error!(%error, "the screens beside the display stay dark");
        }
        let Some(faces) = self.faces.ready_mut() else {
            return;
        };
        let gpu = (frame.device, frame.queue);
        let places = frame.cockpit_screens();
        let cockpit_lux = deck.suite().sensed.cockpit_lux;
        for screen in &mut self.screens {
            let offer = screen.shown(faces, deck.units()).map(|frame| Offer {
                frame: UnitFrame {
                    brightness: DisplaySetup::seen(frame.brightness, cockpit_lux),
                    ..frame
                },
                // The crew flies by the display.
                is_flown_by: false,
                steps: deck.steps(),
            });
            screen.display.show(gpu, &places, offer, &[]);
        }
    }

    /// Whether finger `id` is on a screen that takes it, the one the aircraft calls `screen`: what
    /// it does there is done on the unit in the `deck`. A screen that is dark takes none, and has
    /// forgotten those that were on it.
    pub(super) fn touch(
        &mut self,
        deck: &mut FlightDeck,
        screen: &str,
        (id, phase, at_px): (u32, TouchPhase, [f64; 2]),
    ) -> bool {
        if screen != NAVIGATOR {
            return false;
        }
        let unit = deck.units_mut().navigator_mut();
        let shown = unit.and_then(|unit| unit.screen().map(|screen| (unit, screen)));
        let Some((unit, screen)) = shown else {
            self.on_navigator = NavigatorFingers::default();
            return false;
        };
        let at = at_px.map(|part| part as f32);
        if let Some(touch) = self.on_navigator.touch(&screen, id, phase, at)
            && let Err(refused) = unit.act(Action::Touch(touch))
        {
            debug!(?touch, ?refused, "a touch on the navigator did nothing");
        }
        true
    }

    /// Those that are lit.
    pub(super) fn screens(&self) -> impl Iterator<Item = CockpitScreen<'_>> {
        self.screens.iter().filter_map(|it| it.display.screen())
    }
}

impl UnitScreen {
    /// What its unit in `stack` shows now.
    fn shown(&mut self, faces: &mut UnitFaces, stack: &Stack) -> Option<UnitFrame> {
        let shown = (self.shows)(faces, stack);
        let was_faulty = std::mem::replace(&mut self.is_faulty, shown.is_err());
        shown.unwrap_or_else(|error| {
            if !was_faulty {
                error!(%error, "a screen beside the display cannot be drawn");
            }
            None
        })
    }
}
