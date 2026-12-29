//! The plans that the navigator keeps beside those of the display.

use sim3x_navigator::{CatalogTouch, RouteKey, WaypointKey};

use super::*;

/// The unit has a list of its own beside that of the display, and the display's file does not have
/// it.
#[test]
fn the_next_run_of_the_program_finds_the_plans_that_the_navigator_keeps() {
    let folder = tempfile::tempdir().unwrap();
    let mut bench = n642sp(in_folder(folder.path()));
    fly(&mut bench, 0.2);
    store(&mut bench, ["ALPHA", "BRAVO"]);
    assert_eq!(stored(&bench), ["ALPHA / BRAVO"]);
    assert!(suite(&bench).fms.stored.is_empty());
    bench.restart().unwrap();
    assert_eq!(stored(&bench), ["ALPHA / BRAVO"]);
    let kept = units(&bench).kept();
    bench.close();
    let again = n642sp(in_folder(folder.path()));
    assert_eq!(stored(&again), ["ALPHA / BRAVO"]);
    assert!(suite(&again).fms.stored.is_empty());
    // What nobody can read is lost alone.
    let file = folder.path().join("navigator_plans.json");
    std::fs::write(&file, "[]").unwrap();
    let again = n642sp(in_folder(folder.path()));
    assert!(stored(&again).is_empty());
    assert_eq!(units(&again).kept(), kept);
    assert!(file.with_extension("unusable.json").exists());
}

/// A full catalogue is megabytes, and a frame waits while it is written.
#[test]
fn the_plans_that_the_navigator_keeps_are_written_when_they_change_and_not_with_a_frequency() {
    let folder = tempfile::tempdir().unwrap();
    let mut bench = n642sp(in_folder(folder.path()));
    fly(&mut bench, 0.2);
    store(&mut bench, ["ALPHA", "BRAVO"]);
    bench.restart().unwrap();
    let file = folder.path().join("navigator_plans.json");
    let on_disk = || std::fs::read_to_string(&file).unwrap();
    assert!(on_disk().contains("BRAVO"));
    std::fs::write(&file, "as it was").unwrap();
    radio(&mut bench, RadioCommand::Swap(TunerId::Com(0)));
    fly(&mut bench, 0.2);
    let kept = units(&bench).kept();
    bench.restart().unwrap();
    let units_file = std::fs::read_to_string(folder.path().join("units.json")).unwrap();
    assert_eq!(serde_json::from_str::<Kept>(&units_file).unwrap(), kept);
    assert_eq!(on_disk(), "as it was");
    fly(&mut bench, 0.2);
    store(&mut bench, ["ALPHA", "DELTA"]);
    bench.close();
    assert!(on_disk().contains("DELTA"));
}

/// Twice a minute it is found out whether there is something to write. What the crew did since then
/// is written as the power goes, and as the program ends.
#[test]
fn a_plan_that_was_stored_or_changed_last_is_written_at_the_end() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("navigator_plans.json");
    let on_disk = || std::fs::read_to_string(&file).unwrap();
    let mut bench = n642sp(in_folder(folder.path()));
    fly(&mut bench, 0.2);
    store(&mut bench, ["ALPHA", "BRAVO"]);
    bench.restart().unwrap();
    assert!(on_disk().contains("BRAVO"));
    fly(&mut bench, 0.2);
    touch_all(
        &mut bench,
        &[
            Touch::Home(HomeKey::FlightPlan),
            Touch::Plan(PlanTouch::Menu),
            Touch::Plan(PlanTouch::Key(PlanKey::Catalog)),
            Touch::Plan(PlanTouch::Catalog(CatalogTouch::Plan(0))),
            Touch::Plan(PlanTouch::Catalog(CatalogTouch::Route(RouteKey::Edit))),
            Touch::Plan(PlanTouch::Point(1)),
            Touch::Plan(PlanTouch::Waypoint(WaypointKey::Remove)),
            Touch::Plan(PlanTouch::Accept),
        ],
    );
    assert_eq!(stored(&bench), ["ALPHA"]);
    bench.close();
    assert!(!on_disk().contains("BRAVO"));
    assert_eq!(stored(&n642sp(in_folder(folder.path()))), ["ALPHA"]);
}

/// The program can be stopped between the two writings. Nothing in one file tells of the other.
#[test]
fn the_plans_and_what_else_the_units_keep_can_be_of_different_moments() {
    let folder = tempfile::tempdir().unwrap();
    let files = ["units.json", "navigator_plans.json"].map(|name| folder.path().join(name));
    let run = |code: u16, end: &str| {
        let mut bench = n642sp(in_folder(folder.path()));
        fly(&mut bench, 0.2);
        radio(&mut bench, RadioCommand::Code(code));
        store(&mut bench, ["ALPHA", end]);
        let (kept, plans) = (units(&bench).kept(), stored(&bench));
        bench.close();
        let texts = files.each_ref().map(|file| std::fs::read(file).unwrap());
        (kept, plans, texts)
    };
    let (first, second) = (run(0o4271, "BRAVO"), run(0o0363, "DELTA"));
    assert_ne!(first.0, second.0);
    assert_ne!(first.1, second.1);
    for (units_of, plans_of) in [(&first, &second), (&second, &first)] {
        std::fs::write(&files[0], &units_of.2[0]).unwrap();
        std::fs::write(&files[1], &plans_of.2[1]).unwrap();
        let mut bench = n642sp(in_folder(folder.path()));
        assert_eq!(units(&bench).kept(), units_of.0);
        fly(&mut bench, 0.2);
        assert_eq!(stored(&bench), plans_of.1);
        bench.close();
        for file in &files {
            assert!(!file.with_extension("unusable.json").exists());
        }
    }
}
