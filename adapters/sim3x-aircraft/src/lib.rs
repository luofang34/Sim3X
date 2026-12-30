//! The Sim3X flight deck installed in a simulated aircraft.
//!
//! [`Installation`] is the avionics with the units they are wired to: the air data and
//! attitude computer, the standby instrument, the engine monitor's probes, the radio
//! receivers, the satellite receiver and the data-link weather. It reads what the
//! aircraft's sensors give, never the simulation's truth but how the standby instrument is
//! moved and the world around the antennas, of which it shows what its receivers make. Its
//! units fail when
//! [`failures`](Installation::failures) says so. [`servo_demand`] and [`servos_told`] couple its
//! autopilot to the aircraft's servos, which fly the attitude the flight director asks for
//! while the pilot keeps the throttle and the rudder. [`LightWiring`] says which of its units follow
//! a dimmer of the cockpit's lights.

mod alignment;
mod cabin;
mod data_link;
mod demand;
mod engine;
mod failing;
mod installation;
mod lights;
mod measured;
mod radio;
mod reference;
mod satellites;
mod standby;
#[cfg(test)]
mod tests;
mod transponder;
mod voice;

pub use demand::{servo_demand, servos_told};
pub use installation::{Installation, Readings};
pub use lights::{LightLine, LightWiring, LineSetup, OnLine};
pub use voice::Cockpit;
