//! What the units keep from flight to flight, and from one run of the program to the next.

mod plans;

use std::path::Path;

use avionics_memory::MemoryFile;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{Ident, NavPoint, PointKind};
use sim3x_avionics::suite::fms::{Catalog, CatalogPlan, FlightPlan, NavigatorCommand, PlanCommand};
use sim3x_avionics::suite::memory::Memory;
use sim3x_navigator::{
    Action, CourseScale, HomeKey, PlanKey, PlanTouch, PositionFormat, ReminderTouch, Reminders,
    TimeFormat, Touch, UtilityKey, UtilityTouch,
};
use sim3x_second_radio::VorInfo;
use sim3x_stack::Kept;

use super::*;

const NAMES: [&str; 4] = ["navigator", "second_radio", "transponder", "standby"];

/// Sets of every unit something that the display hears of it and something that it alone knows,
/// and runs the battery of the standby display down a little.
fn set(bench: &mut Bench) {
    dial(bench, "4271");
    press(bench, "transponder.vfr");
    dial(bench, "0363");
    radio(bench, RadioCommand::Swap(TunerId::Com(0)));
    turn(bench, "second_radio.tuning_large", 2);
    turn(bench, "second_radio.volume", -10);
    press(bench, "second_radio.menu");
    turn(bench, "second_radio.tuning_small", 1);
    press(bench, "second_radio.tuning_push");
    turn(bench, "navigator.tuning_large", 3);
    turn(bench, "navigator.volume", -5);
    remind(bench);
    turn(bench, "standby_display.setting", 5);
    for (stand, seconds) in [(0, 10.0), (1, 3.0)] {
        assert!(bench.work("elec.avionics", ControlWork::ToDetent(stand)));
        fly(bench, seconds);
    }
}

/// Has the navigator tell a message of the crew when its timer has run out.
fn remind(bench: &mut Bench) {
    let page = Touch::Utility(UtilityTouch::Key(UtilityKey::ScheduledMessages));
    let own = |touch| Touch::Utility(UtilityTouch::Reminder(touch));
    touch_all(
        bench,
        &[
            Touch::Home(HomeKey::Utilities),
            page,
            own(ReminderTouch::Create),
            own(ReminderTouch::Words),
            Touch::Sign('O'),
            Touch::Sign('K'),
            Touch::Enter,
            own(ReminderTouch::Timer),
            Touch::Digit(5),
            Touch::Digit(9),
            Touch::Enter,
            Touch::Enter,
        ],
    );
}

/// A flight in `folder` that has come to its end, and what its units kept.
fn flown(folder: &Path) -> Kept {
    let mut bench = n642sp(in_folder(folder));
    fly(&mut bench, 0.2);
    set(&mut bench);
    let kept = units(&bench).kept();
    bench.close();
    kept
}

/// The units as the next run of the program finds them, with the file in `folder` as `change`
/// leaves it.
fn next_run(folder: &Path, change: impl FnOnce(&mut Value)) -> Kept {
    let file = folder.join("units.json");
    let mut text = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    change(&mut text);
    std::fs::write(&file, text.to_string()).unwrap();
    units(&n642sp(in_folder(folder))).kept()
}

#[test]
fn the_units_keep_what_they_were_set_to_when_the_flight_begins_again() {
    let mut bench = n642sp(in_folder(tempfile::tempdir().unwrap().path()));
    fly(&mut bench, 0.2);
    set(&mut bench);
    let kept = units(&bench).kept();
    bench.restart().unwrap();
    assert_eq!(units(&bench).kept(), kept);
    fly(&mut bench, 0.2);
    assert_eq!(shown(&bench), tuned(&bench));
}

#[test]
fn the_next_run_of_the_program_finds_every_unit_as_it_was_left() {
    let folder = tempfile::tempdir().unwrap();
    let new = units(&n642sp(Options::default())).kept();
    let kept = flown(folder.path());
    let recent = |kept: &Kept| kept.navigator.unwrap().radios.com.lists.recent[0];
    assert_eq!((recent(&new), recent(&kept).is_some()), (None, true));
    let reminders = |kept: &Kept| kept.navigator.unwrap().reminders;
    assert_eq!(reminders(&new), Reminders::default());
    assert_ne!(reminders(&kept), Reminders::default());
    let [begun, set] = [&new, &kept].map(|kept| kept.second_radio.unwrap());
    assert_ne!(set.com.channels, begun.com.channels);
    assert_ne!(set.com.volume, begun.com.volume);
    assert_eq!(set.vor_info, VorInfo::To, "by its menu");
    let transponder = kept.transponder.unwrap();
    let codes = [transponder.code, transponder.before_visual];
    assert_eq!(codes.map(|code| code.get()), [0o0363, 0o4271]);
    let standby = kept.standby.unwrap();
    assert!(standby.charge < 1.0, "it ran on its battery");
    assert_ne!(standby.setting, new.standby.unwrap().setting);

    let mut again = n642sp(in_folder(folder.path()));
    assert_eq!(units(&again).kept(), kept);
    fly(&mut again, 0.2);
    assert_eq!(shown(&again), tuned(&again));
    assert_eq!(suite(&again).radios.transponder.code, 0o0363);
}

#[test]
fn a_damaged_entry_costs_that_unit_its_memory_and_nothing_else() {
    let whole = tempfile::tempdir().unwrap();
    let kept = serde_json::to_value(flown(whole.path())).unwrap();
    for name in NAMES {
        let left = [json!({ "shape": "of another software" }), Value::Null].map(|entry| {
            let folder = tempfile::tempdir().unwrap();
            for file in ["memory.json", "units.json"] {
                std::fs::copy(whole.path().join(file), folder.path().join(file)).unwrap();
            }
            let is_damaged = !entry.is_null();
            let left = next_run(folder.path(), |text| text[name] = entry);
            let aside = folder.path().join("units.unusable.json");
            assert_eq!(aside.exists(), is_damaged, "{name}");
            serde_json::to_value(left).unwrap()
        });
        assert_eq!(left[0], left[1], "{name} begins as one nobody knows of");
        for other in NAMES {
            let is_kept = left[0][other] == kept[other];
            assert_eq!(is_kept, other != name, "{other} without {name}");
        }
    }
}

/// What a file with `text` gives, which has to be all of it. It is written again as `anew`.
fn read_and_written<T>(name: &str, text: &str, anew: &str) -> T
where
    T: Serialize + DeserializeOwned + Default + Clone + PartialEq,
{
    let [old, new] = [(); 2].map(|()| tempfile::tempdir().unwrap());
    let path = |folder: &Path| folder.join(name).with_extension("json");
    std::fs::write(path(old.path()), text).unwrap();
    let read = MemoryFile::<T>::in_folder(old.path(), name).read_blocking();
    let read = read.unwrap();
    assert!(read.damage.is_none() && read.lost.is_empty(), "{name}");
    let mut written = MemoryFile::in_folder(new.path(), name);
    written.keep_blocking(read.memory.clone()).unwrap();
    let written = std::fs::read_to_string(path(new.path())).unwrap();
    assert_eq!(written, anew, "{name}");
    read.memory
}

/// `text` with more behind each of these places, of which it has one.
fn joined(text: &str, joins: &[(&str, &str)]) -> String {
    joins
        .iter()
        .fold(text.to_owned(), |written, (before, more)| {
            assert_eq!(text.matches(before).count(), 1, "{before}");
            written.replace(before, &format!("{before}{more}"))
        })
}

/// How the map of a new navigator is set up, as a file has it.
const MAP: &str = concat!(
    "{\"own\":{\"orientation\":\"Track\",\"north_up_from\":\"Nm40\",",
    "\"visual_selector\":\"Nm10\",\"zooms_itself\":true,\"zooms_within\":[\"Nm1p5\",",
    "\"Nm25\"],\"vector\":\"Seconds60\",\"constraints\":\"SelectedAndActive\",",
    "\"ring\":true,\"fuel_ring\":false,\"reserve\":\"Minutes45\",\"topo_scale\":false,",
    "\"obstacles\":\"Nm5\",\"wires\":\"Nm1p5\",\"altitude_arc\":true},",
    "\"aviation\":{\"airports\":\"Nm25\",\"heliports\":true,\"taxiways\":\"Nm1\",",
    "\"extensions\":\"Nm5\",\"intersections\":\"Nm4\",\"beacons\":\"Nm5\",",
    "\"vors\":\"Nm10\",\"visual_points\":\"Nm4\",\"own\":\"Nm5\",\"airspace\":\"Normal\",",
    "\"airways\":\"Nm25\",\"restrictions\":false},\"land\":{\"roads\":\"Normal\",",
    "\"cities\":\"Normal\",\"states\":true,\"water\":\"Normal\"},",
    "\"airspace\":{\"labels\":\"Nm25\",\"is_smart\":false,\"below\":\"All\",",
    "\"class_b\":\"Nm75\",\"class_c\":\"Nm15\",\"class_d\":\"Nm10\",",
    "\"restricted\":\"Nm100\",\"military\":\"Nm15\",\"other\":\"Nm100\"},",
    "\"traffic_setup\":{\"range\":\"Nm10\",\"mode\":\"All\"},",
    "\"weather_setup\":{\"metar\":true,\"lightning\":true,\"cloud_tops\":false,\"cell_movement\":false},",
    "\"topography\":true,\"airways\":\"Off\",\"terrain\":false,\"rain\":false,\"traffic\":false,\"declutter\":0,",
    "\"corners\":[{\"Data\":\"SatelliteHeight\"},{\"Data\":\"Track\"},",
    "{\"Data\":\"GroundSpeed\"},{\"Data\":\"Distance\"}]}",
);

/// Two files that a flight has left on a disk. When this fails, those of everybody who has flown
/// would be read in part or written in another shape.
#[test]
fn the_files_of_a_flight_long_ago_are_read_whole_and_written_alike() {
    let [memory, kept] = [
        include_str!("kept/memory.json"),
        include_str!("kept/units.json"),
    ];
    // Who is on the intercom, what the keys and the knob of the audio panel beside the display set,
    // and another weight of the empty aircraft than its papers have, is not in this file and joins
    // the others where it is written.
    let joins = [
        ("\"speaker\":false,", "\"passenger_address\":false,"),
        (
            "\"intercom_3d\":false,",
            concat!(
                "\"on_intercom\":[true,true,false],\"copilot_is_passenger\":false,",
                "\"marker_muted\":null,\"telephone_heard\":false,\"music_heard\":[false,false],",
                "\"telephone_gives_way\":false,\"music_gives_way\":[false,false],"
            ),
        ),
        (
            "\"played\":0",
            concat!(
                ",\"volumes\":{\"marker\":0.7,\"speaker\":1.0,\"auxiliary\":0.7,",
                "\"telephone\":0.7,\"music\":[0.7,0.7],\"squelch\":0.5},",
                "\"distribution\":{\"telephone\":[true,true,true],",
                "\"music\":[[true,true,true],[true,true,true]]},\"manual_squelch\":false"
            ),
        ),
        ("\"by_moment\":false", ",\"empty\":null"),
        ("\"since_s\":2.980000000000002}}", ",\"data_logging\":true"),
    ];
    // It tells how often the recording was asked for, and not what the recorder does.
    let recorder = "\"recorder\":{\"playing\":null,\"beeps\":0}";
    let written = joined(memory, &joins).replace("\"played\":0", recorder);
    read_and_written::<Memory>("memory", memory, &written);
    // Neither are what is set on the pages of the transponder, how the navigator brings the needle
    // to a localizer, whether it takes the plans of the display, the values on its page with the
    // guidance and beside its plan, its map, its timers, its descent and its messages at a time,
    // and what the second radio keeps besides what is there of it.
    let recent = format!(",\"recent\":[{}null]", "null,".repeat(19));
    let own = format!("{recent}{}", recent.replace("recent", "own"));
    let values = [
        "Distance",
        "DesiredTrack",
        "Bearing",
        "GroundSpeed",
        "Track",
        "Enroute",
    ];
    let values = values.map(|value| format!("{{\"Data\":\"{value}\"}}"));
    let columns = "\"plan_columns\":[\"DesiredTrack\",\"Distance\"]";
    let values = values.join(",");
    let guidance = format!(",\"navigation_fields\":[{values}],{columns},\"map\":{MAP}");
    let joins = [
        (
            "\"scale\":\"Auto\"",
            ",\"localizer\":\"Auto\",\"takes_plans\":null",
        ),
        ("\"field\":{\"Data\":\"Enroute\"}", guidance.as_str()),
        (
            "\"names_stations\":true",
            ",\"sidetone_linked\":false,\"sidetone_offset\":0",
        ),
        (
            "\"providers\":[true,true,true,true]}",
            concat!(
                ",\"timer\":{\"direction\":\"Up\",\"preset\":1800},",
                "\"trip\":{\"timer\":\"InAir\",\"departure\":\"PowerOn\"},",
                "\"descent\":{\"altitude_ft\":1000.0,\"reference\":\"Waypoint\",",
                "\"rate_fpm\":400.0,\"offset_nm\":4.0,\"side\":\"Before\",\"has_messages\":false},",
                "\"reminders\":[null,null,null,null,null,null,null,null,null,null]"
            ),
        ),
        ("\"mutes_music\":false}", own.as_str()),
        ("\"standby\":110300},\"volume\":0.7", recent.as_str()),
        (
            "\"vor_info\":\"To\",\"function\":\"Standby\"",
            concat!(
                ",\"course\":360,\"countdown\":60,\"choices\":{\"distance\":\"Nautical\",",
                "\"soft_keys\":[\"Find\",\"NavVolume\"],\"light\":0}"
            ),
        ),
        (
            "\"is_off_by_key\":false",
            concat!(
                ",\"pages\":{\"flight_ids\":[null,null,null,null],\"trip_s\":0.0,",
                "\"light_offset\":0,\"contrast_offset\":0,\"group\":0,\"pages\":[0,0,0,0]}"
            ),
        ),
    ];
    let read = read_and_written::<Kept>("units", kept, &joined(kept, &joins));
    let folder = tempfile::tempdir().unwrap();
    for (name, text) in [("memory.json", memory), ("units.json", kept)] {
        std::fs::write(folder.path().join(name), text).unwrap();
    }
    let mut bench = n642sp(in_folder(folder.path()));
    assert_eq!(units(&bench).kept(), read);
    let plans = units(&bench).stored_plans().unwrap();
    assert!(plans.plans().is_empty(), "nobody had a file of them");
    fly(&mut bench, 0.2);
    assert_eq!(suite(&bench).radios.transponder.code, 0o0363);
    let messages = suite(&bench).alerts.messages.iter();
    let lost = messages.filter(|message| message.text.starts_with("Data Lost"));
    assert_eq!(lost.count(), 0);
    for name in ["memory", "units"] {
        let aside = folder.path().join(name).with_extension("unusable.json");
        assert!(!aside.exists(), "{name}");
    }
}

/// Where a value stands in its list is not kept, so that the lists can be put in another order.
#[test]
fn what_was_chosen_from_a_list_is_read_by_its_name() {
    let kept = include_str!("kept/units.json");
    let chosen = [
        ("\"scale\":\"Auto\"", "\"scale\":\"One\""),
        ("\"time_format\":\"Utc\"", "\"time_format\":\"Local24\""),
        ("\"position\":\"Minutes\"", "\"position\":\"British\""),
    ];
    let text = chosen.iter().fold(kept.to_owned(), |text, (new, set)| {
        assert_eq!(text.matches(new).count(), 1, "{new}");
        text.replace(new, set)
    });
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("units.json"), text).unwrap();
    let kept = units(&n642sp(in_folder(folder.path()))).kept();
    let settings = kept.navigator.unwrap().settings;
    assert_eq!(settings.scale, CourseScale::One);
    assert_eq!(settings.time_format, TimeFormat::Local24);
    assert_eq!(settings.units.position, PositionFormat::British);
}

/// The names of the plans that the navigator keeps.
fn stored(bench: &Bench) -> Vec<String> {
    let plans = units(bench).stored_plans().unwrap().plans();
    plans.iter().map(CatalogPlan::name).collect()
}

/// A plan from one point to another.
fn between(ends: [&str; 2]) -> FlightPlan {
    let point = |(ident, latitude): (&str, f64)| {
        let at = LatLon::new(latitude, -75.0);
        NavPoint::new(Ident::new(ident).unwrap(), PointKind::Fix, at)
    };
    FlightPlan::through(ends.into_iter().zip([39.0, 40.0]).map(point))
}

/// The display flies a plan between these `ends`, and the crew has the navigator store it.
fn store(bench: &mut Bench, ends: [&str; 2]) {
    store_plan(bench, between(ends));
}

/// The same with a `plan`.
fn store_plan(bench: &mut Bench, plan: FlightPlan) {
    let fly_it = NavigatorCommand::Plan(PlanCommand::Replace(Box::new(plan)));
    let command = Command::Navigator(fly_it);
    deck_mut(bench).command(command).unwrap();
    fly(bench, 0.2);
    touch_all(
        bench,
        &[
            Touch::Home(HomeKey::FlightPlan),
            Touch::Plan(PlanTouch::Menu),
            Touch::Plan(PlanTouch::Key(PlanKey::Store)),
        ],
    );
}

fn touch_all(bench: &mut Bench, touches: &[Touch]) {
    for touch in touches {
        let unit = deck_mut(bench).units_mut().navigator_mut().unwrap();
        unit.act(Action::Touch(*touch)).unwrap();
        fly(bench, 0.2);
    }
}

/// Nobody switches off when the program is stopped from outside.
#[test]
fn what_the_units_keep_is_written_while_they_have_power() {
    let folder = tempfile::tempdir().unwrap();
    let mut bench = n642sp(in_folder(folder.path()));
    radio(&mut bench, RadioCommand::Code(0o4271));
    let mut plans = Catalog::default();
    plans.store(&between(["ALPHA", "BRAVO"])).unwrap();
    let units_beside = deck_mut(&mut bench).units_mut();
    units_beside.remember_plans(plans, &[]);
    bench.attend();
    let kept = units(&bench).kept();
    assert_eq!(kept.transponder.unwrap().code.get(), 0o4271);
    assert_eq!(next_run(folder.path(), |_| ()), kept);
    let again = n642sp(in_folder(folder.path()));
    assert_eq!(stored(&again), ["ALPHA / BRAVO"]);
}

/// A flight that begins with what was kept, taken back to its beginning, goes the same way.
#[test]
fn a_flight_with_what_was_kept_does_the_same_again() {
    let folder = tempfile::tempdir().unwrap();
    let kept = flown(folder.path());
    let mut bench = n642sp(in_folder(folder.path()));
    let mut fly_on = || {
        assert_eq!(units(&bench).kept(), kept);
        press(&mut bench, "second_radio.transfer");
        turn(&mut bench, "standby_display.setting", -2);
        turn(&mut bench, "navigator.tuning_small", 1);
        fly(&mut bench, 2.0);
        // What is written meanwhile is not what the flight goes back to.
        bench.attend();
        let after = (units(&bench).clone(), suite(&bench).clone());
        bench.rewind_fully().unwrap();
        after
    };
    let first = fly_on();
    assert_ne!(first.0.kept(), kept);
    assert!(fly_on() == first);
}

#[test]
fn a_flight_that_is_to_repeat_writes_nothing_of_the_units() {
    let mut bench = n642sp(Options::default());
    let begun = units(&bench).kept();
    set(&mut bench);
    bench.attend();
    bench.restart().unwrap();
    assert_eq!(units(&bench).kept(), begun);
}
