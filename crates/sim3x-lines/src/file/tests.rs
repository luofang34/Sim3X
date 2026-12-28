use serde::de::IntoDeserializer;
use serde::de::value::{Error as Fault, F32Deserializer, StrDeserializer, U32Deserializer};

use super::*;

type Read<T> = Result<T, Fault>;

fn channel<'de, T: Deserialize<'de>>(khz: u32) -> Read<T> {
    let number: U32Deserializer<Fault> = khz.into_deserializer();
    T::deserialize(number)
}

#[test]
fn a_number_in_a_file_is_refused_where_there_is_no_such_value() {
    assert_eq!(channel(118_105), Ok(ComChannel::new(118_105).unwrap()));
    assert_eq!(channel(117_950), Ok(NavChannel::new(117_950).unwrap()));
    assert_eq!(channel(0o7777), Ok(Code::new(0o7777).unwrap()));
    for khz in [0, 118_120, 137_000] {
        assert!(channel::<ComChannel>(khz).is_err(), "{khz}");
    }
    for khz in [0, 110_325, 118_000] {
        assert!(channel::<NavChannel>(khz).is_err(), "{khz}");
    }
    for number in [0o10000, 1 << 16] {
        assert!(channel::<Code>(number).is_err(), "{number}");
    }
}

#[test]
fn a_volume_in_a_file_ends_where_its_control_does() {
    let volume = |share: f32| {
        let number: F32Deserializer<Fault> = share.into_deserializer();
        Volume::deserialize(number).map(Volume::get)
    };
    assert_eq!(volume(0.35), Ok(0.35));
    assert_eq!(volume(7.0), Ok(1.0));
    assert!(volume(f32::NAN).is_err());
}

#[test]
fn a_name_in_a_file_has_only_the_signs_a_name_can_have() {
    let id = |text: &'static str| {
        let text: StrDeserializer<'_, Fault> = text.into_deserializer();
        FlightId::deserialize(text)
    };
    assert_eq!(id("N642SP"), Ok(FlightId::new("N642SP").unwrap()));
    assert_eq!(id(""), Ok(FlightId::new("").unwrap()));
    for text in ["n642sp", "N642SP123", "N 642"] {
        assert!(id(text).is_err(), "{text}");
    }
    assert!(channel::<FlightId>(642).is_err(), "it is no number");
}
