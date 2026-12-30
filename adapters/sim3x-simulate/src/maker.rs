//! Which aeroplanes have the flight deck, and how it comes on in them.

use std::rc::Rc;

use sim_avionics_bay::{AvionicsMaker, InstalledAvionics, PanelControl, PanelLamp, PowerOn, Tail};
use sim3x_aircraft::LightWiring;
use sim3x_avionics::aircraft::{Aircraft, c172s, n642sp};
use sim3x_stack::{Fitting, aircraft};
use simulate_app::Equipment;

use crate::aboard::Aboard;
use crate::flight_deck::FlightDeck;
use crate::panel::DeckPanel;
use crate::{FAULT_OPTION, Options, controls};

/// An aeroplane with the flight deck.
struct Equipped {
    /// Its package and its livery.
    tail: (&'static str, &'static str),
    /// How the flight deck is set up in it.
    installed: fn() -> Aircraft,
    /// The units it has beside the display.
    beside: fn() -> Fitting,
    /// Which of its units are wired to a dimmer of its lights.
    lights: LightWiring,
}

const EQUIPPED: [Equipped; 1] = [Equipped {
    tail: ("c172s", "n642sp"),
    installed: n642sp,
    beside: aircraft::n642sp,
    // It has two dimmers. Which of its units are wired to one, and to which, is not known.
    lights: LightWiring::NONE,
}];

/// What `tail` has of the flight deck, if it is aboard there.
fn equipped(tail: &Tail<'_>) -> Option<&'static Equipped> {
    let here = (tail.aircraft, tail.livery);
    EQUIPPED.iter().find(|equipped| equipped.tail == here)
}

/// The units that `tail` has beside the display.
fn beside_in(tail: &Tail<'_>) -> Fitting {
    let equipped = equipped(tail);
    equipped.map_or_else(Fitting::default, |equipped| (equipped.beside)())
}

/// How the flight deck is set up in `tail`, if it is aboard there.
fn set_up_in(tail: &Tail<'_>) -> Option<Aircraft> {
    let equipped = equipped(tail)?;
    Some(Aircraft {
        registration: tail.registration.into(),
        ..(equipped.installed)()
    })
}

/// Adds the flight deck to `equipment`, for the aeroplanes that have it, with what
/// `options` let it have.
#[must_use]
pub fn install(equipment: Equipment, options: Options) -> Equipment {
    let aboard = Rc::new(Aboard::with(options));
    let panel = DeckPanel::new(Rc::clone(&aboard));
    equipment
        .with(Rc::new(Maker(aboard)), Box::new(panel))
        .with_own_option(FAULT_OPTION)
}

struct Maker(Rc<Aboard>);

impl AvionicsMaker for Maker {
    /// The hangar tells by it which aeroplanes have the flight deck.
    fn name(&self) -> Option<&str> {
        Some("Sim3X")
    }

    fn fits(&self, tail: &Tail<'_>) -> bool {
        set_up_in(tail).is_some()
    }

    /// An aircraft has them built in or it has not: its model knows.
    fn controls(&self, tail: &Tail<'_>) -> Vec<PanelControl> {
        controls::named(&beside_in(tail))
    }

    fn lamps(&self, _tail: &Tail<'_>) -> Vec<PanelLamp> {
        controls::lamps::named()
    }

    fn switch_on(&self, tail: &Tail<'_>, power: PowerOn) -> Box<dyn InstalledAvionics> {
        let database = self.0.database(&power.ground);
        let aircraft = set_up_in(tail).unwrap_or_else(|| c172s(tail.registration));
        let suite = self.0.wake(aircraft);
        let aboard = Rc::clone(&self.0);
        let lights = equipped(tail).map_or(LightWiring::NONE, |equipped| equipped.lights);
        let fitted = (suite, beside_in(tail), lights);
        Box::new(FlightDeck::on(aboard, fitted, database, power))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hangar_can_name_the_flight_deck() {
        let maker = Maker(Rc::new(Aboard::with(Options::default())));
        assert_eq!(maker.name(), Some("Sim3X"));
    }

    #[test]
    fn a_tail_has_the_flight_deck_as_it_is_set_up_in_it() {
        let maker = Maker(Rc::new(Aboard::with(Options::default())));
        let tail = |livery| Tail {
            aircraft: "c172s",
            livery,
            registration: "N642SP",
        };
        assert!(maker.fits(&tail("n642sp")));
        assert_eq!(set_up_in(&tail("n642sp")), Some(n642sp()));
        assert!(!maker.fits(&tail("another")));
        assert_eq!(set_up_in(&tail("another")), None);
        assert_eq!(beside_in(&tail("n642sp")), aircraft::n642sp());
        assert_eq!(beside_in(&tail("another")), Fitting::default());
    }
}
