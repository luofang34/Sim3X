//! Sim3X in an aircraft of Simulate.
//!
//! [`install`] adds the flight deck to the simulator's [`Equipment`]: a maker, which the
//! livery of the aeroplane chooses, and the panel of its avionics. The avionics step on the
//! flight's clock and go back with it when the flight is taken back. What they share with
//! whoever holds them does not: the buttons held on the yoke, the navigation data, the
//! memory that outlives the power and the card in the panel's slot.
//!
//! Its [`Options`] say what a program lets it have of the computer; a program's own come
//! from its command line and its environment. By default it has nothing, and a flight
//! repeats.
//!
//! [`Equipment`]: simulate_app::Equipment

mod aboard;
mod controls;
mod flight_deck;
mod maker;
mod options;
mod panel;
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod tests;

pub use flight_deck::FlightDeck;
pub use maker::install;
#[cfg(not(target_arch = "wasm32"))]
pub use options::OptionsError;
pub use options::{FAULT_OPTION, Keeps, Options};
