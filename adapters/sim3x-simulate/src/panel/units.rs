//! The screens of the units beside the display, which the crew sees in the drawn cockpit alone.

mod ground;

use avionics_screens::{CockpitDisplay, Fitting};
use sim_glass::{Faces, GlassError, TouchPhase, UnitFrame};
use sim_glass_maps::GlassMaps;
use sim_glass_screen::Offer;
use sim3x_avionics::navdata::NavPoint;
use sim3x_avionics::suite::light;
use sim3x_navigator::Action;
use sim3x_unit_faces::{NavigatorFingers, OnMap, UnitFaces};
use simulate_app::{CockpitScreen, PanelFrame};
use tracing::{debug, error};

use crate::controls::{NAVIGATOR, SECOND_RADIO, STANDBY_DISPLAY, TRANSPONDER};
use crate::flight_deck::FlightDeck;
use crate::panel::maps;
use ground::Ground;

/// What a unit is asked for its screen: the deck that it is in, and whether the ground beneath its
/// map cannot be drawn.
type Asked<'a> = (&'a FlightDeck, bool);
/// What stands on the screen of a unit: nothing in an aircraft that has no such unit.
type Shows = fn(&mut UnitFaces, Asked<'_>) -> Result<Option<UnitFrame>, GlassError>;

/// Those that Sim3X has a picture for, by what aircraft call their screens.
const SHOWN: [(&str, Shows); 4] = [
    (NAVIGATOR, navigator),
    (SECOND_RADIO, |faces, (deck, _)| {
        let radio = deck.units().second_radio();
        radio.map_or(Ok(None), |it| faces.of_second_radio(it))
    }),
    (TRANSPONDER, |faces, (deck, _)| {
        let transponder = deck.units().transponder();
        transponder.map_or(Ok(None), |it| faces.of_transponder(it))
    }),
    (STANDBY_DISPLAY, |faces, (deck, _)| {
        let standby = deck.units().standby();
        standby.map_or(Ok(None), |it| faces.of_standby(it))
    }),
];

/// The screen of the navigator. On its map lies the plan that it flies, which the suite and its
/// database know as they do for the display.
fn navigator(
    faces: &mut UnitFaces,
    (deck, is_lost): Asked<'_>,
) -> Result<Option<UnitFrame>, GlassError> {
    let Some(navigator) = deck.units().navigator() else {
        return Ok(None);
    };
    let suite = deck.suite();
    let flown = &suite.fms.navigator.flown;
    let lines = navigator.shows_map().then(|| suite.lines_along(flown));
    let known = |point: &NavPoint| sim3x_flight_chart::known(deck.database(), point);
    let on_map = lines.as_ref().map(|lines| OnMap {
        legs: sim3x_flight_chart::legs(lines),
        points: sim3x_flight_chart::points(flown).collect(),
        known: &known,
        is_lost,
    });
    faces.of_navigator(navigator, &on_map.unwrap_or_default())
}

/// The screen of one unit.
struct UnitScreen {
    display: CockpitDisplay,
    name: &'static str,
    shows: Shows,
    ground: Ground,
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
                name,
                shows,
                ground: Ground::default(),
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
            let place = places.iter().find(|place| place.name == screen.name);
            let shown = screen.shown(faces, deck).filter(|_| place.is_some());
            let wide_px = place.map_or(0, |place| place.size_px[0]);
            let engine = || maps::for_a_unit(frame);
            screen.ground.draw(shown.as_ref(), wide_px, engine);
            let maps = screen.ground.maps().map(GlassMaps::pictures);
            let offer = shown.map(|frame| Offer {
                frame: UnitFrame {
                    brightness: light::seen(frame.brightness, cockpit_lux),
                    ..frame
                },
                // The crew flies by the display.
                is_flown_by: false,
                steps: deck.steps(),
            });
            let maps = maps.as_deref().unwrap_or_default();
            screen.display.show(gpu, &places, offer, maps);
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

    /// Lets go of the maps on them. Those that are shown get others in the next frame.
    pub(super) fn drop_maps(&mut self) {
        for screen in &mut self.screens {
            screen.ground = Ground::default();
        }
    }

    /// How many of the units have maps now.
    #[cfg(test)]
    pub(super) fn with_maps(&self) -> usize {
        let maps = self.screens.iter().filter_map(|it| it.ground.maps());
        maps.count()
    }

    /// Credits of the maps shown.
    pub(super) fn credits(&self) -> impl Iterator<Item = &'static str> {
        let maps = self.screens.iter().filter_map(|it| it.ground.maps());
        maps.flat_map(GlassMaps::attribution)
    }

    /// Those that are lit.
    pub(super) fn screens(&self) -> impl Iterator<Item = CockpitScreen<'_>> {
        self.screens.iter().filter_map(|it| it.display.screen())
    }
}

impl UnitScreen {
    /// What its unit in the `deck` shows now.
    fn shown(&mut self, faces: &mut UnitFaces, deck: &FlightDeck) -> Option<UnitFrame> {
        let shown = (self.shows)(faces, (deck, self.ground.is_lost()));
        let was_faulty = std::mem::replace(&mut self.is_faulty, shown.is_err());
        shown.unwrap_or_else(|error| {
            if !was_faulty {
                error!(%error, "a screen beside the display cannot be drawn");
            }
            None
        })
    }
}
