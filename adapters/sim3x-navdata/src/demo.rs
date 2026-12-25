//! A cycle of navigation data that no clock has reached, for tests of what depends on the day
//! of a flight.

use std::io::{Error, Result};
use std::path::Path;

use flightbag_core::AirportDatabase;

use crate::Parts;
use crate::parts::{AIRPORTS, PROCEDURES};

/// The first day of the cycle.
pub const FIRST_DAY: &str = "05-JAN-2040";
/// A time within the cycle, in seconds from 1970: 4 February 2040.
pub const WITHIN_UTC_S: i64 = 2_212_000_000;
/// An airport as the airports of the program call it.
pub const AIRPORT: &str = "2W6";
/// The same airport as the cycle calls it.
pub const AIRPORT_THEN: &str = "LTW";
/// The arrival at it.
pub const ARRIVAL: &str = "ARLFT2";

/// Writes the airports of the cycle and one arrival to `folder`, where a host looks for them.
///
/// Filed under `arrival_at`, [`AIRPORT`] or [`AIRPORT_THEN`], the arrival is found only while
/// those airports are in force that call the airport so.
///
/// # Errors
///
/// The files cannot be written.
pub fn write_blocking(folder: &Path, arrival_at: &str) -> Result<()> {
    let mut records = Parts::default().airports.records().to_vec();
    records.retain(|record| ["KPHL", AIRPORT].contains(&record.ids.primary.as_str()));
    for record in &mut records {
        record.effective_ymd = [2040, 1, 5];
        let other = record.ids.iata;
        if let Some(then) = other.filter(|code| code.as_str() == AIRPORT_THEN) {
            record.ids.primary = then;
        }
    }
    let airports = AirportDatabase::from_records(records).to_pack_bytes();
    std::fs::write(folder.join(AIRPORTS), airports.map_err(Error::other)?)?;
    std::fs::write(folder.join(PROCEDURES), arrival_pack(arrival_at))
}

fn ident(name: &str) -> impl Iterator<Item = u8> {
    name.bytes().chain(std::iter::repeat(0)).take(8)
}

/// An `FBCIFP01` pack with the arrival at `airport` over one fix, for every runway.
fn arrival_pack(airport: &str) -> Vec<u8> {
    let mut pack = b"FBCIFP01\x01\0\0\x002611".to_vec();
    // No airways and no fixes of theirs; one procedure, one transition, one leg.
    for count in [0_u32, 0, 1, 1, 1, 0, 0, 0] {
        pack.extend(count.to_le_bytes());
    }
    pack.extend(ident(airport).chain(ident(ARRIVAL)));
    pack.extend([1, b'5', 1, 0, 0, 0, 0, 0]);
    pack.extend(ident("ALL").chain([1, b'5', 1, 0, 0, 0, 0, 0]));
    pack.extend(ident("ARLFT").chain([b'T', b'F', 3, 0, 1, 0, 0, 0]));
    for micro_degrees in [39_000_000_i32, -76_000_000, 0, 0] {
        pack.extend(micro_degrees.to_le_bytes());
    }
    pack
}

#[cfg(test)]
mod tests {
    use sim3x_avionics::navdata::NavDb;

    use super::*;
    use crate::Sim3xNavDb;

    #[test]
    fn the_arrival_is_found_while_the_airport_has_its_code() {
        for (code, in_the_cycle) in [(AIRPORT_THEN, true), (AIRPORT, false)] {
            let folder = tempfile::tempdir().unwrap();
            write_blocking(folder.path(), code).unwrap();
            let folders = [folder.path().to_owned()];
            for (utc_s, wanted) in [(WITHIN_UTC_S, in_the_cycle), (1_800_446_400, !in_the_cycle)] {
                let db = Sim3xNavDb::from_parts_that_read(Parts::find_on(&folders, utc_s));
                let heads = db.procedures(code);
                assert_eq!(heads.len(), usize::from(wanted), "{code} at {utc_s}");
                if wanted {
                    let fixes = db.procedure(code, ARRIVAL, None);
                    assert_eq!(fixes[0].leg.fix().unwrap().ident, "ARLFT");
                }
            }
        }
    }
}
