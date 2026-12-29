use std::borrow::ToOwned;
use std::string::String;
use std::vec::Vec;

use sim3x_avionics::demo::World;

use super::*;

fn head(kind: ProcedureKind, guidance: ApproachGuidance) -> ProcedureHead {
    ProcedureHead {
        key: "KEY".to_owned(),
        title: "TITLE".to_owned(),
        kind,
        runway: None,
        guidance,
        also: Vec::new(),
        transitions: Vec::<String>::new(),
    }
}

/// Fig. 12-3: the word for a field with an instrument landing system and for one without an
/// approach.
#[test]
fn the_best_approach_stands_for_all_of_an_airport() {
    use ApproachGuidance::{Ils, Lnav, Lpv, Ndb, Visual, Vor};
    let word = |guidances: &[ApproachGuidance]| {
        let approaches = guidances
            .iter()
            .map(|guidance| head(ProcedureKind::Approach, *guidance));
        best_approach(&approaches.collect::<Vec<_>>())
    };
    assert_eq!(word(&[Vor, Lnav, Ils, Lpv]), "ILS");
    assert_eq!(word(&[Vor, Lnav, Lpv]), "LPV");
    assert_eq!(word(&[Ndb, Vor]), "VOR");
    assert_eq!(word(&[Visual]), "VFR");
    assert_eq!(word(&[]), "VFR");
    let departure = head(ProcedureKind::Departure, Lnav);
    assert_eq!(best_approach(&[departure]), "VFR");
}

/// Sec. 12.11: only what is read out on the radio for speech counts.
#[test]
fn the_weather_is_found_among_the_other_frequencies_of_an_airport() {
    let mut airport = World::country().airport("KCOL").unwrap();
    let atis = airport.frequencies[0].khz;
    airport.frequencies.reverse();
    let (frequency, heard) = broadcast(&airport).unwrap();
    assert_eq!((frequency.khz(), heard.as_str()), (atis, "ATIS"));
    let last = airport.frequencies.len() - 1;
    airport.frequencies[last].khz = 113_400;
    assert_eq!(broadcast(&airport), None, "over a range");
}
