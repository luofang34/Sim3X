use avionics_navpacks::ProcedureError;

use super::{ProcedureText, keys};
use crate::error::NavDataError;
use crate::fixtures::{published_records, published_text, text_file};

fn read(text: &str) -> Result<ProcedureText, NavDataError> {
    ProcedureText::read(text.as_bytes())
}

/// The pack calls a runway as its branch of the text does, and the reader as the airport does.
#[test]
fn a_runway_of_the_pack_is_found_by_the_names_of_the_airport() {
    assert_eq!(keys("I01", None), ["I01"]);
    assert_eq!(keys("ARLFT2", Some("ALL")), ["ARLFT2"]);
    assert_eq!(keys("ARLFT2", Some("RW27R")), ["ARLFT2.RW27R"]);
    assert_eq!(keys("ARLFT2", Some("RW7")), ["ARLFT2.RW07"]);
    let sides = ["ARLFT2.RW09L", "ARLFT2.RW09C", "ARLFT2.RW09R"];
    assert_eq!(keys("ARLFT2", Some("RW09B")), sides);
    // Philadelphia's BOJID FOUR has one branch for both of its runways 09.
    let text = read(&published_text("2611")).expect("a whole text");
    let fixes = |runway| {
        let legs = text.legs("KPHL", "BOJID4", [Some(runway), None]);
        let legs = legs.expect("each leg is readable");
        let fixes = legs.iter().filter_map(|to| to.leg.fix());
        fixes
            .map(|fix| fix.ident.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let way = "HAR LRP TRAGG BUNTS SCOOL KYILL EXPRS WHEYY";
    assert_eq!(fixes("RW09B"), way);
    assert_eq!(fixes("RW09L"), way);
    assert_eq!(fixes("RW17"), "");
}

#[test]
fn a_text_of_another_cycle_is_refused() {
    let of = |cycle| {
        read(&published_text("2608"))
            .expect("a whole text")
            .of_cycle(cycle)
    };
    assert!(of("2608").is_ok());
    let other = of("2611");
    let is_told = |text: &str, procedures: &str| (text, procedures) == ("2608", "2611");
    assert!(matches!(
        &other,
        Err(NavDataError::ProcedureTextCycle { text, procedures }) if is_told(text, procedures)
    ));
}

/// Its first line has the number of the records.
#[test]
fn a_text_that_is_cut_short_is_refused() {
    let whole = text_file("2611", published_records());
    let last = whole.trim_end().rfind('\n').expect("it has many lines");
    let cut = read(whole.get(..=last).expect("a line ends there"));
    assert!(matches!(
        &cut,
        Err(NavDataError::ProcedureText(ProcedureError::Records { found, told })) if found + 1 == *told
    ));
}
