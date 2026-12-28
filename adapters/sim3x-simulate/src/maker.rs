//! Which aeroplanes have the flight deck, and how it comes on in them.

use std::rc::Rc;

use sim_avionics_bay::{AvionicsMaker, InstalledAvionics, PanelControl, PowerOn, Tail};
use sim3x_avionics::aircraft::c172s;
use simulate_app::Equipment;

use crate::aboard::Aboard;
use crate::flight_deck::FlightDeck;
use crate::panel::DeckPanel;
use crate::{FAULT_OPTION, Options, controls};

/// The aeroplanes with the flight deck, each by its package and its livery.
const TAILS: [(&str, &str); 1] = [("c172s", "n642sp")];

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
        TAILS.contains(&(tail.aircraft, tail.livery))
    }

    /// An aircraft has them built in or it has not: its model knows.
    fn controls(&self, _tail: &Tail<'_>) -> Vec<PanelControl> {
        controls::named()
    }

    fn switch_on(&self, tail: &Tail<'_>, power: PowerOn) -> Box<dyn InstalledAvionics> {
        let database = self.0.database(&power.ground);
        let suite = self.0.wake(c172s(tail.registration));
        let aboard = Rc::clone(&self.0);
        Box::new(FlightDeck::on(aboard, suite, database, power))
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
}
