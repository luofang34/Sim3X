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
//! while the pilot keeps the throttle and the rudder.

mod air_data;
mod alignment;
mod cabin;
mod data_link;
mod daylight;
mod demand;
mod engine;
mod failing;
mod horizon;
mod installation;
mod radio;
mod satellites;
mod standby;
#[cfg(test)]
mod tests;
mod transponder;
mod voice;

pub use demand::{servo_demand, servos_told};
pub use installation::{Installation, Readings};
pub use standby::StandbyReadings;
pub use voice::Cockpit;
