//! Flight plans and waypoints on the memory card.

use alloc::string::String;
use alloc::vec::Vec;

use crate::command::Command;
use crate::demo::{Flier, point};
use crate::earth::LatLon;
use crate::navdata::{NavPoint, PointKind};
use crate::refusal::{PlanRefusal, Refusal};
use crate::suite::fms::edit::MAX_POINTS;
use crate::suite::fms::file::write_plan;
use crate::suite::fms::{
    CardCommand, CardJob, CardOutcome, FileFault, FlightPlan, PlanCommand, PlanLeg, StoredCommand,
    UserCommand,
};
use crate::suite::logs::LogCommand;
use crate::suite::logs::track::{SavedTrack, TrackCommand};
use crate::suite::logs::trail::TrailPoint;

fn card(flier: &mut Flier, command: CardCommand) -> Result<(), Refusal> {
    let command = Command::Plan(PlanCommand::Card(command));
    flier.suite.command(command, &flier.world)
}

fn plan(flier: &mut Flier, command: PlanCommand) {
    let command = Command::Plan(command);
    flier.suite.command(command, &flier.world).unwrap();
}

/// What the avionics want written: the name and the text.
fn wanted(flier: &Flier) -> (String, String) {
    let suite = &flier.suite;
    match (suite.fms.card.job.clone(), suite.card_text()) {
        (Some(CardJob::Write { name, .. }), Some(text)) => (name, text),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_stored_plan_goes_to_a_card_and_comes_back_from_it() {
    let mut flier = Flier::touring();
    plan(&mut flier, PlanCommand::Stored(StoredCommand::Save(None)));
    assert_eq!(
        card(&mut flier, CardCommand::ExportPlan(0)),
        Err(PlanRefusal::NoCard.into())
    );
    card(&mut flier, CardCommand::Inserted(Vec::new())).unwrap();
    card(&mut flier, CardCommand::ExportPlan(0)).unwrap();
    let (name, text) = wanted(&flier);
    assert_eq!(
        card(&mut flier, CardCommand::ExportPoints),
        Err(PlanRefusal::CardBusy.into())
    );
    card(&mut flier, CardCommand::Written).unwrap();
    let outcome = flier.suite.fms.card.outcome.clone();
    assert_eq!(outcome, Some(CardOutcome::Exported(name.clone())));
    assert!(flier.suite.fms.card.plans().any(|known| *known == name));

    plan(&mut flier, PlanCommand::Stored(StoredCommand::DeleteAll));
    card(&mut flier, CardCommand::Import(name.clone())).unwrap();
    assert_eq!(flier.suite.fms.card.job, Some(CardJob::Read(name)));
    card(&mut flier, CardCommand::Text(text)).unwrap();
    let fms = &flier.suite.fms;
    assert_eq!(fms.stored.len(), 1);
    assert_eq!(fms.stored[0].title(), fms.plan.title());
    let flown: Vec<_> = fms.plan.legs.iter().map(|p| p.point().unwrap()).collect();
    let read: Vec<_> = fms.stored[0]
        .legs
        .iter()
        .map(|p| p.point().unwrap())
        .collect();
    assert_eq!(read, flown);
}

#[test]
fn a_second_export_does_not_write_over_the_first() {
    let mut flier = Flier::touring();
    plan(&mut flier, PlanCommand::Stored(StoredCommand::Save(None)));
    card(&mut flier, CardCommand::Inserted(Vec::new())).unwrap();
    card(&mut flier, CardCommand::ExportPlan(0)).unwrap();
    let (first, _) = wanted(&flier);
    card(&mut flier, CardCommand::Written).unwrap();
    card(&mut flier, CardCommand::ExportPlan(0)).unwrap();
    assert_ne!(wanted(&flier).0, first);
}

#[test]
fn waypoints_are_added_and_none_in_memory_is_changed() {
    let mut flier = Flier::touring();
    let store = |ident: &str, course| {
        let point = point(ident, PointKind::User, course, 9.0);
        PlanCommand::User(UserCommand::Store(alloc::boxed::Box::new(point)))
    };
    flier.suite.fms.user_points.clear();
    plan(&mut flier, store("DOCK", 10.0));
    plan(&mut flier, store("RIDGE", 20.0));
    card(&mut flier, CardCommand::Inserted(Vec::new())).unwrap();
    card(&mut flier, CardCommand::ExportPoints).unwrap();
    let (name, text) = wanted(&flier);
    card(&mut flier, CardCommand::Written).unwrap();

    // Meanwhile one is gone and the other is somewhere else.
    flier.suite.fms.user_points.clear();
    plan(&mut flier, store("RIDGE", 90.0));
    let moved = flier.suite.fms.user_points[0].clone();
    card(&mut flier, CardCommand::Import(name)).unwrap();
    card(&mut flier, CardCommand::Text(text)).unwrap();
    let fms = &flier.suite.fms;
    assert_eq!(
        fms.card.outcome,
        Some(CardOutcome::Imported {
            plan: None,
            stored: 1,
            kept: 1,
            cut: false,
        })
    );
    assert_eq!(fms.user_points[0], moved);
    assert_eq!(fms.user_points[1].ident, "DOCK");
}

#[test]
fn a_bad_file_or_a_card_pulled_out_changes_nothing_and_is_told() {
    let mut flier = Flier::touring();
    let files = ["A.FPL", "B.gpx"].map(String::from).to_vec();
    card(&mut flier, CardCommand::Inserted(files)).unwrap();
    let before = flier.suite.fms.user_points.clone();
    card(&mut flier, CardCommand::Import(String::from("A.FPL"))).unwrap();
    card(&mut flier, CardCommand::Text(String::from("<flight-plan>"))).unwrap();
    let card_now = &flier.suite.fms.card;
    let bad = CardOutcome::BadFile(FileFault::Unreadable);
    assert_eq!(card_now.outcome, Some(bad));
    assert!(flier.suite.fms.stored.is_empty());

    card(&mut flier, CardCommand::Import(String::from("B.gpx"))).unwrap();
    card(&mut flier, CardCommand::Removed).unwrap();
    let card_now = &flier.suite.fms.card;
    assert_eq!(card_now.outcome, Some(CardOutcome::CardFault));
    assert_eq!(
        (card_now.job.as_ref(), card_now.files.as_ref()),
        (None, None)
    );
    assert_eq!(flier.suite.fms.user_points, before);
    // The text of a file nobody waits for any more is not looked at.
    card(&mut flier, CardCommand::Text(String::from("<gpx/>"))).unwrap();
    assert_eq!(flier.suite.fms.user_points, before);
}

#[test]
fn a_transfer_that_went_well_is_told_and_no_other() {
    let mut flier = Flier::touring();
    let told = |flier: &mut Flier| {
        let messages = core::mem::take(&mut flier.suite.alerts.messages);
        messages.iter().any(|m| m.text == "Transfer Complete")
    };
    let dock = point("DOCK", PointKind::User, 10.0, 9.0);
    let store = UserCommand::Store(alloc::boxed::Box::new(dock));
    plan(&mut flier, PlanCommand::User(store));
    card(&mut flier, CardCommand::Inserted(Vec::new())).unwrap();
    card(&mut flier, CardCommand::ExportPoints).unwrap();
    let (name, text) = wanted(&flier);
    assert!(!told(&mut flier), "it has only begun");
    card(&mut flier, CardCommand::Written).unwrap();
    assert!(told(&mut flier));
    // The host has nothing to tell of now, and looking at the outcome is no transfer.
    card(&mut flier, CardCommand::Written).unwrap();
    card(&mut flier, CardCommand::Seen).unwrap();
    assert!(!told(&mut flier));

    let import = CardCommand::Import(name);
    card(&mut flier, import.clone()).unwrap();
    card(&mut flier, CardCommand::Text(text)).unwrap();
    assert!(told(&mut flier));
    card(&mut flier, import.clone()).unwrap();
    card(&mut flier, CardCommand::Text(String::from("nothing"))).unwrap();
    assert!(!told(&mut flier), "the file could not be used");
    for gone in [CardCommand::Failed, CardCommand::Removed] {
        card(&mut flier, import.clone()).unwrap();
        card(&mut flier, gone).unwrap();
        assert!(!told(&mut flier));
    }
}

#[test]
fn a_saved_track_is_written_with_its_places_and_their_times() {
    let mut flier = Flier::touring();
    let place = |lat_deg, lon_deg, utc_s| TrailPoint {
        at: LatLon::new(lat_deg, lon_deg),
        utc_s,
    };
    let bay = SavedTrack {
        name: String::from("Bay & back"),
        trail: [
            place(38.5, -75.25, 0.0),
            place(38.51, -75.25, 951_782_399.0),
            place(38.52, -75.125, 951_782_400.0),
        ]
        .into_iter()
        .collect(),
        ..SavedTrack::default()
    };
    flier.suite.logs.track.saved = [SavedTrack::default(), bay].to_vec();
    let export = |flier: &mut Flier, index| {
        let export = LogCommand::Track(TrackCommand::Export(index));
        flier.suite.command(Command::Log(export), &flier.world)
    };
    assert_eq!(export(&mut flier, 1), Err(PlanRefusal::NoCard.into()));
    let taken = String::from("BAY___BACK.GPX");
    card(&mut flier, CardCommand::Inserted([taken].to_vec())).unwrap();
    assert_eq!(export(&mut flier, 2), Err(Refusal::NoSuchItem));
    export(&mut flier, 1).unwrap();
    assert_eq!(export(&mut flier, 1), Err(PlanRefusal::CardBusy.into()));
    let (name, text) = wanted(&flier);
    assert_eq!(name, "Bay___back_2.gpx", "no file is written over");
    let places: Vec<&str> = text.lines().filter(|l| l.contains("<trkpt")).collect();
    assert_eq!(
        places,
        [
            r#"      <trkpt lat="38.500000" lon="-75.250000"></trkpt>"#,
            r#"      <trkpt lat="38.510000" lon="-75.250000"><time>2000-02-28T23:59:59Z</time></trkpt>"#,
            r#"      <trkpt lat="38.520000" lon="-75.125000"><time>2000-02-29T00:00:00Z</time></trkpt>"#,
        ]
    );
    assert!(text.contains("<name>Bay &amp; back</name>"), "{text}");
    assert!(text.trim_end().ends_with("</trkseg>\n  </trk>\n</gpx>"));
    card(&mut flier, CardCommand::Written).unwrap();
    let outcome = flier.suite.fms.card.outcome.clone();
    assert_eq!(outcome, Some(CardOutcome::Exported(name)));
}

#[test]
fn a_plan_that_is_too_long_comes_from_the_card_cut_and_the_pilot_is_told() {
    for (more, is_told) in [(0, false), (7, true)] {
        let mut flier = Flier::touring();
        let mut leg = 0.0;
        let along = |_| {
            leg += 0.5;
            let turn = NavPoint::new(
                alloc::format!("T{}", leg * 2.0),
                PointKind::User,
                LatLon::new(38.0 + leg / 60.0, -75.0),
            );
            PlanLeg::to(turn)
        };
        let long = FlightPlan {
            name: Some(String::from("LONG")),
            legs: (0..MAX_POINTS + more).map(along).collect(),
            ..FlightPlan::default()
        };
        let name = String::from("LONG.FPL");
        card(&mut flier, CardCommand::Inserted([name.clone()].to_vec())).unwrap();
        card(&mut flier, CardCommand::Import(name)).unwrap();
        card(&mut flier, CardCommand::Text(write_plan(&long))).unwrap();
        let outcome = flier.suite.fms.card.outcome.clone().unwrap();
        assert!(outcome.message().starts_with("Flight plan LONG imported"));
        let idents = |legs: &[PlanLeg]| -> Vec<Option<String>> {
            let ends = legs.iter().map(PlanLeg::ends_at);
            ends.map(|end| Some(end?.ident.clone())).collect()
        };
        let stored = &flier.suite.fms.stored[0].legs;
        assert_eq!(idents(stored), idents(&long.legs[..MAX_POINTS]));
        let truncated = |flier: &Flier| {
            let messages = flier.suite.alerts.messages.iter();
            messages.filter(|m| m.text == "Route Truncated").count()
        };
        assert_eq!(truncated(&flier), usize::from(is_told));
        flier.suite.alerts.messages.clear();
        card(&mut flier, CardCommand::Seen).unwrap();
        assert_eq!(truncated(&flier), 0, "it is told once");
    }
}
