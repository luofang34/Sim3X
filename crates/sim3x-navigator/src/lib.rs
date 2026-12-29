//! The navigator beside the display, as a unit of its own.
//!
//! [`Navigator`] is the whole unit in one value: a copy goes on as the original does. Its owner
//! tells it with [`Navigator::step`] what reaches it and how much time has gone by, and works
//! its keys and its picture with [`Navigator::act`]. It has no other source: it reads no clock,
//! and what nobody tells it is missing and never zero.
//!
//! What stands on its screen is [`Navigator::screen`], as fields and not as a picture. Its other
//! methods are what it gives to the lines, and what it asks of its databases and of the plan.
//!
//! Identifiers such as `NPW-001`, and sections, are those of 190-01004-03 Rev. P. "Assumed" marks
//! what no document that was searched settles. Product names come from its [`Setup`].
#![no_std]

mod action;
mod adjust;
mod channels;
mod choices;
mod clock;
mod database;
mod day;
mod dial;
mod elapsed;
mod field;
mod find;
mod frequency;
mod front;
mod fuel;
mod home;
mod inputs;
mod keyboard;
mod keys;
mod light;
mod memory;
mod message;
mod name;
mod navigator;
mod number;
mod output;
mod pages;
mod place;
mod plan;
mod position;
mod radios;
mod receiver;
mod satellites;
mod scroll;
mod settings;
mod setup;
mod speech;
mod stations;
mod system;
mod text;
mod times;
mod tuner;
mod units;
mod view;
mod work;

#[cfg(test)]
mod tests;

pub use action::{Action, FindKey, Key, Knob, Touch};
pub use clock::{Clock, TimeFormat};
pub use database::{Card, DATABASES, Database, DatabaseKind, Databases};
pub use day::Day;
pub use dial::FrequencyEntry;
pub use field::{Field, FieldData, FieldFunction, FieldPage, FieldPlace, FieldTab, FieldValue};
pub use frequency::{Frequency, Side, Written};
pub use front::{Edge, Part, SCREEN};
pub use fuel::{Fuel, FuelDensity, FuelField, FuelUnit};
pub use home::HomeKey;
pub use inputs::{ComFaults, Faults, InnerCardFault, Inputs, ReceiverFaults};
pub use keyboard::KeySet;
pub use memory::Memory;
pub use message::{Message, Named};
pub use name::{NAME_PLACES, NameEntry};
pub use navigator::Navigator;
pub use number::NumberEntry;
pub use output::{CourseOutput, ToFrom};
pub use place::WrittenAngle;
pub use plan::*;
pub use position::{Loss, Navigation, Satellites};
pub use radios::{Kept, Lists, OWN, OwnFrequency, RECENT, Radios};
pub use receiver::NavSound;
pub use satellites::{BarInk, Provider, Quality, SATELLITES, Satellite, Solution, Tracking};
pub use scroll::ScrollKeys;
pub use settings::{
    Airspace, Alerts, CourseScale, Keyboard, NearestAirports, Settings, Surface, SurfaceLimit,
};
pub use setup::{CONNECTED, Product, Setup};
pub use sim3x_tuning::Pair;
pub use speech::{ComSound, Heard, Transmission};
pub use stations::{Answer, ENTRIES, Entry, Filter, Found, Offer, Query};
pub use system::{Amount, Setting, SubKey, Switch, SystemKey, SystemPage};
pub use text::Text;
pub use units::{
    AltitudeUnit, DistanceUnit, NavAngle, PositionFormat, PressureUnit, TemperatureUnit, Units,
};
pub use view::*;
