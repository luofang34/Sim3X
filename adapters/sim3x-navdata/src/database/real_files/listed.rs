//! What a whole cycle offers the crew: each procedure of each airport by its title, its runways and
//! its transitions, and what guides along it.

use sim3x_avionics::navdata::PublishedRoute;

use super::*;
use crate::editions::coverage;

/// What is listed for a cycle: how many procedures, how many departures and arrivals, and the sum
/// over all that is told of them. Whoever changes how a cycle is read, and not what is offered of
/// it, leaves these as they are.
///
/// Where they are others, the lines that this prints under `--nocapture`, one for each airport,
/// name the first difference between two versions.
const LISTED: [(&str, [usize; 2], u64); 1] =
    [("2608", [17_090, 4_012], 16_882_610_070_507_355_546)];

/// The sum that FNV-1a makes of `text`, begun with that of what came before.
fn sum(before: u64, text: &str) -> u64 {
    let of = |sum: u64, byte| (sum ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    text.bytes().fold(before, of)
}

/// The airports that the text of a cycle has a record of, in order. The pack does not name its own.
fn airports(text: &[u8]) -> BTreeSet<String> {
    let lines = text.split(|byte| *byte == b'\n');
    let of_airport = lines.filter(|line| {
        let section = line.get(4).copied();
        line.starts_with(b"S") && section.is_some_and(|section| b"PH".contains(&section))
    });
    let idents = of_airport.filter_map(|line| std::str::from_utf8(line.get(6..10)?).ok());
    idents.map(|ident| ident.trim().to_owned()).collect()
}

#[test]
#[ignore = "needs a cycle of compiled navigation data; see SIM3X_NAVDATA_DIRS"]
fn a_cycle_offers_the_procedures_that_it_did() {
    let parts = Parts::find(&directories());
    let airports = airports(parts.service_levels.as_ref().expect("a text file"));
    let db = Sim3xNavDb::new(parts).expect("every part is sound");
    let (mut count, mut all) = ([0; 2], 0xcbf2_9ce4_8422_2325);
    for ident in &airports {
        let (heads, routes) = (db.procedures(ident), db.routes(ident));
        count[0] += heads.len();
        count[1] += routes.len();
        let mut told = format!("{ident} {heads:?} {routes:?}");
        for route in &routes {
            for runway in &route.runways {
                let key = PublishedRoute::key(&route.ident, Some(runway));
                told += &format!(" {:?}", db.procedure_head(ident, &key));
            }
        }
        all = sum(all, &told);
        tracing::info!("{all:016x} {told}");
    }
    let mut editions = db.editions().into_iter();
    let edition = editions.find(|edition| edition.coverage == coverage::PROCEDURES);
    let own = edition.expect("procedures").cycle;
    tracing::info!(own, ?count, "{all:#018x}");
    let known = LISTED.iter().find(|(cycle, ..)| *cycle == own);
    let Some((_, listed, was)) = known else {
        tracing::warn!("nobody has written down what this cycle offers");
        return;
    };
    assert_eq!((count, all), (*listed, *was));
}
