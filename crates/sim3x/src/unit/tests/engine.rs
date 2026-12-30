//! The engine strip, its page, the fuel computer and the crew alerts.

mod described;
mod leaning;
mod pointers;
mod ranges;
mod shapes;

use sim_glass::{Lost, Rect, Theme};

use sim3x_avionics::command::{Command, Setting};
use sim3x_avionics::sensed::{EngineSensors, Sensed};
use sim3x_avionics::suite::afcs::AfcsKey;
use sim3x_avionics::suite::engine::{EngineCommand, EngineMonitor};
use sim3x_avionics::suite::settings::{DataField, FuelField, FuelUsedReset};

use super::crew::Crew;
use super::painted::{Mark, Shape};
use super::setup::choose;
use crate::unit::Key;
use crate::unit::act::{Act, Entry, KeyCap, NumberFor, Page, Popup, Setup, Tabs, Tool};
use crate::unit::fields::value;

fn on_page(tab: usize) -> Crew {
    let mut crew = Crew::aboard();
    crew.unit.state.show(Page::Engine);
    crew.unit.state.tabs.insert(Tabs::Engine, tab);
    crew.pass(0.2);
    crew
}

fn exhaust(sensed: &mut Sensed, egt_f: [f64; 4]) {
    sensed.engine.egt_f = egt_f.map(Some);
}

#[test]
fn the_fuel_is_set_by_the_gallon_and_typed() {
    let mut crew = on_page(1);
    let remaining = |crew: &Crew| crew.flier.suite.engine.fuel_remaining().unwrap();
    let before = remaining(&crew);
    let nudge = |act: &Act, more: bool, now: f64| match act {
        Act::Send(Command::Engine(EngineCommand::FuelRemaining(gal))) => (*gal > now) == more,
        _ => false,
    };
    let [less, more] = [false, true].map(|more| crew.place(|act| nudge(act, more, before)));
    assert!(
        less.unwrap().x < more.unwrap().x,
        "as the signs on them say"
    );
    crew.tap_on(|act| nudge(act, false, before));
    crew.tap_on(|act| nudge(act, false, before - 1.0));
    crew.tap_on(|act| nudge(act, true, before - 2.0));
    assert!((remaining(&crew) - before + 1.0).abs() < 0.05);
    crew.tap(&Act::Enter(Entry::Number(NumberFor::FuelRemaining)));
    crew.enter("30");
    assert!((remaining(&crew) - 30.0).abs() < 0.05);

    let used = |crew: &Crew| crew.flier.suite.engine.fuel_used().unwrap();
    let before = used(&crew);
    let turn = |act: &Act, more: bool, now: f64| match act {
        Act::Send(Command::Engine(EngineCommand::FuelUsed(gal))) => (*gal > now) == more,
        _ => false,
    };
    crew.tap_on(|act| turn(act, true, before));
    crew.tap_on(|act| turn(act, true, before + 1.0));
    assert!((used(&crew) - before - 2.0).abs() < 0.05);
    crew.tap_on(|act| turn(act, false, before + 2.0));
    assert!((used(&crew) - before - 1.0).abs() < 0.05);
    crew.tap(&Act::Send(Command::Engine(EngineCommand::ResetUsed)));
    assert!(used(&crew) < 0.05);
}

#[test]
fn counts_that_miss_what_was_burnt_have_dashes_until_the_crew_sets_them() {
    let mut crew = on_page(1);
    let missing = |crew: &Crew| {
        let words = crew.words("___");
        crew.unit
            .hits
            .iter()
            .filter(|hit| {
                matches!(
                    hit.action,
                    Act::Enter(Entry::Number(
                        NumberFor::FuelRemaining | NumberFor::FuelUsed
                    ))
                ) && words.iter().any(|word| hit.rect.contains(word.middle()))
            })
            .count()
    };
    assert_eq!(missing(&crew), 0);
    assert!(crew.flier.failures.switch("probe-fuel-flow", true));
    crew.pass(3.0);
    assert_eq!(missing(&crew), 2, "remaining and used");
    assert!(crew.flier.failures.switch("probe-fuel-flow", false));
    crew.pass(3.0);
    assert_eq!(missing(&crew), 2);
    crew.tap(&Act::Enter(Entry::Number(NumberFor::FuelRemaining)));
    crew.enter("30");
    assert_eq!(missing(&crew), 1);
    crew.tap(&Act::Send(Command::Engine(EngineCommand::ResetUsed)));
    assert_eq!(missing(&crew), 0);
}

#[test]
fn a_preset_amount_of_fuel_is_taken_with_enter() {
    let mut crew = on_page(1);
    let remaining = |crew: &Crew| crew.flier.suite.engine.fuel_remaining().unwrap();
    let (full, tabs) = {
        let aircraft = &crew.flier.suite.aircraft;
        (aircraft.fuel_capacity_gal, aircraft.fuel_tabs_gal)
    };
    for gal in [tabs, full] {
        let before = remaining(&crew);
        let preset = Act::Fill(format!("{gal:.1}"));
        crew.tap_on(|act| matches!(act, Act::All(acts) if acts.contains(&preset)));
        assert!(matches!(crew.top(), Some(Popup::Pad(_))));
        assert!(crew.lettered(&format!("{gal:.1}")) > 0);
        assert!((remaining(&crew) - before).abs() < 0.05, "not before ENTER");
        crew.tap(&Act::Key(KeyCap::Enter));
        assert_eq!(crew.top(), None);
        assert!((remaining(&crew) - gal).abs() < 0.05);
    }
    // The button that makes the amount used zero stands beside that amount.
    let place = |crew: &Crew, act: &Act| crew.place(|other| other == act).unwrap();
    let used = place(&crew, &Act::Enter(Entry::Number(NumberFor::FuelUsed)));
    let reset = Act::Send(Command::Engine(EngineCommand::ResetUsed));
    let reset = place(&crew, &reset);
    assert!((used.y - reset.y).abs() < 1.0 && reset.x > used.x);
}

/// The plates that hide what lost its sensor.
fn lost(crew: &Crew) -> Vec<Mark> {
    let marks = crew.painted().into_iter();
    marks
        .filter(|mark| mark.colour == Lost::GAUGE.over(Theme::BLACK))
        .collect()
}

#[test]
fn a_gauge_that_lost_its_sensor_is_crossed_on_dark_red_beside_its_name() {
    let mut crew = Crew::aboard();
    assert!(lost(&crew).is_empty());
    crew.flier.fault = |sensed| sensed.engine = EngineSensors::default();
    crew.pass(0.2);
    // Two round gauges, five bars, the bar of the tanks in two halves, and the volts.
    let plates = lost(&crew);
    assert_eq!(plates.len(), 2 + 5 + 2 + 1);
    for (name, covered) in [
        ("MAN IN", true),
        ("RPM", true),
        ("FUEL GPH", false),
        ("OIL PSI", false),
        ("FUEL QTY", false),
        ("VOLTS", false),
    ] {
        let word = crew.words(name)[0].clone();
        assert_eq!(word.colour, Theme::WHITE);
        let over = plates.iter().any(|plate| plate.covers(word.at[0]));
        assert_eq!(over, covered, "{name}");
    }
    // Every one of them has its cross.
    let strokes = crew.painted_in(Rect::new(0.0, 60.0, 158.0, 690.0), Theme::RED);
    let strokes = strokes.iter().filter(|mark| mark.shape == Shape::Stroke);
    assert!(strokes.count() >= plates.len() * 2);
}

#[test]
fn the_engine_page_crosses_what_it_has_no_value_for() {
    let mut crew = on_page(0);
    let strip = |crew: &Crew| {
        let plates = lost(crew).into_iter();
        plates.filter(|plate| plate.at[0].x < 158.0).count()
    };
    assert!(lost(&crew).is_empty());
    crew.flier.fault = |sensed| {
        sensed.engine.fuel_right_gal = None;
        sensed.engine.cht_f[2] = None;
        sensed.engine.egt_f[1] = None;
        sensed.engine.flaps_deg = None;
        sensed.engine.amps = None;
    };
    crew.pass(0.2);
    // A tank, a head, the column and the figure of an exhaust, the flaps and the amperes.
    assert_eq!(lost(&crew).len() - strip(&crew), 6);
    assert_eq!(strip(&crew), 1, "the tank alone");
}

#[test]
fn what_the_fuel_is_good_for_stands_beside_it() {
    let crew = on_page(1);
    let suite = &crew.flier.suite;
    let sensors = &suite.sensed.engine;
    let hours = suite.engine.endurance_h(sensors).unwrap();
    let range = hours * suite.flight.tas_kt.unwrap();
    assert_eq!(crew.lettered(&format!("{range:.0}")), 1, "{range}");
}

#[test]
fn the_fuel_economy_is_in_statute_miles_on_the_page_and_in_the_field() {
    let mut crew = on_page(1);
    type Flow = fn(&mut Sensed);
    let flows: [(Flow, &str); 2] = [
        (|sensed| sensed.engine.fuel_flow_gph = Some(10.0), "13.8"),
        // On so little fuel the figure would say nothing.
        (|sensed| sensed.engine.fuel_flow_gph = Some(0.4), "___"),
    ];
    for (flow, wanted) in flows {
        crew.flier.fault = flow;
        crew.pass(0.2);
        crew.flier
            .suite
            .sensed
            .gps
            .as_mut()
            .unwrap()
            .ground_speed_kt = 120.0;
        crew.look();
        let field = value(&crew.flier.suite, DataField::Fuel(FuelField::Economy));
        assert_eq!((field.text.as_str(), field.unit), (wanted, "MPG"));
        assert_eq!(crew.lettered("MPG"), 1);
        assert!(crew.lettered(wanted) >= 1, "{wanted}");
    }
}

#[test]
fn the_fuel_over_the_destination_is_known_once_the_crew_told_what_is_in_the_tanks() {
    let mut crew = Crew::aboard();
    let shown = |crew: &Crew| {
        let field = DataField::Fuel(FuelField::OverDestination);
        value(&crew.flier.suite, field).text
    };
    assert!(shown(&crew).parse::<f64>().is_ok(), "{}", shown(&crew));
    crew.flier.suite.engine = EngineMonitor::default();
    crew.pass(0.5);
    assert_eq!(shown(&crew), "___");
}

#[test]
fn the_fuel_timer_counts_minutes_and_seconds_since_the_last_reminder() {
    let mut crew = Crew::aboard();
    let mut bar = crew.flier.suite.settings.data_bar.clone();
    bar.fields[0] = DataField::Fuel(FuelField::TankTimer);
    crew.flier.send(Command::Set(Setting::DataBar(bar)));
    let mut alarms = crew.flier.suite.settings.alarms;
    alarms.fuel_tank_min = Some(5);
    crew.flier.send(Command::Set(Setting::Alarms(alarms)));
    let written = |crew: &Crew| {
        let seconds = crew.flier.suite.tanks.elapsed_s as u64;
        (seconds, format!("{:02}:{:02}", seconds / 60, seconds % 60))
    };
    let (begun, _) = written(&crew);
    crew.pass(130.0);
    let (seconds, text) = written(&crew);
    assert!((begun + 129..=begun + 131).contains(&seconds));
    assert!(crew.lettered(&text) > 0, "{text}");
    crew.pass(180.0);
    let (seconds, text) = written(&crew);
    assert!(seconds < 60, "it began again with the reminder: {text}");
    assert!(crew.lettered(&text) > 0, "{text}");
}

#[test]
fn the_flow_is_calibrated_from_the_menu_by_percent() {
    let mut crew = on_page(1);
    crew.key(Key::Menu);
    crew.tap_on(|act| match act {
        Act::Instead(popup) | Act::Open(popup) => *popup == Popup::Tool(Tool::FlowCalibration),
        _ => false,
    });
    let flow = |crew: &Crew| {
        let suite = &crew.flier.suite;
        suite.engine.flow_gph(&suite.sensed.engine).unwrap()
    };
    let before = flow(&crew);
    crew.tap(&Act::Enter(Entry::Number(NumberFor::FlowAdjustment)));
    crew.enter("10");
    assert!((flow(&crew) / before - 1.1).abs() < 0.02);
    assert!(crew.lettered("+10.0%") > 0);
    crew.tap(&Act::Enter(Entry::Number(NumberFor::FlowAdjustment)));
    crew.enter("0");
    assert_eq!((crew.lettered("0.0%"), crew.lettered("+0.0%")), (1, 0));
    crew.tap(&Act::Enter(Entry::Number(NumberFor::FlowAdjustment)));
    crew.enter("10");
    // More than the sensor can be wrong by is refused, and says what is not.
    crew.tap(&Act::Enter(Entry::Number(NumberFor::FlowAdjustment)));
    crew.enter("300");
    assert!(crew.unit.state.refused.is_some());
    assert!((flow(&crew) / before - 1.1).abs() < 0.02);
}

#[test]
fn lean_assist_tells_how_far_each_cylinder_is_from_its_peak() {
    let mut crew = on_page(0);
    crew.tap(&Act::Send(Command::Engine(EngineCommand::LeanAssist(true))));
    crew.pass(1.0);
    crew.flier.fault = |sensed| exhaust(sensed, [1_440.0, 1_470.0, 1_455.0, 1_430.0]);
    crew.pass(4.0);
    crew.flier.fault = |sensed| exhaust(sensed, [1_410.0, 1_425.0, 1_435.0, 1_408.0]);
    crew.pass(4.0);
    // On the page and, for the cylinder nearest to its peak, on the strip.
    assert_eq!(crew.lettered("-20"), 2);
    assert_eq!((crew.lettered("-30"), crew.lettered("-45")), (1, 1));
    // Enriched, it goes over the peak it had found.
    crew.flier.fault = |sensed| exhaust(sensed, [1_452.0, 1_425.0, 1_435.0, 1_408.0]);
    crew.pass(1.0);
    assert!(crew.lettered("+12") > 0);
}

#[test]
fn what_no_sensor_gives_is_crossed_out() {
    let mut crew = on_page(0);
    let whole = crew.scene_bytes();
    assert_eq!(crew.lettered("28.1"), 2, "on the strip and on the page");
    crew.flier.fault = |sensed| sensed.engine.volts = None;
    crew.pass(1.0);
    assert_eq!(crew.lettered("28.1"), 0);
    assert_ne!(crew.scene_bytes(), whole);
}

#[test]
fn a_value_in_the_red_flashes() {
    let mut crew = on_page(0);
    crew.flier.fault = |sensed| sensed.engine.volts = Some(23.0);
    crew.pass(1.0);
    // On the page the figure goes away in between; on the strip only its plate does.
    let mut seen = [0_usize; 2];
    for _ in 0..20 {
        crew.pass(0.1);
        let on_page = crew.lettered("23.0").checked_sub(1).unwrap();
        seen[on_page] += 1;
    }
    assert!(seen[0] > 3 && seen[1] > 3, "{seen:?}");
}

#[test]
fn the_hours_stand_at_the_foot_of_the_page() {
    let crew = on_page(0);
    let engine = &crew.flier.suite.engine;
    for hours in [
        format!("Engine Hours {:.1}", engine.tach_h),
        format!("Total Hours {:.1}", engine.total_h),
    ] {
        assert_eq!(crew.lettered(&hours), 1, "{hours}");
    }
}

#[test]
fn alerts_that_find_no_room_are_read_in_a_window() {
    let mut crew = Crew::aboard();
    crew.flier.send(Command::Afcs(AfcsKey::Protection(false)));
    crew.flier.fault = |sensed| {
        let engine = &mut sensed.engine;
        engine.oil_psi = Some(12.0);
        engine.oil_f = Some(249.0);
        engine.volts = Some(23.0);
        engine.fuel_left_gal = Some(3.0);
        engine.fuel_right_gal = Some(2.0);
    };
    crew.pass(3.0);
    let every = Popup::Tool(Tool::CrewAlerts);
    let from_the_instruments = |act: &Act| match act {
        Act::All(acts) => acts.contains(&Act::Open(every.clone())),
        _ => false,
    };
    assert_eq!(crew.flier.suite.alerts.crew.len(), 6);
    assert!(!crew.offers(from_the_instruments), "all of them fit");
    crew.flier.fault = |sensed| {
        let engine = &mut sensed.engine;
        engine.oil_psi = Some(12.0);
        engine.oil_f = Some(249.0);
        engine.volts = Some(23.0);
        engine.fuel_left_gal = Some(3.0);
        engine.fuel_right_gal = Some(2.0);
        sensed.attitude = None;
        sensed.air = None;
    };
    crew.pass(3.0);
    let alerts = crew.flier.suite.alerts.crew.clone();
    assert_eq!(alerts.len(), 9, "{alerts:?}");
    let last = &alerts[7].text;
    assert_eq!(crew.lettered(last), 0, "{last}");
    crew.tap_on(from_the_instruments);
    assert_eq!(crew.top(), Some(&every));
    let alerts = &crew.flier.suite.alerts.crew;
    assert!(alerts.iter().all(|alert| alert.acknowledged));
    for alert in alerts {
        assert!(crew.lettered(&alert.text) > 0, "{}", alert.text);
    }
    // The tools lead to the same window.
    crew.key(Key::Back);
    crew.open(Popup::Tool(Tool::More));
    crew.tap(&Act::Open(every.clone()));
    assert_eq!(crew.top(), Some(&every));
}

#[test]
fn the_attitude_tells_how_far_its_reference_has_aligned() {
    let mut crew = Crew::aboard();
    crew.flier.fault = |sensed| {
        sensed.attitude = None;
        sensed.aligning = Some(0.4);
    };
    crew.pass(0.5);
    let said = ["ALIGNING", "KEEP WINGS LEVEL"].map(|words| crew.lettered(words));
    assert_eq!(said, [1, 1]);
    crew.flier.fault = |sensed| sensed.attitude = None;
    crew.pass(0.5);
    assert_eq!(crew.lettered("ALIGNING"), 0, "it has failed");
    crew.flier.fault = |_| {};
    crew.pass(0.5);
    assert_eq!(crew.lettered("ALIGNING"), 0);
}

#[test]
fn the_crew_chooses_what_resets_the_fuel_used() {
    let mut crew = Crew::aboard();
    let reset = |crew: &Crew| crew.flier.suite.settings.engine.fuel_used_reset;
    crew.open(Popup::MainMenu);
    crew.tap(&Act::Open(Popup::SetupMenu));
    crew.tap(&Act::Open(Popup::Setup(Setup::Engine)));
    assert_eq!(reset(&crew), FuelUsedReset::Manual);
    choose(&mut crew, "Fuel Used Reset", "Auto");
    assert_eq!(reset(&crew), FuelUsedReset::Auto);
    choose(&mut crew, "Fuel Used Reset", "Manual");
    assert_eq!(reset(&crew), FuelUsedReset::Manual);
}

/// Page 89 and its figures: the hours and minutes that the fuel lasts, and the power as a
/// share of what the engine is rated for.
#[test]
fn the_endurance_is_told_in_hours_and_minutes_and_the_power_in_percent() {
    let mut crew = on_page(1);
    crew.flier.fault = |sensed| sensed.engine.fuel_flow_gph = Some(8.0);
    crew.tap(&Act::Enter(Entry::Number(NumberFor::FuelRemaining)));
    crew.enter("30");
    // Thirty gallons at eight an hour are three hours and three quarters, less what was used
    // since they were typed in.
    assert_eq!(crew.lettered("3:45") + crew.lettered("3:44"), 1);
    crew.flier.fault = |sensed| {
        sensed.engine.fuel_flow_gph = Some(9.0);
        sensed.engine.rpm = Some(2_430.0);
        sensed.engine.manifold_inhg = Some(28.6);
    };
    crew.tap(&Act::Enter(Entry::Number(NumberFor::FuelRemaining)));
    crew.enter("10");
    assert_eq!(crew.lettered("1:06") + crew.lettered("1:07"), 1);
    // At nine tenths of the rated speed and with all the pressure of the air there is.
    crew.unit.state.tabs.insert(Tabs::Engine, 0);
    crew.pass(0.3);
    let name = crew.words("Power")[0].middle();
    let row = Rect::new(name.x, name.y - 4.0, 300.0, 8.0);
    let figures = crew.words("90");
    assert!(figures.iter().any(|word| row.contains(word.at[0])));
    assert!(crew.words("%").iter().any(|word| row.contains(word.at[0])));
}

/// The two figures on page 88.
#[test]
fn the_page_has_the_tabs_the_groups_and_the_gauges_of_the_figures() {
    let mut crew = on_page(0);
    let tab = |index| move |act: &Act| *act == Act::Tab(Tabs::Engine, index);
    assert!(crew.is_called(tab(0), "Main") && crew.is_called(tab(1), "Fuel Calculator"));
    let page = Rect::new(660.0, 60.0, 620.0, 660.0);
    let there = |crew: &Crew, name: &str| {
        let words = crew.words(name);
        let mut places = words
            .iter()
            .map(Mark::middle)
            .filter(|at| page.contains(*at));
        places.next().map(|at| at.x)
    };
    let across = ["Temperature", "Fuel", "Electrical"].map(|name| there(&crew, name).unwrap());
    assert!(across.is_sorted(), "{across:?}");
    let across = ["CHT", "PSI", "VOLTS", "AMPS"].map(|name| there(&crew, name).unwrap());
    assert!(across.is_sorted(), "{across:?}");
    assert!(there(&crew, "Lean Assist").is_some());
    crew.tap_on(tab(1));
    let names = ["PSI", "Endurance", "Fuel Remaining"].map(|name| there(&crew, name).unwrap());
    assert!(names.is_sorted(), "{names:?}");
    for name in ["No-Wind Range", "Economy", "Fuel Used", "Reset"] {
        assert!(there(&crew, name).is_some(), "{name}");
    }
    assert!(there(&crew, "Lean Assist").is_none());
}
