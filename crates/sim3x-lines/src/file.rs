//! Values in a file: written as what they are made of, and read through what makes them, so
//! that none stands behind its range.

#[cfg(test)]
mod tests;

use core::fmt;

use serde::de::{Error, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{Code, ComChannel, FlightId, NavChannel, Refused, Volume};

/// Says how `$name` is made of its `$raw` number, and which it is made of.
macro_rules! as_number {
    ($($name:ident: $raw:ty, $number:ident;)+) => {$(
        impl TryFrom<$raw> for $name {
            type Error = Refused;

            fn try_from(number: $raw) -> Result<Self, Refused> {
                Self::new(number)
            }
        }

        impl From<$name> for $raw {
            fn from(value: $name) -> Self {
                value.$number()
            }
        }
    )+};
}

as_number!(
    Code: u16, get;
    ComChannel: u32, khz;
    NavChannel: u32, khz;
    Volume: f32, get;
);

impl Serialize for FlightId {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for FlightId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        read_text(deserializer, Self::new)
    }
}

/// Reads a text from a file, and gives what `make` makes of it.
///
/// # Errors
///
/// Returns what `make` has against the text, or that there is none.
pub fn read_text<'de, D: Deserializer<'de>, T>(
    deserializer: D,
    make: fn(&str) -> Result<T, Refused>,
) -> Result<T, D::Error> {
    deserializer.deserialize_str(Made(make))
}

/// Takes a text as it comes, whoever owns it.
struct Made<T>(fn(&str) -> Result<T, Refused>);

impl<T> Visitor<'_> for Made<T> {
    type Value = T;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a text")
    }

    fn visit_str<E: Error>(self, text: &str) -> Result<T, E> {
        (self.0)(text).map_err(E::custom)
    }
}
