//! Approaches drawn and lettered by their published legs.

use sim_glass::{PageCaps, Theme};
use sim3x_avionics::demo::{FIELD, Flier, Procedure, World};
use sim3x_avionics::earth::{LatLon, wrap_180};
use sim3x_avionics::legs::{Code, Given, Leg, Length};
use sim3x_avionics::navdata::{ApproachGuidance, ProcedureHead, ProcedureKind, ProcedureLeg};
use sim3x_avionics::suite::fms::PlanCommand;

use super::crew::Crew;
use super::ink::{Ink, Line, Word};
use super::painted::Shape;
use crate::unit::act::{ListId, Page, Popup};
use crate::unit::planning::Worked;
use crate::unit::state::RANGES_NM;

/// On the way to the approach `key` from `transition`, at a bearing and a distance from the
/// field and on a heading, over the country.
pub(super) fn arriving(key: &str, transition: &str, [deg, nm, heading]: [f64; 3]) -> Crew {
    let mut crew = Crew::aboard();
    let mut flier = Flier::at(deg, nm, heading);
    flier.world = World {
        procedures: World::coded().procedures,
        ..World::country()
    };
    flier.altitude_ft = 2_000.0;
    let load = PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: key.to_owned(),
        transition: Some(transition.to_owned()),
        activate: true,
    };
    flier.ask(Worked::Navigator.command(load)).unwrap();
    crew.flier = flier;
    crew.pass(0.5);
    crew
}

/// Shows the map with the whole approach on it, and a scale of `scale_nm`.
pub(super) fn map_of_all(crew: &mut Crew, scale_nm: f64) {
    map_about(crew, FIELD.moved(300.0, 5.0), scale_nm);
}

/// Shows the map about the place `centre`, with a scale of `scale_nm`.
pub(super) fn map_about(crew: &mut Crew, centre: LatLon, scale_nm: f64) {
    crew.unit.state.show(Page::Map);
    let map = &mut crew.unit.state.map;
    let wanted = RANGES_NM.iter().position(|range| *range == scale_nm);
    map.zoom(map.range as i32 - wanted.unwrap() as i32);
    map.centre = Some(centre);
    crew.pass(0.5);
}

/// A departure whose legs end at an altitude, a radial and a distance, and one that the crew
/// ends.
pub(in crate::unit) fn departure() -> Procedure {
    let along = |course_deg| Given {
        course_deg: Some(course_deg),
        station: Some(FIELD.moved(90.0, 12.0)),
        ..Given::default()
    };
    let climb = Given {
        altitude_ft: Some(600.0),
        ..along(90.0)
    };
    let to_radial = Given {
        bearing_deg: Some(200.0),
        ..along(60.0)
    };
    let to_distance = Given {
        length: Some(Length::Distance(5.0)),
        ..along(90.0)
    };
    let legs = [
        (Code::Ca, climb),
        (Code::Cr, to_radial),
        (Code::Cd, to_distance),
        (Code::Vm, along(45.0)),
    ];
    let legs = legs.map(|(code, given)| ProcedureLeg {
        leg: Leg::coded(code, &given).unwrap(),
        point: None,
    });
    Procedure {
        airport: "KTST".to_owned(),
        head: ProcedureHead {
            key: "EAST1".to_owned(),
            title: "EAST1".to_owned(),
            kind: ProcedureKind::Departure,
            runway: Some("09".to_owned()),
            guidance: ApproachGuidance::Visual,
            also: Vec::new(),
            transitions: Vec::new(),
        },
        ways: vec![(None, legs.into())],
    }
}

/// The places on the Earth that the lines of the plan in one colour go through.
fn drawn(crew: &Crew, wanted: impl Fn(&Line) -> bool) -> Vec<Vec<LatLon>> {
    let map = crew.unit.projection.unwrap();
    let ink = Ink::of(crew.frame());
    let lines = ink.lines.iter().filter(|line| wanted(line));
    let place = |line: &Line| {
        let places = line.points.iter().map(|at| {
            let [lat_deg, lon_deg] = map.unproject(*at);
            LatLon { lat_deg, lon_deg }
        });
        places.collect()
    };
    lines.map(place).collect()
}

/// How far round the field a way goes at twelve miles from it, degrees to the right.
fn round_deg(way: &[LatLon]) -> f64 {
    let is_round = |at: &&LatLon| (at.distance_nm(FIELD) - 12.0).abs() < 0.03;
    let bearings: Vec<f64> = way
        .iter()
        .filter(is_round)
        .map(|at| FIELD.course_deg(*at))
        .collect();
    let steps = bearings.windows(2);
    steps.map(|pair| wrap_180(pair[1] - pair[0])).sum()
}

/// The turns onto the arc and off it take a few degrees of it at each end.
#[test]
fn the_map_draws_an_arc_round_its_station() {
    let mut crew = arriving("R09Y", "NORTH", [330.0, 18.0, 200.0]);
    crew.unit.state.show(Page::Map);
    crew.pass(0.5);
    let ways = drawn(&crew, |line| line.colour == Theme::WHITE);
    let swept = ways.iter().map(|way| round_deg(way)).fold(0.0, f64::min);
    assert!((-45.0..-35.0).contains(&swept), "{swept}");
}

/// The list shows three legs at a time and is drawn up by two of them until its end.
fn plan_words(crew: &mut Crew) -> Vec<Word> {
    crew.unit.state.show(Page::Plan);
    crew.pass(0.5);
    let mut words = Ink::of(crew.frame()).words;
    for _ in 0..crew.flier.suite.fms.plan.legs.len().div_ceil(2) {
        crew.unit.state.scroll_by(ListId::Page, 190.0, 1_000);
        crew.look();
        words.extend(Ink::of(crew.frame()).words);
    }
    words
}

#[test]
fn the_plan_names_what_a_leg_without_a_fix_flies() {
    let mut crew = arriving("R09Y", "INTER", [250.0, 18.0, 60.0]);
    let words = plan_words(&mut crew);
    let colour = |text: &str| {
        let word = words.iter().find(|word| word.text.trim() == text);
        word.unwrap_or_else(|| panic!("{text}")).colour
    };
    // The variation is eleven degrees west.
    assert_eq!(colour("HDG 011°"), Theme::WHITE);
    assert_eq!(colour("600FT"), Theme::CYAN);
    let shown = ["IA", "Hold", "FA", "MA", "MH", "MH Hold"]
        .map(|part| words.iter().any(|word| word.text.trim() == part));
    // Of the missed approach only the hold at its end says so.
    assert_eq!(shown, [true, true, true, true, false, true]);
}

#[test]
fn the_window_of_an_approach_names_every_leg() {
    let mut crew = arriving("R09Y", "INTER", [250.0, 18.0, 60.0]);
    crew.open(Popup::Procedure {
        airport: "KTST".to_owned(),
        key: "R09Y".to_owned(),
    });
    let named = |crew: &Crew| {
        ["FINAL", "RW09", "600FT", "HDG 011°"].map(|name| {
            let own = |word: &&Word| word.text == name && word.size == PageCaps::ROW;
            Ink::of(crew.frame()).words.iter().filter(own).count()
        })
    };
    assert_eq!(named(&crew), [1, 1, 1, 1]);
}

#[test]
fn a_leg_is_named_by_the_altitude_radial_or_distance_it_ends_at() {
    let mut crew = Crew::aboard();
    crew.flier.world.procedures = vec![departure()];
    crew.open(Popup::Procedure {
        airport: "KTST".to_owned(),
        key: "EAST1".to_owned(),
    });
    // The variation is eleven degrees west.
    for name in ["600FT", "R-211", "D5.0", "HDG 056°"] {
        assert_eq!(crew.lettered(name), 1, "{name}");
    }
}

/// Whether the row `title` of the list that is shown is lit.
fn is_lit(crew: &Crew, title: &str) -> bool {
    let [name] = crew.words(title).try_into().unwrap();
    let marks = crew.painted().into_iter();
    let mut grounds =
        marks.filter(|mark| mark.shape == Shape::Filled && mark.colour == Theme::LIT_BOTTOM);
    grounds.any(|ground| ground.covers(name.middle()))
}

/// The navigator loads a route for one runway, which the list can have together with others.
#[test]
fn a_route_is_lit_in_the_list_for_whichever_of_its_runways_it_was_loaded() {
    const TITLES: [&str; 2] = ["EAST1 RW 09, 27", "EAST1 RW 18"];
    let route = |key: &str, also: &[&str], title: &str| {
        let route = departure();
        let head = ProcedureHead {
            key: key.to_owned(),
            title: title.to_owned(),
            also: also.iter().map(|key| (*key).to_owned()).collect(),
            ..route.head
        };
        Procedure { head, ..route }
    };
    let lit = |loaded: &str| {
        let mut crew = Crew::aboard();
        crew.flier.world.procedures = vec![route(loaded, &[], loaded)];
        let load = PlanCommand::Load {
            airport: "KTST".to_owned(),
            key: loaded.to_owned(),
            transition: None,
            activate: false,
        };
        let command = crew.unit.state.worked_on().command(load);
        crew.flier.ask(command).unwrap();
        crew.flier.world.procedures = vec![
            route("EAST1.RW09", &["EAST1.RW27"], TITLES[0]),
            route("EAST1.RW18", &[], TITLES[1]),
        ];
        crew.open(Popup::Procedures {
            airport: "KTST".to_owned(),
            kind: ProcedureKind::Departure,
        });
        TITLES.map(|title| is_lit(&crew, title))
    };
    let seen = ["EAST1.RW09", "EAST1.RW27", "EAST1.RW18"].map(lit);
    assert_eq!(seen, [[true, false], [true, false], [false, true]]);
}
