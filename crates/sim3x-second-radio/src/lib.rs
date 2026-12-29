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
mod choices;
mod course;
mod editor;
mod elapsed;
mod find;
mod function;
mod inputs;
mod keys;
mod light;
mod lines;
mod lookup;
mod memory;
mod messages;
mod navigation;
mod owned;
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
mod timer;
mod times;
mod tuning;
mod view;
mod work;

#[cfg(test)]
mod tests;

pub use action::{Action, Key};
pub use areas::{Area, FRONT_IN, Layout, SCREEN, SCREEN_DIAGONAL_IN};
pub use choices::{Choices, Distance, DistanceUnit, LightOffset, Shortcut};
pub use course::{Course, SCALE_DEG};
pub use editor::{Field, Removal};
pub use find::{Answer, ENTRIES, Entry, Frequency, Nearest, Offer, Query, REACH_NM, Way};
pub use inputs::{Edition, Inputs, KnownStation};
pub use lines::{Line, Sheet};
pub use lookup::{Labels, LookUp};
pub use memory::{ComMemory, Function, Memory, NavMemory, VorInfo};
pub use messages::{MESSAGES, Message};
pub use navigation::{NavSound, is_range};
pub use owned::{NAME_SIGNS, OWNED, Own, Owned};
pub use place::{Band, Focus, MenuItem, Page, Tab};
pub use radio::SecondRadio;
pub use recent::{Named, RECENT, Recents};
pub use search::IDENT_SIGNS;
pub use settings::{ComItem, ComSettings, Percent, SidetoneBase, SidetoneOffset, Spacing};
pub use setup::Setup;
pub use sim3x_tuning::Pair;
pub use speech::{ComSound, Heard, Squelch, Transmission};
pub use text::{LABEL, Text, label};
pub use timer::{Count, Countdown, Part, Reading};
pub use tuning::Tuning;
pub use view::{
    Bar, Bearing, Beyond, ComSettingsView, ComView, CourseView, EditorView, Fact, Head, IdentSign,
    Ink, LINES, Lit, Look, Lower, MenuView, NavView, PageView, Pointer, SearchView, SheetView,
    Shown, Side, SoftKey, Standby, StartPicture, TimerView, Turn, View, VolumeView, Words,
};
