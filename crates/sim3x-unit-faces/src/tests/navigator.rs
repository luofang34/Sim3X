//! The screen of the navigator: every page that a finger reaches is drawn, and what is drawn as a
//! key is one.

mod air;
mod airspace;
mod airway;
mod along;
mod banner;
mod bench;
mod catalog;
mod checklists;
mod descent;
mod direct;
mod entered;
mod fields;
mod figures;
mod fuel_plan;
mod guidance;
mod hold;
mod info;
mod map;
mod measured;
mod nearest;
mod parallel;
mod picture;
mod planning;
mod plates;
mod prediction;
mod preview;
mod procedures;
mod refused;
mod reminders;
mod route;
mod slider;
mod sought;
mod system;
mod trip_plan;
mod user;
mod utilities;
mod walk;

use sim_glass::{Theme, TouchPhase, UnitFrame, pt};
use sim3x_navigator::{
    Action, AltitudeUnit, DistanceUnit, FindKey, HomeKey, Key, Knob, PageView, PlanView, Screen,
    Side, Touch,
};

use super::faces;
use super::ink::{Ink, Shape};
use crate::navigator::{PLACE, touched};
use crate::{NAVIGATOR, NavigatorFingers, OnMap, UnitFaces};
use bench::Bench;
use walk::{pages, touches};

/// Benches with something on their screens, and what the pictures of these are called.
type Shots = Vec<(String, Bench)>;

/// What the album shows: every page, and what else the columns can show. A bench is large: only
/// those of one kind are there at once.
fn benches() -> impl Iterator<Item = (String, Bench)> {
    const KINDS: &[fn() -> Shots] = &[
        pages,
        planning::shots,
        guidance::shots,
        fields::shots,
        figures::shots,
        info::shots,
        hold::shots,
        airway::shots,
        preview::shots,
        picture::shots,
        banner::shots,
        utilities::shots,
        air::shots,
        descent::shots,
        fuel_plan::shots,
        prediction::shots,
        trip_plan::shots,
        catalog::shots,
        checklists::shots,
        reminders::shots,
        user::shots,
        map::shots,
        columns,
    ];
    KINDS.iter().flat_map(|shots| shots())
}

/// The pictures of the album.
pub(super) fn shots(faces: &mut UnitFaces) -> Vec<(String, UnitFrame)> {
    benches()
        .map(|(name, bench)| (format!("navigator_{name}"), bench.picture(faces)))
        .collect()
}

/// What stands beside a page and under it.
fn columns() -> Shots {
    let shot = |name: &str, happens: fn(&mut Bench)| {
        let mut bench = Bench::new();
        happens(&mut bench);
        (name.to_owned(), bench)
    };
    vec![
        shot("sends", |bench| {
            bench.inputs.talks = true;
            bench.inputs.faults.fan = true;
            bench.wait(0.25);
        }),
        shot("volume", |bench| bench.act(Action::Turn(Knob::Volume, 3))),
        shot("radio_failed", |bench| {
            bench.inputs.faults.com.is_silent = true;
            bench.wait(0.25);
        }),
        shot("knob_held", |bench| {
            bench.act(Action::Down(Key::VolumeKnob))
        }),
        shot("not_available", |bench| {
            let map = Action::Touch(Touch::Home(HomeKey::Map));
            bench.act(map);
            let menu = Action::Touch(Touch::Map(sim3x_navigator::MapTouch::Menu));
            bench.act(menu);
            let setup = Action::Touch(Touch::Map(sim3x_navigator::MapTouch::Setup));
            bench.act(setup);
            let wires = Action::Touch(Touch::Map(sim3x_navigator::MapTouch::Item(
                sim3x_navigator::MapItem::Own(sim3x_navigator::OwnItem::Wires),
            )));
            bench.unit.act(wires).ok();
        }),
        shot("told", |bench| {
            bench.inputs.faults.fan = true;
            bench.inputs.faults.clock_battery = true;
            bench.wait(0.25);
            bench.act(Action::Touch(Touch::Messages));
        }),
    ]
    .into_iter()
    .chain(hazard_shots())
    .collect()
}

fn hazard_shots() -> Shots {
    let shot = |name: &str, happens: fn(&mut Bench)| {
        let mut bench = Bench::new();
        happens(&mut bench);
        (name.to_owned(), bench)
    };
    vec![
        shot("traffic", |bench| {
            use sim3x_navigator::{TrafficAlertKind, TrafficEntry, TrafficLink};
            bench.inputs.hazards.traffic_link = TrafficLink::Full;
            bench.inputs.hazards.traffic_count = 2;
            bench.inputs.hazards.traffic[0] = Some(TrafficEntry {
                ident: sim3x_navigator::Text::new("N123AB").unwrap(),
                bearing_deg: Some(45),
                distance_nm: 3.4,
                relative_ft: Some(500),
                climbing: Some(true),
                alert: TrafficAlertKind::Alert,
            });
            bench.inputs.hazards.traffic[1] = Some(TrafficEntry {
                ident: sim3x_navigator::Text::new("DAL412").unwrap(),
                bearing_deg: Some(210),
                distance_nm: 8.2,
                relative_ft: Some(-1200),
                climbing: Some(false),
                alert: TrafficAlertKind::Advisory,
            });
            bench.wait(0.25);
            bench.act(Action::Touch(Touch::Home(HomeKey::Traffic)));
        }),
        shot("terrain", |bench| {
            bench.inputs.hazards.terrain = sim3x_navigator::TerrainSummary {
                ground_ft: Some(820.0),
                above_ground_ft: Some(2180.0),
                alert: None,
                is_failed: false,
            };
            bench.inputs.safe.around = sim3x_lines::Height::new(2600.0).ok();
            bench.wait(0.25);
            bench.act(Action::Touch(Touch::Home(HomeKey::Terrain)));
        }),
        shot("weather", |bench| {
            use sim3x_navigator::{MetarEntry, WxCategory};
            bench.inputs.hazards.weather.is_active = true;
            bench.inputs.hazards.weather.has_radar = true;
            bench.inputs.hazards.weather.metar_count = 2;
            bench.inputs.hazards.weather.tfr_count = 1;
            bench.inputs.hazards.weather.lightning_count = 4;
            bench.inputs.hazards.weather.metars[0] = Some(MetarEntry {
                ident: sim3x_navigator::Text::new("KSLE").unwrap(),
                category: WxCategory::Vfr,
                summary: sim3x_navigator::Text::new("10SM CLR 8kt").unwrap(),
            });
            bench.inputs.hazards.weather.metars[1] = Some(MetarEntry {
                ident: sim3x_navigator::Text::new("KPDX").unwrap(),
                category: WxCategory::Mvfr,
                summary: sim3x_navigator::Text::new("4SM 2200ft 12kt").unwrap(),
            });
            bench.wait(0.25);
            bench.act(Action::Touch(Touch::Home(HomeKey::Weather)));
        }),
        shot("services", |bench| {
            bench.inputs.hazards.traffic_link = sim3x_navigator::TrafficLink::Full;
            bench.inputs.hazards.weather.is_active = true;
            bench.inputs.hazards.weather.has_radar = true;
            bench.inputs.hazards.terrain.ground_ft = Some(500.0);
            bench.wait(0.25);
            bench.act(Action::Touch(Touch::Down));
            bench.act(Action::Touch(Touch::Home(HomeKey::Services)));
        }),
    ]
}

fn ink(bench: &Bench) -> Ink {
    Ink::of(&bench.picture(&mut faces())).with_units()
}

/// The finger is never led to something that the unit refuses, unless it says why.
#[test]
fn each_key_of_each_page_does_something() {
    let pages = pages();
    assert!(pages.len() > 75, "only {} pages were reached", pages.len());
    for (name, bench) in pages {
        for (touch, _) in touches(&bench) {
            let mut after = bench.clone();
            let taken = after.unit.act(Action::Touch(touch));
            let is_told = after.unit.screen().is_some_and(|screen| {
                matches!(screen, sim3x_navigator::Screen::Page(view) if view.notice.is_some())
            });
            assert!(taken.is_ok() || is_told, "{name}: {touch:?} {taken:?}");
        }
    }
}

/// Where a number or a name is typed the knobs change no frequency beside it, and only the keypad
/// for a frequency says one next to them (NUN-010).
#[test]
fn a_page_where_something_is_typed_tunes_no_radio() {
    let types = |touch: Touch| matches!(touch, Touch::Digit(_) | Touch::Sign(_));
    let standby = |bench: &Bench| {
        [Side::Com, Side::Nav].map(|side| bench.unit.memory().radios.channels(side).standby)
    };
    let (mut typed, mut faults) = (0_usize, Vec::new());
    for (name, bench) in pages() {
        if !touches(&bench).iter().any(|(touch, _)| types(*touch)) {
            continue;
        }
        typed = typed.saturating_add(1);
        for knob in [Knob::Large, Knob::Small] {
            let mut after = bench.clone();
            // Whether it is refused or goes into what is typed depends on the page.
            after.unit.act(Action::Turn(knob, 3)).ok();
            if standby(&after) != standby(&bench) {
                faults.push(format!("{name}: {knob:?} tunes"));
            }
        }
        let Some(Screen::Page(view)) = bench.unit.screen() else {
            continue;
        };
        let is_frequency = matches!(view.page, PageView::Dial(_));
        let [turning, _] = view.knobs.double;
        if turning.contains("Freq") != is_frequency {
            faults.push(format!("{name}: {turning}"));
        }
    }
    assert_eq!(faults, Vec::<String>::new());
    assert!(typed > 20, "only {typed} pages take something typed");
}

/// What a key says and what it does cannot part, wherever it lies.
#[test]
fn a_finger_on_a_word_works_the_key_that_says_it() {
    let mut bench = Bench::new();
    let press = |bench: &mut Bench, word: &str, touch: Touch| {
        let screen = bench.unit.screen().unwrap();
        let at = ink(bench).word(word).over.centre();
        assert_eq!(touched(&screen, [at.x, at.y]), Some(touch));
        bench.act(Action::Touch(touch));
        bench.wait(0.25);
    };
    press(&mut bench, "124.85", Touch::StandbyWindow);
    press(&mut bench, "7", Touch::Digit(7));
    press(&mut bench, "BKSP", Touch::Erase);
    press(&mut bench, "Find", Touch::Find);
    press(&mut bench, "Nearest", Touch::FindBy(FindKey::Nearest));
    press(&mut bench, "122.50", Touch::Line(1));
    let PageView::Home(_) = bench.page() else {
        panic!(
            "a frequency that is found closes the pages: {:?}",
            bench.page()
        );
    };
    let ink = ink(&bench);
    assert_eq!(ink.word("122.50").colour, Theme::CYAN);
    assert_eq!(ink.word("118.00").colour, Theme::GREEN);
}

/// A finger that leaves the key it came down on pulls the list along, and touches nothing.
#[test]
fn a_list_goes_with_the_finger_and_a_key_waits_until_it_lifts() {
    let mut bench = Bench::new();
    let mut fingers = NavigatorFingers::default();
    let mut move_to = |bench: &mut Bench, phase, y| {
        let screen = bench.unit.screen().unwrap();
        let touch = fingers.touch(&screen, 1, phase, [150.0, y]);
        if let Some(touch) = touch {
            // A page that is not in the unit is refused; the finger was on its key all the same.
            bench.unit.act(Action::Touch(touch)).ok();
        }
        touch
    };
    assert_eq!(move_to(&mut bench, TouchPhase::Down, 220.0), None);
    assert_eq!(move_to(&mut bench, TouchPhase::Move, 160.0), None);
    let up = move_to(&mut bench, TouchPhase::Move, 90.0);
    assert_eq!(up, Some(Touch::Drag(1)));
    assert_eq!(move_to(&mut bench, TouchPhase::Up, 90.0), None);
    assert!(ink(&bench).says("Services"), "the last row came up");
    assert_eq!(move_to(&mut bench, TouchPhase::Down, 80.0), None);
    let key = move_to(&mut bench, TouchPhase::Up, 80.0);
    assert_eq!(key, Some(Touch::Home(HomeKey::DefaultNavigation)));
}

#[test]
fn the_picture_is_as_light_as_the_unit_makes_it() {
    let mut bench = Bench::new();
    let light = |bench: &Bench| {
        let frame = faces()
            .of_navigator(&bench.unit, &OnMap::default())
            .unwrap();
        frame.unwrap().brightness
    };
    assert_eq!(light(&bench), 1.0);
    bench.inputs.light.sensor = Some(0.25);
    bench.wait(0.25);
    assert_eq!(light(&bench), 0.25);
}

#[test]
fn the_margins_of_the_screen_take_no_finger() {
    let bench = Bench::new();
    let screen = bench.unit.screen().unwrap();
    let [wide, high] = NAVIGATOR.map(|size| size as f32);
    assert_eq!(bench.picture(&mut faces()).size, NAVIGATOR);
    assert!(
        (PLACE.centre().y - high / 2.0).abs() < 0.01,
        "it is in the middle"
    );
    for x in 0..wide as u32 {
        for y in [PLACE.y - 1.0, PLACE.bottom() + 1.0] {
            assert_eq!(touched(&screen, [x as f32, y]), None);
        }
    }
}

/// The start picture goes on wherever it is touched.
#[test]
fn the_start_picture_is_one_key() {
    let bench = Bench::starting();
    let screen = bench.unit.screen().unwrap();
    for at in [pt(5.0, 15.0), pt(300.0, 140.0), pt(595.0, 270.0)] {
        assert_eq!(touched(&screen, [at.x, at.y]), Some(Touch::Anywhere));
    }
    assert!(ink(&bench).says("Navigator"));
}

#[test]
fn a_dark_unit_has_no_picture() {
    let mut bench = Bench::new();
    assert!(
        faces()
            .of_navigator(&bench.unit, &OnMap::default())
            .unwrap()
            .is_some()
    );
    bench.inputs.is_fed = false;
    bench.wait(1.0);
    assert_eq!(
        faces()
            .of_navigator(&bench.unit, &OnMap::default())
            .unwrap(),
        None
    );
}

/// The units that the crew has chosen are those of the values, not only their names.
#[test]
fn distances_and_heights_are_written_in_the_units_that_are_chosen() {
    let mut bench = Bench::new();
    let steps = [
        Touch::StandbyWindow,
        Touch::Find,
        Touch::FindBy(FindKey::Nearest),
    ];
    for touch in steps {
        bench.act(Action::Touch(touch));
        bench.wait(0.25);
    }
    let of = |bench: &Bench, units: DistanceUnit| {
        let sim3x_navigator::Screen::Page(mut view) = bench.unit.screen().unwrap() else {
            panic!("it shows a page");
        };
        view.units.distance = units;
        view.units.altitude = AltitudeUnit::Metres;
        let frame = faces().navigator(&sim3x_navigator::Screen::Page(view), &OnMap::default());
        Ink::of(&frame.unwrap()).with_units()
    };
    assert!(of(&bench, DistanceUnit::Nautical).says("4.5 NM"));
    assert!(of(&bench, DistanceUnit::Kilometres).says("8.3 KM"));
    assert!(of(&bench, DistanceUnit::Statute).says("5.2 SM"));
}

/// 190-01004-03 Rev. P, sec. 3.3.1.3
#[test]
fn a_finger_finds_the_stations_of_the_plan() {
    let mut bench = Bench::new();
    for touch in [
        Touch::StandbyWindow,
        Touch::Find,
        Touch::FindBy(FindKey::FlightPlan),
    ] {
        bench.act(Action::Touch(touch));
        bench.wait(0.25);
    }
    let shown = ink(&bench);
    assert!(shown.says("KBKE") && shown.says("KLGD"));
    assert!(!shown.says(PlanView::EMPTY));
    let screen = bench.unit.screen().unwrap();
    let at = shown.word("Multiple").over.centre();
    assert_eq!(touched(&screen, [at.x, at.y]), Some(Touch::Line(0)));
    bench.act(Action::Touch(Touch::Line(0)));
    bench.wait(0.25);
    let PageView::Station(page) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    assert_eq!(page.station.as_str(), "KBKE");
}

/// The needle of a station shows where to turn: up is ahead.
#[test]
fn the_needle_of_a_station_points_where_it_lies() {
    let mut bench = Bench::new();
    for touch in [
        Touch::StandbyWindow,
        Touch::Find,
        Touch::FindBy(FindKey::Nearest),
    ] {
        bench.act(Action::Touch(touch));
        bench.wait(0.25);
    }
    let ink = ink(&bench);
    let cyan = |shapes: &[Shape]| -> Vec<_> {
        let cyan = shapes.iter().filter(|shape| shape.colour == Theme::CYAN);
        cyan.map(|shape| shape.over.centre()).collect()
    };
    let [shafts, heads] = [cyan(&ink.strokes), cyan(&ink.fills)];
    let ways = heads.iter().zip(&shafts);
    let ways: Vec<_> = ways
        .map(|(head, shaft)| [head.x - shaft.x, head.y - shaft.y])
        .collect();
    // The stations lie ahead, 100 degrees and 200 degrees to the right.
    let [ahead, right, behind] = ways[..] else {
        panic!("{ways:?}");
    };
    assert!(ahead[0].abs() < 0.1 && ahead[1] < -5.0, "{ahead:?}");
    assert!(right[0] > 5.0 && right[1] > 0.0, "{right:?}");
    assert!(behind[0] < 0.0 && behind[1] > 5.0, "{behind:?}");
}

#[test]
fn a_radio_that_has_failed_is_crossed_out_and_cannot_be_touched() {
    let mut bench = Bench::new();
    let red = |bench: &Bench| {
        let ink = ink(bench);
        let crosses = ink.strokes.iter().filter(|line| line.colour == Theme::RED);
        crosses.count()
    };
    assert_eq!(red(&bench), 0);
    bench.inputs.faults.com.is_silent = true;
    bench.wait(0.25);
    assert_eq!(red(&bench), 2);
    let touches = touches(&bench);
    let leads = |touch| touches.iter().any(|(known, _)| *known == touch);
    assert!(!leads(Touch::StandbyWindow) && !leads(Touch::ActiveWindow));
    assert!(leads(Touch::Home(HomeKey::Map)), "the page goes on");
}
