//! A memory of which not everything can be read.

use std::path::Path;

use serde_json::{Value, json};
use sim3x_avionics::Suite;
use sim3x_avionics::aircraft::c172s;
use sim3x_avionics::command::{AlertCommand, Command};
use sim3x_avionics::demo::point;
use sim3x_avionics::navdata::{EmptyNavDb, PointKind};
use sim3x_avionics::suite::fms::{PlanCommand, PlanEdit, PlanMemory, StoredCommand, UserCommand};
use sim3x_avionics::suite::memory::Memory;
use sim3x_avionics::suite::proximity::ProximityCommand;

use super::{Storage, Unit};

/// The memory after a flight, with something in all of its parts.
fn flown() -> Memory {
    let folder = tempfile::tempdir().unwrap();
    let mut unit = Unit::on(folder.path());
    let place = Box::new(point("DOCK", PointKind::User, 10.0, 9.0));
    for command in [
        PlanCommand::User(UserCommand::Store(place)),
        PlanCommand::Stored(StoredCommand::Save(None)),
    ] {
        unit.flier.send(Command::Plan(command));
    }
    unit.flier.suite.radios.com[0].standby_khz = 125_350;
    unit.flier.fly(120.0);
    unit.flier.suite.memory()
}

/// The memory as `text` on the disk of `folder` gives it.
fn read(folder: &Path, text: &[u8]) -> Memory {
    std::fs::write(folder.join("memory.json"), text).unwrap();
    let mut storage = Storage::open_blocking(folder).unwrap();
    storage.memory_blocking().unwrap()
}

/// What the crew reads as the power comes on with `memory`.
fn told(memory: Memory) -> Vec<String> {
    let suite = Suite::remembering(c172s("N642SP"), memory);
    let messages = suite.alerts.messages.into_iter();
    messages.map(|message| message.text).collect()
}

/// Where a part stands in the file, its name for the crew, and how a memory goes without it.
type Part = (&'static str, &'static str, fn(&mut Memory));

fn planned(memory: &mut Memory) -> &mut PlanMemory {
    memory.plans.as_mut().unwrap()
}

const PARTS: [Part; 18] = [
    ("/settings", "settings", |memory| memory.settings = None),
    ("/plans/own", "flight plans", |memory| {
        planned(memory).own = None;
    }),
    ("/plans/navigator", "flight plans", |memory| {
        planned(memory).navigator = None;
    }),
    ("/plans/stored", "flight plans", |memory| {
        planned(memory).stored = None;
    }),
    ("/plans/user_points", "waypoints", |memory| {
        planned(memory).user_points = None;
    }),
    ("/plans/recent", "waypoints", |memory| {
        planned(memory).recent = None;
    }),
    ("/plans/source", "settings", |memory| {
        planned(memory).source = None;
    }),
    ("/plans/crossfill", "settings", |memory| {
        planned(memory).crossfill = None;
    }),
    ("/plans/scale", "settings", |memory| {
        planned(memory).scale = None;
    }),
    ("/plans/transition", "settings", |memory| {
        planned(memory).transition = None;
    }),
    ("/plans/widest", "settings", |memory| {
        planned(memory).widest = None;
    }),
    ("/radios", "radios", |memory| memory.radios = None),
    ("/load", "weight and balance", |memory| memory.load = None),
    ("/engine", "fuel and hours", |memory| memory.engine = None),
    ("/tanks", "fuel and hours", |memory| memory.tanks = None),
    ("/logs", "logs", |memory| memory.logs = None),
    ("/proximity", "waypoints", |memory| memory.proximity = None),
    ("/vertical_messages", "settings", |memory| {
        memory.vertical_messages = None;
    }),
];

#[test]
fn each_part_that_cannot_be_read_is_lost_alone() {
    let whole = flown();
    let file = serde_json::to_value(&whole).unwrap();
    let plans = file["plans"].as_object().unwrap().len();
    let parts = file.as_object().unwrap().len() - 1 + plans;
    assert_eq!(parts, PARTS.len(), "a part is not tried here");
    for (place, name, without) in PARTS {
        let folder = tempfile::tempdir().unwrap();
        let mut broken = file.clone();
        *broken.pointer_mut(place).unwrap() = json!({ "shape": "of another software" });
        let text = serde_json::to_vec(&broken).unwrap();
        let memory = read(folder.path(), &text);
        let mut rest = whole.clone();
        without(&mut rest);
        assert_eq!(memory, rest, "{place}");
        let message = format!("Data Lost - Pilot stored data was lost: {name}. Recheck settings.");
        assert_eq!(told(memory), [message], "{place}");
        let aside = std::fs::read(folder.path().join("memory.unusable.json"));
        assert_eq!(aside.unwrap(), text, "{place}");
    }
}

#[test]
fn of_a_file_that_is_cut_off_all_that_came_before_the_cut_is_kept() {
    let whole = flown();
    let text = serde_json::to_vec(&whole).unwrap();
    let cut = |name: &str| {
        let name = format!("\"{name}\":");
        let mut places = text.windows(name.len());
        places.position(|place| place == name.as_bytes()).unwrap() + name.len() + 5
    };
    let folder = tempfile::tempdir().unwrap();
    let memory = read(folder.path(), &text[..cut("radios")]);
    let before = Memory {
        settings: whole.settings.clone(),
        plans: whole.plans.clone(),
        ..Memory::default()
    };
    assert_eq!(memory, before);
    let message = "Data Lost - Pilot stored data was lost: waypoints, settings, radios, fuel and hours, \
        weight and balance, logs. Recheck settings.";
    assert_eq!(told(memory), [message]);

    let memory = read(folder.path(), &text[..cut("logs")]);
    let after = Memory {
        logs: None,
        proximity: None,
        vertical_messages: None,
        ..whole.clone()
    };
    assert_eq!(memory, after);
    // Wherever it ends, nothing is made up.
    let kept = serde_json::to_value(&whole).unwrap();
    for part in 1..40 {
        let memory = read(folder.path(), &text[..text.len() * part / 40]);
        let memory = serde_json::to_value(&memory).unwrap();
        for (name, value) in memory.as_object().unwrap() {
            assert!(*value == Value::Null || *value == kept[name], "{name}");
        }
    }
}

#[test]
fn with_nothing_in_the_file_all_is_lost_and_the_next_memory_is_whole() {
    for text in [
        "",
        " ",
        "1",
        "null",
        "[]",
        "{}",
        "{\"settings\": 1}",
        "\0\0",
    ] {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(read(folder.path(), text.as_bytes()), Memory::default());
        let aside = folder.path().join("memory.unusable.json");
        assert_eq!(std::fs::read_to_string(aside).unwrap(), text);
        assert_eq!(told(Memory::default()).len(), 1);

        let mut unit = Unit::on(folder.path());
        assert_eq!(unit.storage.memory_blocking(), None, "it was put aside");
        unit.go_on();
        let next = unit.storage.memory_blocking().unwrap();
        assert_eq!(told(next), [""; 0], "{text}");
    }
}

#[test]
fn that_all_is_lost_is_told_once_and_waits_until_the_crew_has_read_it() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("memory.json"), "{\"settings\": 1}").unwrap();
    let mut unit = Unit::on(folder.path());
    let memory = unit.storage.memory_blocking().unwrap();
    unit.flier.suite = Suite::remembering(c172s("N642SP"), memory);
    let told = |unit: &Unit| -> Vec<String> {
        let messages = unit.flier.suite.alerts.messages.iter();
        let texts = messages.map(|message| message.text.clone());
        texts.filter(|text| text.starts_with("Data Lost")).collect()
    };
    let all = "Data Lost - Pilot stored data was lost: flight plans, waypoints, settings, radios, \
        fuel and hours, weight and balance, logs. Recheck settings.";
    unit.go_on();
    assert_eq!(told(&unit), [all]);
    unit.flier.fly(120.0);
    unit.go_on();
    assert_eq!(told(&unit), [all]);
    let read = Command::Alert(AlertCommand::SeeMessages);
    unit.flier.ask(read).unwrap();
    unit.flier.fly(60.0);
    unit.go_on();
    assert_eq!(told(&unit), [""; 0]);
}

/// The new memory stands on the disk at once, not when something changes the next time.
#[test]
fn what_is_left_is_written_down_as_the_avionics_come_on() {
    let folder = tempfile::tempdir().unwrap();
    let mut file = serde_json::to_value(flown()).unwrap();
    file["logs"] = Value::Null;
    std::fs::write(folder.path().join("memory.json"), file.to_string()).unwrap();
    let mut storage = Storage::open_blocking(folder.path()).unwrap();
    let suite = Suite::remembering(c172s("N642SP"), storage.memory_blocking().unwrap());
    storage.powered_on(&suite);
    storage.step_blocking(&suite);
    let mut again = Storage::open_blocking(folder.path()).unwrap();
    assert_eq!(again.memory_blocking(), Some(suite.memory()));
}

/// A file of an older build must be read by a newer one. When this fails, the names, the order
/// or the shape of what is remembered have changed: see that old files are still read, and
/// write the new text into the file.
#[test]
fn the_file_is_written_as_it_was_before() {
    let mut suite = Suite::new(c172s("N642SP"));
    let place = |name| Box::new(point(name, PointKind::User, 0.0, 0.0));
    for command in [
        Command::Plan(PlanCommand::User(UserCommand::Store(place("DOCK")))),
        Command::Plan(PlanCommand::Edit(PlanEdit::Insert(0, place("PIER")))),
        Command::Plan(PlanCommand::Stored(StoredCommand::Save(None))),
        Command::Proximity(ProximityCommand::Add(place("ROCK"))),
    ] {
        suite.command(command, &EmptyNavDb).unwrap();
    }
    let memory = suite.memory();
    let written = serde_json::to_string_pretty(&memory).unwrap();
    let before = include_str!("memory.json");
    for (now, before) in written.lines().zip(before.lines()) {
        assert_eq!(now, before);
    }
    assert_eq!(written, before.trim_end());
    assert_eq!(serde_json::from_str::<Memory>(before).unwrap(), memory);
}

/// A leg without the time at which the crew is cleared on is one without a clearance.
#[test]
fn a_file_without_the_time_of_a_clearance_is_read() {
    let now = include_str!("memory.json");
    let older = now.replace(",\n            \"cleared_s\": null", "");
    assert_ne!(older, now);
    let read = |text| serde_json::from_str::<Memory>(text).unwrap();
    assert_eq!(read(&older), read(now));
}

#[test]
fn a_file_without_data_logging_defaults_to_enabled() {
    let now = include_str!("memory.json");
    let older = now.replace(",\n    \"data_logging\": true", "");
    assert_ne!(older, now);
    let read = |text| serde_json::from_str::<Memory>(text).unwrap();
    assert_eq!(read(&older), read(now));
}

/// A panel whose memory does not say who is on the intercom has the crew on it, as a new one has.
/// Nor need it say what is heard of what is plugged into the panel, that a beacon is silenced, or
/// what the keys do that are held and the knob. It may tell how often the recording was asked for.
#[test]
fn a_file_without_who_is_on_the_intercom_is_read() {
    let now = include_str!("memory.json");
    let places =
        ",\n      \"on_intercom\": [\n        true,\n        true,\n        false\n      ]";
    let silenced = ",\n      \"marker_muted\": null";
    let plugged_in = ",\n      \"telephone_heard\": false,\n      \"music_heard\": [\n        \
                      false,\n        false\n      ]";
    let address = ",\n      \"passenger_address\": false";
    let passenger = ",\n      \"copilot_is_passenger\": false";
    let gives_way = ",\n      \"telephone_gives_way\": false,\n      \"music_gives_way\": [\n        \
                     false,\n        false\n      ]";
    let recorder = "\"recorder\": {\n        \"playing\": null,\n        \"beeps\": 0\n      }";
    let (_, after) = now.split_once(recorder).unwrap();
    let (by_knob, _) = after.split_once("\n    },\n    \"transponder\"").unwrap();
    let held = [address, passenger, gives_way, by_knob];
    for lacks in [
        vec![by_knob],
        held.to_vec(),
        [&held[..], &[places]].concat(),
        [&held[..], &[places, silenced, plugged_in]].concat(),
    ] {
        let mut older = now.replace(recorder, "\"played\": 3");
        for it in lacks {
            assert!(older.contains(it), "{it}");
            older = older.replace(it, "");
        }
        let folder = tempfile::tempdir().unwrap();
        let memory = read(folder.path(), older.as_bytes());
        assert_eq!(memory, serde_json::from_str(now).unwrap());
        assert_eq!(told(memory), [""; 0]);
    }
}
