//! The walk through the demonstration, and what keeps a simulator safe from one.

use sim3x_avionics::Suite;
use sim3x_avionics::command::{Command, RadioCommand, Select, Setting, TunerId};
use sim3x_avionics::suite::afcs::{Afcs, AfcsKey};
use sim3x_avionics::suite::configuration::ConfigurationCommand;

use super::aboard::{Aboard, Answer};
use super::arguments::{WalkArguments, walk_command};
use super::compare::{differences, results};
use super::demonstration::Demonstration;
use super::gate::{Passage, changeable, is_done, passage, present};
use super::report::{Found, Verdict, write_blocking};
use super::walker::{Seen, Walker, verdict};

/// How the name of each page and window begins that must be reached by hand alone.
const PLACES: [&str; 62] = [
    "Start-up",
    "Instruments",
    "Page Map",
    "Page Charts",
    "Page Waypoint",
    "Page Plan",
    "Page Weather",
    "Page Terrain",
    "Page Traffic",
    "Page Info",
    "Page Engine",
    "Page Nearest(Airport)",
    "Page Nearest(Weather)",
    "Page Nearest(Vor)",
    "Page Nearest(Ndb)",
    "Page Nearest(Fix)",
    "Page Nearest(VisualPoint)",
    "Page Nearest(User)",
    "Page Nearest(City)",
    "Page Nearest(Centre)",
    "Page Nearest(FlightService)",
    "Page Nearest(Airspace)",
    "PfdOptions",
    "MainMenu",
    "PageMenu of Page Map",
    "PageMenu of Page Plan",
    "SelectPage",
    "SelectPage of Nearest",
    "ModeController",
    "Timer",
    "Audio",
    "Messages",
    "Emergency",
    "Direct",
    "Vnav",
    "SetupMenu",
    "Setup(DataBar)",
    "Setup(Display)",
    "Setup(Sound)",
    "Setup(Units)",
    "Setup(Time)",
    "Setup(Map)",
    "Setup(Position)",
    "Setup(Alarms)",
    "Setup(Airspace)",
    "Setup(Devices)",
    "Setup(Pfd)",
    "Setup(Engine)",
    "Setup(Transponder)",
    "Setup(Autopilot)",
    "Setup(Director)",
    "Setup(Navigation)",
    "Setup(Keyboard)",
    "Tool(StoredPlans)",
    "Tool(UserPoints)",
    "Tool(TrackLog)",
    "Tool(FlightLog)",
    "Tool(WeightBalance)",
    "Tool(Databases)",
    "Tool(Cleaning)",
    "Tool(CrewAlerts)",
    "Pad(Frequency(Com(0)))",
];

/// Buttons that rightly do nothing in the demonstration: the place, the name, and why.
const IDLE: [(&str, &str, &str); 21] = [
    (
        "Audio [Audio 0]",
        "Send(Radio(Microphone(0)))",
        "the first radio is talked on",
    ),
    (
        "Emergency",
        "Send(Radio(Standby(Com(0), _)))",
        "this frequency is in standby as power comes on",
    ),
    (
        "Pad(Altitude)",
        "Fill(_)",
        "the aircraft flies at the selected altitude",
    ),
    ("Pad(Code)", "Key(Mode(Altitude))", "this mode is chosen"),
    (
        "Pad(Heading)",
        "Fill(_)",
        "the aircraft flies the selected heading",
    ),
    (
        "Pad(Obs(Navigator))",
        "Fill(_)",
        "the leg leads straight to its waypoint",
    ),
    (
        "Pad(Place(Direct))",
        "Key(Backspace)",
        "the cursor is at the first character",
    ),
    (
        "Pad(Place(Direct))",
        "Key(Cursor(-1))",
        "the cursor is at the first character",
    ),
    (
        "Page Traffic",
        "Hazard(Choose(None))",
        "no aircraft is selected",
    ),
    (
        "Page Weather [Weather 12] [Sky(Icing) 0]",
        "Scroll(Products, _)",
        "the last product is open, so the list is at its end",
    ),
    (
        "Page Weather [Weather 12] [Sky(Icing) 1]",
        "Scroll(Products, _)",
        "the last product is open, so the list is at its end",
    ),
    (
        "Page Weather [Weather 12] [Sky(Icing) 2]",
        "Scroll(Products, _)",
        "the last product is open, so the list is at its end",
    ),
    (
        "Page Weather [Weather 12] [Sky(Icing) 3]",
        "Scroll(Products, _)",
        "the last product is open, so the list is at its end",
    ),
    (
        "PageMenu of Page Map",
        "Map(Declutter(0))",
        "everything is drawn",
    ),
    ("PfdOptions", "Send(Timer(Reset))", "the timer has not run"),
    (
        "Procedures(Approach)",
        "Instead Procedures(Approach)",
        "this kind is listed",
    ),
    (
        "Procedures(Arrival)",
        "Instead Procedures(Arrival)",
        "this kind is listed",
    ),
    (
        "Procedures(Departure)",
        "Instead Procedures(Departure)",
        "this kind is listed",
    ),
    (
        "Setup(Devices)",
        "Send(Radio(Link(Switch(false))))",
        "the link is off",
    ),
    (
        "Setup(Map) [MapSetup 8]",
        "Scroll(MapTabs, _)",
        "the last tab is open, so the list is at its end",
    ),
    ("Timer", "Send(Timer(Reset))", "the timer has not run"),
];

/// Every page can be opened, and every button on it does something: each page and window with
/// one of its tabs.
#[test]
fn every_page_is_reached_and_every_button_does_something() {
    let mut aboard = Demonstration::new();
    let mut walker = Walker::new(&mut aboard, 40_000, None).unwrap().brief();
    walker.walk_blocking().unwrap();
    check(&walker.found);
}

/// The same with every tab.
#[test]
#[ignore = "takes a minute; run with --ignored"]
fn every_tab_is_reached_and_every_button_on_it_does_something() {
    let mut aboard = Demonstration::new();
    let mut walker = Walker::new(&mut aboard, 40_000, None).unwrap();
    walker.walk_blocking().unwrap();
    let found = walker.found;
    if let Some(folder) = std::env::var_os("SIM3X_WALK") {
        write_blocking(&found, folder.as_ref()).unwrap();
    }
    check(&found);
}

/// Nothing on the way was missed, dead or could not be drawn.
fn check(found: &Found) {
    assert!(!found.cut_short, "{} presses", found.presses.len());

    let is_reached = |name: &&str| {
        let mut places = found.places.iter();
        places.any(|place| place.name.split(" [").next() == Some(*name))
    };
    let missed: Vec<_> = PLACES.iter().filter(|name| !is_reached(name)).collect();
    assert!(missed.is_empty(), "not reached: {missed:#?}");

    let faults = found.places.iter().filter(|place| !place.fault.is_empty());
    assert_eq!(faults.count(), 0, "a place cannot be drawn");
    let dead = found.presses.iter().filter(|press| {
        // A knob at the end of a list and a key with nothing to do may rest.
        let is_button = matches!(press.gesture, "touch" | "slide" | "drag");
        let is_dead = matches!(press.verdict, Verdict::Nothing | Verdict::Unseen);
        let is_excused = IDLE
            .iter()
            .any(|(place, name, _)| *place == press.place && *name == press.name);
        press.verdict == Verdict::Fault || (is_button && is_dead && !is_excused)
    });
    let dead: Vec<_> = dead
        .map(|press| format!("{}: {} ({})", press.place, press.name, press.label))
        .collect();
    assert!(dead.is_empty(), "do nothing: {dead:#?}");
}

#[test]
fn the_demonstration_is_put_back_after_each_press() {
    let mut aboard = Demonstration::new();
    let before = aboard.suite().clone();
    let turned = Command::Select(Select::TurnHeading(1));
    assert_eq!(aboard.ask_blocking(turned), Answer::Done);
    assert_ne!(*aboard.suite(), before);
    aboard.put_back_blocking().unwrap();
    assert_eq!(*aboard.suite(), before);
}

/// The avionics of an aircraft on the ground, with nothing engaged.
fn parked() -> Suite {
    let mut suite = Demonstration::new().suite().clone();
    suite.sensed.on_ground = true;
    if let Some(fix) = &mut suite.sensed.gps {
        fix.ground_speed_kt = 0.0;
    }
    suite.afcs = Afcs::tested(&suite.aircraft);
    suite
}

#[test]
fn a_simulator_gets_nothing_that_flies_sends_or_deletes() {
    let suite = parked();
    let held = [
        Command::Afcs(AfcsKey::Wheel(1)),
        Command::Radio(RadioCommand::Swap(TunerId::Com(0))),
        Command::Radio(RadioCommand::Ident),
        Command::Set(Setting::Track(suite.settings.track)),
        Command::Select(Select::Course(90.0)),
        Command::RestartDisplay,
        Command::Configure(ConfigurationCommand::Enter),
    ];
    for command in held {
        let passage = passage(&command, &suite);
        assert!(matches!(passage, Passage::Held(_)), "{command:?}");
    }
}

#[test]
fn a_simulator_gets_a_setting_with_what_puts_it_back() {
    let suite = parked();
    let mut units = suite.settings.units;
    units.fahrenheit = !units.fahrenheit;
    let asked = Command::Set(Setting::Units(units));
    let before = Command::Set(Setting::Units(suite.settings.units));
    let undone = Passage::Undone(Box::new(before.clone()));
    assert_eq!(passage(&asked, &suite), undone);
    assert!(!is_done(&asked, suite.selections, &suite));
    assert!(is_done(&before, suite.selections, &suite));
    for setting in changeable(&suite.settings) {
        assert_eq!(present(&setting, &suite.settings), setting);
    }
}

#[test]
fn a_bug_is_turned_only_in_a_parked_aircraft_without_its_director() {
    let turned = Command::Select(Select::TurnHeading(1));
    let suite = parked();
    let back = Select::Heading(suite.selections.heading_deg);
    let undone = Passage::Undone(Box::new(Command::Select(back)));
    assert_eq!(passage(&turned, &suite), undone);

    let mut directed = suite.clone();
    let mut aboard = Demonstration::new();
    let director = Command::Afcs(AfcsKey::Director);
    assert_eq!(aboard.ask_blocking(director), Answer::Done);
    directed.afcs = aboard.suite().afcs.clone();
    assert!(directed.afcs.director().is_some());
    let mut flying = suite;
    flying.sensed.on_ground = false;
    for suite in [directed, flying] {
        assert_eq!(passage(&turned, &suite), Passage::Held("selections"));
    }
}

#[test]
fn a_simulator_is_walked_in_only_when_it_may_be_disturbed() {
    let read = |line: &[&str]| {
        let line = std::iter::once("sim3x-walk").chain(line.iter().copied());
        let found = walk_command().try_get_matches_from(line).ok()?;
        WalkArguments::of(&found)
    };
    let host = |line: &[&str]| match read(line) {
        Some(WalkArguments::Walk { host, .. }) => host,
        _ => None,
    };
    let at = "127.0.0.1";
    assert!(read(&["--out", "x", "--host", at]).is_none());
    let allowed = host(&["--out", "x", "--host", at, "--disturb"]);
    assert_eq!(allowed.as_deref(), Some(at));
    assert!(read(&["--out", "x"]).is_some() && host(&["--out", "x"]).is_none());
    assert!(read(&[]).is_none() && read(&["--put-back", "x"]).is_none());
    assert!(read(&["--compare", "x", "y"]).is_some());
}

#[test]
fn two_tables_differ_by_what_is_missing_and_by_what_came_of_it() {
    let head = "place\tgesture\tname\tverdict\tto\n";
    let old = format!("{head}Map\ttouch\tA\tmoved\tB\nMap\ttouch\tC\tchanged\tMap\n");
    let new = format!("{head}Map\ttouch\tA\tnothing\tMap\nMap\tkey\tD\tmoved\tE\n");
    let [old, new] = [old, new].map(|table| results(&table).unwrap());
    let told = [
        "only in the first: Map | touch | C",
        "only in the second: Map | key | D",
        "differs: Map | touch | A: moved | B -> nothing | Map",
    ];
    assert_eq!(differences(&old, &new), told);
    // A list of what is asked for says nothing of what comes of it.
    let asked = results("name\tplace\tgesture\tnumber\nA\tMap\ttouch\t7\n").unwrap();
    assert_eq!(
        differences(&asked, &old),
        ["only in the second: Map | touch | C"]
    );
    assert_eq!(results("place\tname\n"), Err("gesture"));
}

#[test]
fn a_button_after_which_nothing_is_new_does_nothing() {
    let seen = Seen {
        has_moved: false,
        is_still: true,
        is_same: true,
        is_chosen: false,
        has_refused: false,
    };
    let of = |answers: &[Answer], seen| verdict("", answers.iter(), seen);
    assert_eq!(of(&[], seen), Verdict::Nothing);
    assert_eq!(of(&[Answer::NoEffect], seen), Verdict::Nothing);
    assert_eq!(of(&[Answer::AlreadySo], seen), Verdict::Already);
    assert_eq!(of(&[Answer::Held("radios")], seen), Verdict::Held);
    assert_eq!(of(&[Answer::Done], seen), Verdict::Changed);
    let forgetful = Seen {
        is_still: false,
        ..seen
    };
    assert_eq!(of(&[], forgetful), Verdict::Unseen);
    let elsewhere = Seen {
        has_moved: true,
        ..forgetful
    };
    assert_eq!(of(&[], elsewhere), Verdict::Moved);
}
