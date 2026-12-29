//! What the crew changes in a plan of the catalogue: sec. 4.3.7 and 4.3.7.4.

use super::*;

fn put(ident: &str, course_deg: f64, nm: f64) -> PlanEdit {
    let at = point(ident, PointKind::Fix, course_deg, nm);
    PlanEdit::Insert(usize::MAX, Box::new(at))
}

fn idents_of(catalog: &Catalog, number: u32) -> Vec<String> {
    let points = catalog.plan(number).unwrap().points();
    points
        .map(|point| point.ident.as_str().to_owned())
        .collect()
}

#[test]
fn it_is_changed_as_the_active_one_is_which_stays_as_it_was() {
    let (mut catalog, flier) = with_one();
    let was = flier.suite.fms.plan.clone();
    let db = &flier.world;
    let number = catalog.plans()[0].number();
    catalog.copy(number).unwrap();
    catalog
        .change(number, PlanEdit::AlongTrack(1, -2), db)
        .unwrap();
    assert_eq!(idents_of(&catalog, number)[1], "BRAVO-2");
    catalog.change(number, PlanEdit::Remove(3), db).unwrap();
    assert_eq!(names(&catalog), ["ALPHA / BRAVO", "ALPHA / CHARL 2"]);
    catalog
        .change(number, put("CHARL", 90.0, 20.0), db)
        .unwrap();
    assert_eq!(names(&catalog), ["ALPHA / CHARL", "ALPHA / CHARL 2"]);
    assert_eq!(catalog.newest(), Some(1), "it was there before the copy");
    assert_eq!(flier.suite.fms.plan, was);
    // What cannot be done leaves it as it is.
    let kept = catalog.clone();
    catalog.change(number, PlanEdit::Remove(9), db).unwrap_err();
    assert_eq!(catalog, kept);
}

/// The numeral counts the plans between the same ends.
#[test]
fn with_another_end_it_has_another_name() {
    let (mut catalog, flier) = with_one();
    let first = catalog.plans()[0].number();
    let second = catalog.next();
    catalog.copy(first).unwrap();
    let mut lead_on = |number| {
        let further = put("DELTA", 90.0, 40.0);
        catalog.change(number, further, &flier.world).unwrap();
        names(&catalog)
    };
    assert_eq!(lead_on(second), ["ALPHA / CHARL", "ALPHA / DELTA"]);
    assert_eq!(lead_on(first), ["ALPHA / DELTA", "ALPHA / DELTA 2"]);
}

#[test]
fn a_new_one_is_there_with_its_first_point_and_gone_with_its_last() {
    let (mut catalog, flier) = with_one();
    let db = &flier.world;
    let number = catalog.next();
    let kept = catalog.clone();
    catalog.change(number, PlanEdit::Remove(0), db).unwrap_err();
    assert_eq!(catalog, kept);
    catalog
        .change(number, put("BRAVO", 90.0, 10.0), db)
        .unwrap();
    assert_eq!(names(&catalog), ["ALPHA / CHARL", "BRAVO"]);
    assert_eq!(catalog.newest(), Some(1));
    let first = catalog.plans()[0].number();
    for number in [first, number] {
        for _ in idents_of(&catalog, number) {
            catalog.change(number, PlanEdit::Remove(0), db).unwrap();
        }
    }
    assert_eq!(catalog.plans(), []);
    // The page of the first is still open. What it gets there is no other plan's.
    let next = catalog.next();
    catalog
        .change(first, put("ALPHA", 270.0, 10.0), db)
        .unwrap();
    assert_eq!(catalog.next(), next);
    assert!(catalog.plan(first).is_ok());
}

#[test]
fn it_grows_no_longer_than_one_that_is_stored() {
    let flier = eastbound();
    let db = &flier.world;
    let mut catalog = Catalog::default();
    catalog.store(&long(100)).unwrap();
    let number = catalog.plans()[0].number();
    let more = catalog.change(number, put("BRAVO", 90.0, 10.0), db);
    assert_eq!(more, Err(PlanRefusal::PlanFull.into()));
    for _ in 1..99 {
        catalog.copy(number).unwrap();
    }
    let new = catalog.change(catalog.next(), put("BRAVO", 90.0, 10.0), db);
    assert_eq!(new, Err(Refusal::MemoryFull));
}

#[test]
fn a_procedure_is_loaded_into_it_and_taken_out() {
    let mut flier = eastbound();
    insert_airport(&mut flier);
    let mut catalog = Catalog::default();
    catalog.store(&flier.suite.fms.plan).unwrap();
    let number = catalog.plans()[0].number();
    let flown = &flier.suite.fms.navigator.flown;
    let approach = ["KTST", "R09", "ALPHA"].map(ToOwned::to_owned);
    let [airport, key, transition] = approach;
    let chosen = (airport, key, Some(transition));
    catalog.load(number, chosen, flown, &flier.world).unwrap();
    let kept = |catalog: &Catalog| {
        let plan = catalog.plan(number).unwrap();
        plan.procedure(ProcedureKind::Approach).is_some()
    };
    assert!(kept(&catalog));
    let out = PlanEdit::RemoveProcedure(ProcedureKind::Approach);
    catalog.change(number, out, &flier.world).unwrap();
    assert!(!kept(&catalog));
    assert_eq!(idents_of(&catalog, number).last().unwrap(), "KTST");
}
