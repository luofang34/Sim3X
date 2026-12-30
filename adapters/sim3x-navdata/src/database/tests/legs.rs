//! The legs of a procedure, as they are published for the cycle of the pack.

use sim3x_avionics::Suite;
use sim3x_avionics::aircraft::c172s;
use sim3x_avionics::command::Command;
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{NavDb, PointKind, ProcedureLeg};
use sim3x_avionics::suite::fms::PlanCommand;

use super::parts;
use crate::database::Sim3xNavDb;
use crate::fixtures::{published_records, published_text, text_file};
use crate::parts::Parts;

/// The cycle of the procedure pack.
const CYCLE: &str = "2611";

/// The published text as if it were of that cycle.
fn legs_of_the_cycle() -> Vec<u8> {
    published_text(CYCLE).into_bytes()
}

#[test]
fn the_legs_of_a_procedure_are_those_published_for_it() {
    let db = Sim3xNavDb::new(Parts {
        service_levels: Some(legs_of_the_cycle()),
        ..parts()
    });
    let db = db.expect("every part is sound");
    let legs = |key: &str, transition| {
        let legs = db.legs("ILG", key, transition).expect("each is readable");
        let codes = legs.iter().map(|to| to.leg.code().letters());
        codes.collect::<Vec<_>>().join(" ")
    };
    assert_eq!(legs("I01", Some("BAINS")), "IF TF HF CF CA DF HM");
    assert_eq!(legs("I01", None), "IF CF CF CA DF HM");
    // No way in of that name, and no such approach.
    assert_eq!(legs("I01", Some("NOWHERE")), "");
    assert_eq!(legs("I99", None), "");
}

#[test]
fn legs_of_another_cycle_or_none_are_not_known() {
    let legs = |db: &Sim3xNavDb| db.legs("KILG", "I01", None).expect("nothing to misread");
    let db = Sim3xNavDb::new(parts()).expect("every part is sound");
    assert!(legs(&db).is_empty());
    let of_another = || Parts {
        service_levels: Some(published_text("2612").into_bytes()),
        ..parts()
    };
    assert!(Sim3xNavDb::new(of_another()).is_err());
    let db = Sim3xNavDb::from_parts_that_read(of_another());
    assert!(!db.procedures("KILG").is_empty() && legs(&db).is_empty());
}

#[test]
fn a_procedure_is_loaded_by_its_published_legs_or_else_by_its_fixes() {
    let with_text = Parts {
        service_levels: Some(legs_of_the_cycle()),
        ..parts()
    };
    let db = Sim3xNavDb::new(with_text).expect("every part is sound");
    let legs = db.procedure("KILG", "I01", Some("BAINS"));
    let named = |legs: &[ProcedureLeg]| {
        let named = legs.iter().map(|to| {
            let ident = to.point.as_ref().map_or("", |point| &point.ident);
            format!("{} {ident}", to.leg.code().letters())
        });
        named.collect::<Vec<_>>().join(", ")
    };
    let published = "IF BAINS, TF HADIN, HF HADIN, CF RW01, CA , DF HADIN, HM HADIN";
    assert_eq!(named(&legs), published);
    let points = || legs.iter().filter_map(|to| to.point.as_ref());
    let runway = points().find(|point| point.kind == PointKind::Runway);
    assert!(runway.is_some_and(|point| point.elevation_ft.is_some()));
    // What the rest of the database knows of a fix comes along.
    assert!(points().any(|point| point.ident == "HADIN" && point.region == "DE"));

    let db = Sim3xNavDb::new(parts()).expect("every part is sound");
    let row = db.procedure("KILG", "I01", Some("BAINS"));
    assert_eq!(
        named(&row),
        "TF BAINS, TF HADIN, TF CASTL, TF RW01, TF HADIN"
    );
}

/// A new cycle can have a record that nobody can read. It takes the legs of the ways it is in, and
/// not those of the whole country.
#[test]
fn a_leg_that_cannot_be_read_takes_only_the_legs_of_its_own_way() {
    const HOLD: &str = "HADINK6PC0EE AL   HF IL";
    let text = published_text(CYCLE);
    let damaged = text.replacen(HOLD, &HOLD.replace("HF", "XX"), 1);
    assert_ne!(damaged, text);
    let db = Sim3xNavDb::new(Parts {
        service_levels: Some(damaged.into_bytes()),
        ..parts()
    });
    let db = db.expect("all but one leg is readable");
    let loaded = |key: &str, transition| {
        let legs = db.procedure("KILG", key, transition);
        let codes = legs.iter().map(|to| to.leg.code().letters());
        codes.collect::<Vec<_>>().join(" ")
    };
    // Its fixes in a row.
    assert_eq!(loaded("I01", Some("BAINS")), "TF TF TF TF TF");
    assert_eq!(loaded("I01", None), "IF CF CF CA DF HM");
    assert_eq!(loaded("R01", Some("ODESA")), "IF TF TF TF TF CA DF TF TF HM");
}

#[test]
fn the_antenna_of_a_localizer_stands_where_the_text_has_it() {
    const WILMINGTON: LatLon = LatLon::new(39.691_24, -75.601_30);
    const MEDFORD: LatLon = LatLon::new(42.361_16, -122.866_06);
    let text = published_text(CYCLE);
    // Medford's goes by the name of Wilmington's.
    let twice = text.replace("SUSAP KMFRK1IIMFR1", "SUSAP KMFRK1IIILG1");
    assert_ne!(twice, text);
    let with = |text: String| Parts {
        service_levels: Some(text.into_bytes()),
        ..parts()
    };
    let is_at = |found: Option<LatLon>, at: LatLon| {
        found.is_some_and(|found| found.distance_nm(at) < 0.001)
    };
    let db = Sim3xNavDb::new(with(twice)).expect("every part is sound");
    for near in [WILMINGTON, MEDFORD] {
        let there = near.moved(200.0, 12.0);
        assert!(is_at(db.localizer("IILG", there), near));
    }
    assert_eq!(db.localizer("IMFR", MEDFORD), None);
    assert_eq!(db.localizer("A NAME TOO LONG", MEDFORD), None);
    let db = Sim3xNavDb::new(parts()).expect("every part is sound");
    assert_eq!(db.localizer("IILG", WILMINGTON), None);
}

/// The list of procedures names a route once for all runways that share its ways, and the flight
/// plan can still take it for any of them.
#[test]
fn a_departure_is_loaded_for_a_runway_that_the_list_does_not_name() {
    const OF_ONE: &str = "JOINN1.RW32";
    let db = Sim3xNavDb::new(parts()).expect("every part is sound");
    let listed = db.procedures("KILG");
    assert!(listed.iter().all(|head| head.key != OF_ONE), "{listed:?}");
    // The entry that it is flown like still answers to it.
    let titles = listed.iter().filter(|head| head.is_called(OF_ONE));
    let titles: Vec<_> = titles.map(|head| head.title.as_str()).collect();
    assert_eq!(titles, ["JOINN1 RW 01, 32"]);
    let mut suite = Suite::new(c172s("N12345"));
    let load = PlanCommand::Load {
        airport: "KILG".to_owned(),
        key: OF_ONE.to_owned(),
        transition: None,
        activate: false,
    };
    assert_eq!(suite.command(Command::Plan(load), &db), Ok(()));
    let legs = suite.fms.plan.legs.iter();
    let named = legs.filter_map(|leg| leg.point()).map(|point| &point.ident);
    assert!(
        named.clone().any(|ident| ident == "NORTH"),
        "{:?}",
        suite.fms.plan.legs
    );
}

/// The main display loads a route by its entry in the list, so that all that is flown has to be
/// the same for every runway which that entry names.
#[test]
fn runways_share_an_entry_of_the_list_only_where_all_is_flown_alike() {
    const OF_28: &str = "SUSAP KMIVK6DLEEAH61RW28";
    const OF_32: &str = "SUSAP KMIVK6DLEEAH61RW32";
    let titles = |text: Option<String>| {
        let db = Sim3xNavDb::new(Parts {
            service_levels: text.map(String::into_bytes),
            ..parts()
        });
        let heads = db.expect("every part is sound").procedures("KMIV");
        let titles = heads.into_iter().map(|head| head.title);
        titles.collect::<Vec<_>>()
    };
    assert_eq!(
        titles(Some(published_text(CYCLE))),
        [
            "LEEAH6 RW 10",
            "LEEAH6 RW 14",
            "LEEAH6 RW 28",
            "LEEAH6 RW 32"
        ]
    );
    // Runway 32 is left as runway 28 is.
    let same = published_records().filter(|line| line.starts_with(OF_28));
    let same: Vec<String> = same.map(|line| line.replace(OF_28, OF_32)).collect();
    let others = published_records().filter(|line| !line.starts_with(OF_32));
    let mut lines: Vec<&str> = others.collect();
    lines.extend(same.iter().map(String::as_str));
    assert_eq!(
        titles(Some(text_file(CYCLE, lines.into_iter()))),
        ["LEEAH6 RW 10", "LEEAH6 RW 14", "LEEAH6 RW 28, 32"]
    );
    // Without the text no more is flown than the one fix.
    assert_eq!(titles(None), ["LEEAH6"]);
}

/// A database without the legs does not tell the runways of this departure apart, and gives it
/// one key for all. With the legs that key names none of them, and nothing is flown in its place.
#[test]
fn a_departure_kept_under_a_name_the_database_has_no_longer_is_taken_out_and_told() {
    const FOR_ALL: &str = "LEEAH6";
    let [before, now] = [None, Some(legs_of_the_cycle())].map(|text| {
        let db = Sim3xNavDb::new(Parts {
            service_levels: text,
            ..parts()
        });
        db.expect("every part is sound")
    });
    let mut suite = Suite::new(c172s("N12345"));
    let load = PlanCommand::Load {
        airport: "KMIV".to_owned(),
        key: FOR_ALL.to_owned(),
        transition: None,
        activate: false,
    };
    assert_eq!(suite.command(Command::Plan(load), &before), Ok(()));
    let looked_up = |db: &Sim3xNavDb| {
        let mut suite = Suite::remembering(c172s("N12345"), suite.memory());
        suite.look_up_plans(db);
        let keys = suite.fms.plan.procedures.iter().map(|p| p.key.clone());
        let told = suite.alerts.messages.iter().map(|m| m.text.clone());
        (keys.collect::<Vec<_>>(), told.collect::<Vec<_>>())
    };
    assert_eq!(looked_up(&before), (vec![FOR_ALL.to_owned()], Vec::new()));
    let told = "Procedures not in the database were taken out of flight plans";
    assert_eq!(looked_up(&now), (Vec::new(), vec![told.to_owned()]));
}
