//! The second radio beside the display: one receiver and transmitter for speech, one receiver
//! for navigation, a small screen, five keys and two knobs.
//!
//! [`SecondRadio`] is the whole unit as one plain value. [`SecondRadio::step`] tells it what
//! reaches it and how much time has gone by, [`SecondRadio::act`] works a key, a knob or a
//! request from the line. What it says on its line is [`SecondRadio::state`], and what stands
//! on its screen is [`SecondRadio::view`], as fields with their words and colours and not as a
//! drawing. A copy goes on as the original does.
//!
//! It reads no clock and nothing but its inputs. What does not reach it is missing on its
//! screen and never zero, since a radial of zero and a needle in the middle are good values.
//!
//! It does what 190-02766-02 Rev. C describes of the model with a navigation receiver. The ids
//! such as RKN-002 name rows of the table of requirements made from it. What that guide does
//! not say is marked as assumed where it stands.
#![no_std]

mod action;
mod areas;
mod elapsed;
mod find;
mod inputs;
mod keys;
mod memory;
mod navigation;
mod place;
mod power;
mod radio;
mod recent;
mod search;
mod session;
mod settings;
mod setup;
mod speech;
mod text;
mod times;
mod tuning;
mod view;
mod work;

#[cfg(test)]
mod tests;

pub use action::{Action, Key};
pub use areas::{Area, FRONT_IN, Layout, SCREEN, SCREEN_DIAGONAL_IN};
pub use find::{Answer, ENTRIES, Entry, Frequency, Nearest, Offer, Query, REACH_NM, Way};
pub use inputs::{Inputs, KnownStation};
pub use memory::{ComMemory, Function, Memory, NavMemory, VorInfo};
pub use navigation::{NavSound, is_range};
pub use place::{Band, Focus, MenuItem, Page, Tab};
pub use radio::SecondRadio;
pub use recent::{Named, RECENT, Recents};
pub use search::IDENT_SIGNS;
pub use settings::{ComItem, ComSettings, Percent, SidetoneBase, SidetoneOffset, Spacing};
pub use setup::Setup;
pub use sim3x_tuning::Pair;
pub use speech::{ComSound, Heard, Message, Squelch, Transmission};
pub use text::{LABEL, Text};
pub use tuning::Tuning;
pub use view::{
    Bar, Bearing, ComSettingsView, ComView, Head, IdentSign, Ink, Lit, Look, Lower, MenuView,
    NavView, PageView, SearchView, Shown, Side, SoftKey, Standby, StartPicture, Turn, View,
    VolumeView, Words,
};
