//! What is left of a memory that cannot be read as a whole: every part that can be read by
//! itself.

use std::fmt;

use serde::Deserializer as _;
use serde::de::{DeserializeOwned, MapAccess, Visitor};
use serde_json::{Map, Value};

/// Parts of the memory by their names.
type Parts = Map<String, Value>;

/// The memory that `text` still has.
pub(super) fn what_is_left<T: DeserializeOwned + Default>(text: &[u8]) -> T {
    let mut parts = Parts::new();
    // Why the text ends or breaks off is known: it could not be read as a whole. What stands
    // before that place is as good as ever.
    serde_json::Deserializer::from_slice(text)
        .deserialize_map(Whole(&mut parts))
        .ok();
    let sound = parts.into_iter().filter_map(|(name, part)| {
        let part = legible::<T>(&name, part)?;
        Some((name, part))
    });
    serde_json::from_value(Value::Object(sound.collect())).unwrap_or_default()
}

/// `part`, or as much of it as can be read; none if nothing can.
fn legible<T: DeserializeOwned>(name: &str, part: Value) -> Option<Value> {
    if can_be_read::<T>(name, &part) {
        return Some(part);
    }
    let Value::Object(pieces) = part else {
        return None;
    };
    let sound = pieces.into_iter().filter(|(piece, value)| {
        let alone = Parts::from_iter([(piece.clone(), value.clone())]);
        can_be_read::<T>(name, &Value::Object(alone))
    });
    let rest = Value::Object(sound.collect());
    can_be_read::<T>(name, &rest).then_some(rest)
}

/// Whether a memory with nothing in it but the `part` of this `name` can be read.
fn can_be_read<T: DeserializeOwned>(name: &str, part: &Value) -> bool {
    let alone = Parts::from_iter([(name.to_owned(), part.clone())]);
    serde_json::from_value::<T>(Value::Object(alone)).is_ok()
}

/// Gathers what is whole of a text that may end anywhere.
struct Whole<'a>(&'a mut Parts);

impl<'de> Visitor<'de> for Whole<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the parts of a memory")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        while let Some((name, part)) = map.next_entry()? {
            self.0.insert(name, part);
        }
        Ok(())
    }
}
