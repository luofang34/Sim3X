//! The terminal charts of an airport.

use sim_glass::{Chart, Knob, KnobRing, MapContent, MapProjection, Rgba8, Theme, UnitInput, pt};

use sim3x_avionics::demo::FIELD;
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::NavDb;

use super::super::album::show_page;
use super::super::crew::Crew;
use super::super::ink::Ink;
use super::is_lettered;
use crate::unit::act::waypoint_tab::CHARTS;
use crate::unit::act::{Act, Page, Popup, Tabs};
use crate::unit::state::ChartAct;

/// The charts of the demonstration's airport by their places in the list.
const DIAGRAM: usize = 0;
const DEPARTURE: usize = 1;
const APPROACH: usize = 3;

/// A crew that looks at a chart of the airport.
fn looking_at(chart: usize) -> Crew {
    let mut crew = Crew::aboard();
    show_page(&mut crew, Page::Waypoint);
    crew.tap(&Act::Tab(Tabs::Waypoint, CHARTS));
    if chart != DIAGRAM {
        crew.tap_on(|act| matches!(act, Act::Open(Popup::Choices(_))));
        crew.tap(&Act::All(vec![
            Act::Chart(ChartAct::Choose(chart)),
            Act::Close,
        ]));
    }
    crew
}

/// Where on the sheet of all charts the display looks, if it shows one.
fn sheet(crew: &Crew) -> Option<MapProjection> {
    let maps = crew.frame().sheets.iter().flat_map(|sheet| &sheet.maps);
    let mut charts = maps.filter_map(|map| match &map.content {
        MapContent::Chart(view) if view.chart == Chart::Terminal => {
            assert_eq!(view.projection.rect, map.rect);
            Some(view.projection)
        }
        _ => None,
    });
    charts.next()
}

/// The corners of the page of a chart of the airport on the screen.
fn corners(crew: &Crew, chart: usize) -> [sim_glass::Point; 2] {
    let map = sheet(crew).unwrap();
    let charts = crew.flier.world.terminal_charts("KTST");
    charts[chart]
        .corners
        .map(|corner| map.project(corner.lat_deg, corner.lon_deg))
}

/// The magenta aircraft on the chart.
fn aircraft(crew: &Crew) -> Option<sim_glass::Point> {
    let rect = sheet(crew).unwrap().rect;
    let fills = Ink::of(crew.frame()).fills;
    let mut magenta = fills
        .iter()
        .filter(|fill| fill.colour == Theme::MAGENTA && rect.contains(fill.at));
    magenta.next().map(|fill| fill.at)
}

fn fly_to(crew: &mut Crew, at: LatLon) {
    crew.flier.at = at;
    crew.pass(1.5);
}

#[test]
fn a_chart_is_chosen_from_the_list_of_the_airport() {
    let mut crew = looking_at(DIAGRAM);
    assert!(is_lettered(&crew, "AIRPORT DIAGRAM"));
    crew.tap_on(|act| matches!(act, Act::Open(Popup::Choices(_))));
    let Some(Popup::Choices(list)) = crew.top() else {
        panic!("no list")
    };
    let names: Vec<_> = list.options.iter().map(|(name, _)| name.clone()).collect();
    let expected = [
        "AIRPORT DIAGRAM",
        "DP - TOWER ONE",
        "STAR - ALPHA TWO",
        "APR - RNAV (GPS) RWY 09",
        "TAKEOFF MINIMUMS",
        "ALTERNATE MINIMUMS",
    ];
    assert_eq!(names, expected);
    let before = sheet(&crew).unwrap();
    crew.tap(&Act::All(vec![
        Act::Chart(ChartAct::Choose(APPROACH)),
        Act::Close,
    ]));
    assert!(crew.top().is_none() && is_lettered(&crew, "APR - RNAV (GPS) RWY 09"));
    assert!(!is_lettered(&crew, "AIRPORT DIAGRAM"));
    assert_ne!(sheet(&crew).unwrap().lon_deg, before.lon_deg);
}

#[test]
fn a_page_fills_the_width_from_its_upper_edge_and_can_be_shown_whole() {
    let mut crew = looking_at(APPROACH);
    let rect = sheet(&crew).unwrap().rect;
    let [near, far] = corners(&crew, APPROACH);
    assert!((near.x - rect.x).abs() < 0.5 && (far.x - rect.right()).abs() < 0.5);
    assert!((near.y - rect.y).abs() < 0.5 && far.y > rect.bottom());
    crew.tap(&Act::Chart(ChartAct::Zoom(-1)));
    let whole = sheet(&crew).unwrap().rect;
    let [near, far] = corners(&crew, APPROACH);
    // Nothing is drawn of the pages of other airports beside it.
    assert!(whole.w < rect.w - 50.0 && (whole.h - rect.h).abs() < 0.5);
    assert!((near.x - whole.x).abs() < 0.5 && (far.x - whole.right()).abs() < 0.5);
    assert!((near.y - whole.y).abs() < 0.5 && (far.y - whole.bottom()).abs() < 0.5);
}

#[test]
fn a_chart_is_drawn_closer_and_dragged_as_far_as_its_edges() {
    let mut crew = looking_at(APPROACH);
    let before = sheet(&crew).unwrap();
    crew.tap(&Act::Chart(ChartAct::Zoom(1)));
    crew.tap(&Act::Chart(ChartAct::Zoom(1)));
    let close = sheet(&crew).unwrap();
    assert!((close.zoom - before.zoom - 2.0 * 1.4_f64.log2()).abs() < 1e-3);
    let [near, _] = corners(&crew, APPROACH);
    let middle = close.rect.centre();
    let by = |x: f32, y: f32| pt(middle.x + x, middle.y + y);
    crew.finger(&[middle, by(-30.0, -40.0), by(-80.0, -90.0)]);
    let [moved, _] = corners(&crew, APPROACH);
    // The finger's first steps are not yet a drag.
    assert!(moved.x < near.x - 40.0 && moved.y < near.y - 40.0);
    for _ in 0..12 {
        crew.finger(&[middle, by(-30.0, -30.0), by(-230.0, -230.0)]);
    }
    let [_, far] = corners(&crew, APPROACH);
    let rect = close.rect;
    assert!((far.x - rect.right()).abs() < 0.5 && (far.y - rect.bottom()).abs() < 0.5);
}

#[test]
fn the_expand_button_gives_the_chart_the_whole_page_and_takes_it_back() {
    let mut crew = looking_at(APPROACH);
    let before = sheet(&crew).unwrap();
    crew.tap(&Act::Chart(ChartAct::Expand));
    let wide = sheet(&crew).unwrap();
    assert!(wide.rect.w > before.rect.w + 60.0 && wide.rect.h > before.rect.h + 90.0);
    assert!(!is_lettered(&crew, "APR - ") && !is_lettered(&crew, "Freq"));
    // The page knob draws it closer meanwhile.
    crew.input(UnitInput::Turn {
        knob: Knob::Right,
        ring: KnobRing::Inner,
        detents: -1,
    });
    crew.look();
    assert!(sheet(&crew).unwrap().zoom > wide.zoom + 0.3);
    assert!(is_lettered(&crew, "Zoom Chart"));
    crew.tap(&Act::Chart(ChartAct::Expand));
    assert!(is_lettered(&crew, "Tab / Chart"));
    assert_eq!(sheet(&crew).unwrap().rect, before.rect);
    assert!(is_lettered(&crew, "Freq"));
}

#[test]
fn the_aircraft_is_on_the_chart_where_that_is_to_scale() {
    let mut crew = looking_at(APPROACH);
    crew.tap(&Act::Chart(ChartAct::Zoom(-1)));
    let place = |crew: &Crew| {
        let map = sheet(crew).unwrap().rect;
        aircraft(crew).map(|at| [(at.x - map.x) / map.w, (at.y - map.y) / map.h])
    };
    fly_to(&mut crew, FIELD);
    let [x, y] = place(&crew).unwrap();
    assert!((x - 0.5).abs() < 0.02 && (y - 0.5).abs() < 0.02, "{x} {y}");
    fly_to(&mut crew, FIELD.moved(0.0, 10.0));
    let [_, north] = place(&crew).unwrap();
    assert!((y - north - 10.0 / 56.0).abs() < 0.02, "{north}");
    // Beyond the plan view, and in a box in it.
    fly_to(&mut crew, FIELD.moved(0.0, 16.0));
    assert_eq!(place(&crew), None);
    fly_to(&mut crew, FIELD.moved(135.0, 15.0));
    assert_eq!(place(&crew), None);
    fly_to(&mut crew, FIELD);
    assert!(place(&crew).is_some());
    crew.flier.gps = false;
    crew.pass(8.0);
    assert_eq!(place(&crew), None);
}

#[test]
fn a_chart_that_is_not_to_scale_has_no_aircraft() {
    let mut crew = looking_at(DEPARTURE);
    fly_to(&mut crew, FIELD);
    assert_eq!(aircraft(&crew), None);
    assert_eq!(crossed(&crew), 2, "the icon says so");
}

#[test]
fn the_aircraft_taxies_over_the_diagram_of_the_airport() {
    let mut crew = looking_at(DIAGRAM);
    crew.tap(&Act::Chart(ChartAct::Zoom(-1)));
    let place = |crew: &Crew| {
        let [first, last] = corners(crew, DIAGRAM);
        let at = aircraft(crew)?;
        Some([at.x - first.x, at.y - first.y].map(|along| along / (last.y - first.y)))
    };
    fly_to(&mut crew, FIELD);
    let [x, y] = place(&crew).unwrap();
    fly_to(&mut crew, FIELD.moved(90.0, 0.4));
    let [east, level] = place(&crew).unwrap();
    // Two miles from top to bottom.
    assert!((east - x - 0.2).abs() < 0.02 && (level - y).abs() < 0.02);
    fly_to(&mut crew, FIELD.moved(0.0, 3.0));
    assert_eq!(place(&crew), None);
}

#[test]
fn an_airport_without_charts_says_so() {
    let mut crew = looking_at(APPROACH);
    crew.tap(&Act::Chart(ChartAct::Expand));
    let look = |crew: &mut Crew, ident: &str| {
        let found = crew.flier.world.named(ident, FIELD);
        crew.unit.state.looked_up = found.into_iter().next();
        crew.pass(0.1);
    };
    look(&mut crew, "KABL");
    assert!(is_lettered(&crew, "Chart Not Available") && sheet(&crew).is_none());
    // Back at the first, its list starts over beside the tabs.
    look(&mut crew, "KTST");
    assert!(is_lettered(&crew, "AIRPORT DIAGRAM") && is_lettered(&crew, "Freq"));
}

/// The strokes of the icon in the corner of the chart: two in red over a grey aircraft.
fn crossed(crew: &Crew) -> usize {
    let rect = sheet(crew).unwrap().rect;
    let ink = Ink::of(crew.frame());
    let strokes = ink.lines_of(Rgba8::rgb(232, 32, 32));
    strokes.filter(|line| rect.contains(line.points[0])).count()
}

#[test]
fn an_icon_says_that_the_aircraft_is_not_on_the_chart() {
    let mut crew = looking_at(APPROACH);
    fly_to(&mut crew, FIELD.moved(250.0, 7.0));
    assert!(aircraft(&crew).is_some());
    assert_eq!(crossed(&crew), 0);
    fly_to(&mut crew, FIELD.moved(250.0, 90.0));
    assert!(aircraft(&crew).is_none());
    assert_eq!(crossed(&crew), 2);
    // Where the aircraft is may also not be known.
    fly_to(&mut crew, FIELD.moved(250.0, 7.0));
    crew.flier.gps = false;
    crew.pass(1.0);
    assert_eq!(crossed(&crew), 2);
}

#[test]
fn a_chart_the_host_cannot_draw_is_not_available() {
    let mut crew = looking_at(APPROACH);
    crew.tap(&Act::Chart(ChartAct::Expand));
    assert!(!is_lettered(&crew, "Chart Not Available"));
    crew.unit.set_terminal_charts(false);
    crew.look();
    assert!(is_lettered(&crew, "Chart Not Available"));
    assert!(sheet(&crew).is_none());
    // Another may be chosen all the same, and it comes back.
    assert!(crew.offers(|act| matches!(act, Act::Open(Popup::Choices(_)))));
    crew.unit.set_terminal_charts(true);
    crew.look();
    assert!(!is_lettered(&crew, "Chart Not Available") && sheet(&crew).is_some());
}
