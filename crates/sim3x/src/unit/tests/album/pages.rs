//! The pages beside the flight instruments.

use sim_glass::pt;
use sim3x_avionics::Command;
use sim3x_avionics::checklists::ListAt;
use sim3x_avionics::command::{CheckCommand, TunerId};
use sim3x_avionics::demo::FIELD;
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::suite::fms::PlanCommand;
use sim3x_avionics::suite::vnav::VnavProfile;

use super::super::checklists::{damaged, file, insert, ours};
use super::super::crew::Crew;
use super::{Shot, show_page as page};
use crate::unit::Key;
use crate::unit::act::waypoint_tab::{CHARTS, DIRECTORY, NOTICES};
use crate::unit::act::{Act, Nearest, Page, Popup, Tabs};
use crate::unit::state::ChartAct;

fn tab(crew: &mut Crew, on: Page, tabs: Tabs, tab: usize) {
    crew.unit.state.tabs.insert(tabs, tab);
    page(crew, on);
}

/// A chart of the airport, with the aircraft near it.
fn chart(crew: &mut Crew, chart: usize) {
    crew.flier.at = FIELD.moved(250.0, 7.0);
    tab(crew, Page::Waypoint, Tabs::Waypoint, CHARTS);
    crew.unit.state.chart.act(ChartAct::Choose(chart));
    crew.pass(0.1);
}

/// Turns to a list of the card.
fn list(crew: &mut Crew, group: usize, list: usize) {
    insert(crew, file(&ours()));
    let turn = CheckCommand::Turn(ListAt { group, list });
    crew.flier.send(Command::Check(turn));
    crew.pass(0.1);
}

pub(super) const SHOTS: &[Shot] = &[
    ("22-waypoint-tab-0", |crew| {
        tab(crew, Page::Waypoint, Tabs::Waypoint, 0)
    }),
    ("22-waypoint-tab-1", |crew| {
        tab(crew, Page::Waypoint, Tabs::Waypoint, 1)
    }),
    ("22-waypoint-tab-2", |crew| {
        tab(crew, Page::Waypoint, Tabs::Waypoint, 2)
    }),
    ("22-waypoint-tab-3", |crew| {
        tab(crew, Page::Waypoint, Tabs::Waypoint, 3)
    }),
    ("22-waypoint-notices", |crew| {
        tab(crew, Page::Waypoint, Tabs::Waypoint, NOTICES)
    }),
    ("22-waypoint-directory", |crew| {
        tab(crew, Page::Waypoint, Tabs::Waypoint, DIRECTORY)
    }),
    ("22-waypoint-directory-end", |crew| {
        tab(crew, Page::Waypoint, Tabs::Waypoint, DIRECTORY);
        crew.finger(&[pt(960.0, 500.0), pt(960.0, 440.0), pt(960.0, 100.0)]);
    }),
    ("22-waypoint-charts", |crew| chart(crew, 0)),
    ("22-waypoint-chart-diagram", |crew| {
        crew.flier.at = FIELD.moved(90.0, 0.4);
        tab(crew, Page::Waypoint, Tabs::Waypoint, CHARTS);
        crew.unit.state.chart.act(ChartAct::Zoom(-1));
        crew.pass(0.1);
    }),
    ("22-waypoint-chart-approach", |crew| {
        chart(crew, 3);
        crew.unit.state.chart.act(ChartAct::Zoom(-1));
        crew.pass(0.1);
    }),
    ("22-waypoint-chart-expanded", |crew| {
        chart(crew, 3);
        crew.unit.state.chart.act(ChartAct::Expand);
        crew.pass(0.1);
    }),
    ("22-waypoint-chart-list", |crew| {
        chart(crew, 3);
        crew.tap_on(|act| matches!(act, Act::Open(Popup::Choices(_))));
    }),
    ("22-waypoint-chart-aircraft-not-shown", |crew| {
        crew.flier.at = FIELD.moved(250.0, 60.0);
        tab(crew, Page::Waypoint, Tabs::Waypoint, CHARTS);
        crew.unit.state.chart.act(ChartAct::Choose(3));
        crew.pass(0.1);
    }),
    ("22-waypoint-chart-not-available", |crew| {
        let other = crew.flier.world.named("KABL", FIELD);
        crew.unit.state.looked_up = other.into_iter().next();
        tab(crew, Page::Waypoint, Tabs::Waypoint, CHARTS);
    }),
    ("23-plan", |crew| page(crew, Page::Plan)),
    ("23-plan-packed", |crew| {
        tab(crew, Page::Plan, Tabs::Plan, 1)
    }),
    ("23-plan-empty", |crew| {
        crew.flier.send(Command::Plan(PlanCommand::Clear));
        page(crew, Page::Plan);
    }),
    ("23-plan-with-approach-and-descent", |crew| {
        crew.flier.send(Command::Plan(PlanCommand::Load {
            airport: "KTST".to_owned(),
            key: "R09".to_owned(),
            transition: Some("ALPHA".to_owned()),
            activate: false,
        }));
        let descent = VnavProfile {
            waypoint: "KTST".to_owned(),
            rate_fpm: 500.0,
            altitude_ft: 1_000.0,
            above_waypoint: true,
            before_nm: 3.0,
        };
        let descent = sim3x_avionics::command::VnavCommand::Set(Some(descent));
        crew.flier.send(Command::Vnav(descent));
        page(crew, Page::Plan);
    }),
    ("23-plan-direct-to", |crew| {
        let points = crew.flier.suite.fms.plan.points();
        let point = points.last().unwrap().clone();
        let direct = PlanCommand::DirectTo(Box::new(point), None);
        crew.flier.send(Command::Plan(direct));
        page(crew, Page::Plan);
    }),
    ("23-plan-vectors-to-final", |crew| {
        crew.flier.send(Command::Plan(PlanCommand::Load {
            airport: "KTST".to_owned(),
            key: "R09".to_owned(),
            transition: None,
            activate: true,
        }));
        page(crew, Page::Plan);
    }),
    ("25-terrain", |crew| page(crew, Page::Terrain)),
    ("25-terrain-low", |crew| {
        crew.flier.altitude_ft = 700.0;
        page(crew, Page::Terrain);
    }),
    ("25-terrain-failed", |crew| {
        crew.flier.fault = |sensed| sensed.terrain_failed = true;
        page(crew, Page::Terrain);
    }),
    ("25-terrain-no-satellites", |crew| {
        crew.flier.gps = false;
        page(crew, Page::Terrain);
    }),
    ("26-traffic", |crew| page(crew, Page::Traffic)),
    ("26-traffic-none-received", |crew| {
        crew.flier.fault = |sensed| sensed.traffic = None;
        page(crew, Page::Traffic);
    }),
    ("27-info-satellites", |crew| {
        tab(crew, Page::Info, Tabs::Info, 0)
    }),
    ("27-info-three-satellites", |crew| {
        crew.flier.failures.switch("gps-three-satellites", true);
        tab(crew, Page::Info, Tabs::Info, 0);
        crew.pass(0.5);
    }),
    ("27-info-fields", |crew| {
        tab(crew, Page::Info, Tabs::Info, 1)
    }),
    ("28-engine", |crew| tab(crew, Page::Engine, Tabs::Engine, 0)),
    ("28-engine-fuel", |crew| {
        tab(crew, Page::Engine, Tabs::Engine, 1)
    }),
    ("29-checklists", |crew| {
        insert(crew, file(&ours()));
        for item in [0, 1] {
            let tick = CheckCommand::Item(ListAt::default(), item, true);
            crew.flier.send(Command::Check(tick));
        }
        crew.pass(0.1);
    }),
    ("29-checklists-aircraft", |crew| {
        let lists = crew.flier.suite.aircraft.checklists.clone();
        insert(crew, file(&lists));
    }),
    ("29-checklists-note", |crew| list(crew, 0, 1)),
    ("29-checklists-warning", |crew| list(crew, 1, 0)),
    ("29-checklists-refused", |crew| insert(crew, damaged())),
    ("30-nearest-airports", |crew| {
        nearest(crew, Nearest::Airport)
    }),
    ("30-nearest-weather", |crew| nearest(crew, Nearest::Weather)),
    ("30-nearest-vors", |crew| nearest(crew, Nearest::Vor)),
    ("30-nearest-beacons", |crew| nearest(crew, Nearest::Ndb)),
    ("30-nearest-fixes", |crew| nearest(crew, Nearest::Fix)),
    ("30-nearest-visual-points", |crew| {
        nearest(crew, Nearest::VisualPoint)
    }),
    ("30-nearest-user", |crew| nearest(crew, Nearest::User)),
    ("30-nearest-cities", |crew| nearest(crew, Nearest::City)),
    ("30-nearest-centres", |crew| nearest(crew, Nearest::Centre)),
    ("30-nearest-flight-service", |crew| {
        nearest(crew, Nearest::FlightService)
    }),
    ("30-nearest-airspace", |crew| {
        nearest(crew, Nearest::Airspace)
    }),
    ("31-tuned-from-nearest", |crew| {
        crew.key(Key::Nearest);
        let khz = sim3x_avionics::command::RadioCommand::Standby(TunerId::Com(0), 123_000);
        crew.flier.send(Command::Radio(khz));
        crew.pass(0.5);
    }),
];

fn nearest(crew: &mut Crew, of: Nearest) {
    page(crew, Page::Nearest(of));
}
