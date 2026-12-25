//! The flight log, and the map of a flight in it.

use sim_glass::{GlassError, PageCaps, Point, Rect, Theme, Ui, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::command::Command;
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::suite::logs::LogCommand;
use sim3x_avionics::suite::logs::flights::Flight;

use super::super::super::View;
use super::super::super::act::{Act, Popup, Tool};
use super::super::super::detail::Shows;
use super::super::super::fields::{day, time_of_day};
use super::super::super::forms::{self, Row};
use super::super::super::page::{
    Framing, cross_failed, flown, ground, looking_at, scale, small_map, zoom_buttons,
};
use super::super::super::painter::Painter;
use super::super::super::state::{BARS, RANGES_NM, Sight, State};
use super::super::super::style::{bold, distance};

/// Where the map is on the page: its corner and its size.
const CHART: [[f32; 2]; 2] = [[10.0, 36.0], [540.0, 551.0]];
/// Where the first line beneath the map begins.
const FACTS: [f32; 2] = [10.0, 602.0];
/// The nearest a flight is looked at from when its window opens, nautical miles.
const NEAREST_NM: f64 = 2.0;
/// How much further than the flight the map shows.
const MARGIN: f64 = 1.15;

/// How long a flight lasted, in tenths of an hour or in hours and minutes.
fn hours(suite: &Suite, seconds: f64) -> String {
    if suite.logs.flights.hours_and_minutes {
        let minutes = (seconds / 60.0).floor() as u64;
        format!("{}:{:02}", minutes / 60, minutes % 60)
    } else {
        format!("{:.1}", seconds / 3_600.0)
    }
}

/// The day it began on.
fn began(suite: &Suite, flight: &Flight) -> String {
    let began = flight.began_utc_s;
    began.map_or_else(|| "__-___-__".to_owned(), |utc| day(suite, utc))
}

/// A flight in one line, to choose it by.
pub(super) fn titled(suite: &Suite, flight: &Flight) -> String {
    format!("{}  {}", began(suite, flight), flight.route())
}

/// From one flight of the list to the next, pixels.
const PITCH: f32 = 106.0;
/// How far a flight is from the left and from the right side of the page, pixels.
const ASIDE: [f32; 2] = [8.0, 14.0];

/// The flights, the one under way first.
pub(super) fn list(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, area: Rect) {
    let suite = view.suite;
    let log = &suite.logs.flights;
    let count = log.flights.len() + usize::from(log.current.is_some());
    if count == 0 {
        forms::nothing(ui, area, "No Flights");
        return;
    }
    forms::kept(
        ui,
        view.state,
        (area, ASIDE, PITCH),
        count,
        |ui, index, cell| {
            let Some(flight) = log.listed(index) else {
                return;
            };
            let y = cell.centre().y;
            let style = bold(PageCaps::TITLE, Theme::WHITE);
            let day = began(suite, flight);
            ui.canvas.text(pt(cell.x + 7.0, y), style.left(), &day);
            let route = flight.route();
            ui.canvas.text(pt(cell.x + 152.0, y), style.left(), &route);
            let lasted = hours(suite, flight.lasted_s);
            ui.canvas.runs(
                pt(cell.right() - 5.0, y),
                sim_glass::Align::Right,
                &[(style, &lasted), (style.sized(PageCaps::LABEL), " Hours")],
            );
            ui.hit(cell, Act::Open(Popup::Tool(Tool::FlightMap(index, 0))));
        },
    );
}

/// The menu of the list.
pub(super) fn menu(view: &View<'_>) -> Vec<Row> {
    let log = &view.suite.logs.flights;
    let send = |command| Command::Log(command);
    let minutes = !log.hours_and_minutes;
    let shown = if minutes {
        "Show Hours and Minutes"
    } else {
        "Show Tenths of Hours"
    };
    let mut rows = vec![Row::Button(
        shown.to_owned(),
        Act::SendClose(send(LogCommand::HoursAndMinutes(minutes))),
    )];
    if log.listed(0).is_some() {
        let delete = Act::Send(send(LogCommand::DeleteFlights));
        let sure = Popup::asking("Delete all flights?", delete);
        rows.push(Row::Button("Delete All".to_owned(), Act::Instead(sure)));
    }
    rows
}

/// The menu of the map of flight `index`.
pub(super) fn map_menu(view: &View<'_>, index: usize) -> Vec<Row> {
    let Some(flight) = view.suite.logs.flights.listed(index) else {
        return Vec::new();
    };
    let delete = Command::Log(LogCommand::DeleteFlight(index));
    let gone = Act::All(vec![Act::Send(delete), Act::Close]);
    let question = format!("Delete the flight {}?", titled(view.suite, flight));
    vec![Row::Button(
        "Delete Flight".to_owned(),
        Act::Instead(Popup::asking(question, gone)),
    )]
}

/// The flight whose map is open, and how much nearer than the whole of it the map looks.
fn open_map(state: &State) -> Option<(usize, i32)> {
    state.popups.iter().rev().find_map(|popup| match popup {
        Popup::Tool(Tool::FlightMap(index, steps)) => Some((*index, *steps)),
        _ => None,
    })
}

/// The middle of a flight, and a range that shows the whole of it, `steps` nearer.
fn look(flight: &Flight, steps: i32) -> Option<Sight> {
    let ends = |get: fn(LatLon) -> f64| {
        let places = flight.path.points().map(|point| get(point.at));
        places.fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], v| {
            [low.min(v), high.max(v)]
        })
    };
    let [south, north] = ends(|at| at.lat_deg);
    let [west, east] = ends(|at| at.lon_deg);
    let centre = LatLon::new((south + north) / 2.0, (west + east) / 2.0);
    if !centre.is_on_earth() {
        return None;
    }
    let far = centre.distance_nm(LatLon::new(north, east)) * MARGIN;
    let shows = |scale: &f64| scale * BARS >= far.max(NEAREST_NM);
    let last = RANGES_NM.len() - 1;
    let fits = RANGES_NM.iter().position(shows).unwrap_or(last);
    let index = (fits as i32 - steps).clamp(0, last as i32) as usize;
    let scale_nm = RANGES_NM.get(index).copied()?;
    Some(Sight {
        centre,
        reach_nm: scale_nm * BARS,
        scale_nm,
    })
}

/// What the map of an open flight looks at.
pub(crate) fn flight_look(state: &State, suite: &Suite) -> Option<Sight> {
    let (index, steps) = open_map(state)?;
    look(suite.logs.flights.listed(index)?, steps)
}

/// Draws the map of the open flight in the place of the page.
pub(crate) fn draw_flight_map(
    p: &mut Painter<'_>,
    view: &View<'_>,
    area: Rect,
) -> Result<(), GlassError> {
    let Some((index, steps)) = open_map(view.state) else {
        return Ok(());
    };
    let suite = view.suite;
    let flight = suite.logs.flights.listed(index);
    let [corner, wide] = CHART;
    let chart = area.part(corner, wide);
    let seen = flight.and_then(|flight| look(flight, steps));
    let map = seen.map(|sight| {
        let framing = Framing::of_scale(chart, sight.scale_nm);
        looking_at(sight.centre, 0.0, framing)
    });
    if let Some(map) = map {
        p.map(ground(view, "page", map));
    }
    p.scene(|ui| {
        let window = area.inset(2.5);
        let title = "Flight Log";
        for part in area.around(window) {
            ui.canvas.fill(part, Theme::BLACK);
        }
        ui.window_round(window, title, Some(Act::Nothing), |_| chart);
        if map.is_none() {
            ui.canvas.fill(chart, Theme::BLACK);
        }
        let Some(flight) = flight else {
            forms::nothing(ui, chart, "No such flight");
            return;
        };
        let [x, y] = FACTS;
        told(ui, suite, flight, pt(area.x + x, area.y + y));
    })?;
    let Some((flight, map)) = flight.zip(map) else {
        return Ok(());
    };
    small_map(p, view, &map)?;
    p.scene(|ui| {
        let zoom = |by: i32| {
            let steps = steps.saturating_add(by).clamp(-20, 20);
            Act::Instead(Popup::Tool(Tool::FlightMap(index, steps)))
        };
        cross_failed(ui, view, chart);
        zoom_buttons(ui, chart, [zoom(1), zoom(-1)]);
        scale(ui, &map, Shows::on(view, &map).ground(), 0.0);
    })?;
    p.scene(|ui| ui.clip(chart, |ui| flown::flight(ui.canvas, &map, &flight.path)))
}

/// The lines beneath the map.
fn told(ui: &mut Ui<'_, '_, Act>, suite: &Suite, flight: &Flight, from: Point) {
    let clock = |utc: Option<f64>| {
        let known = utc.map(|utc| time_of_day(suite, utc).shown());
        known.map_or_else(
            || ("__:__".to_owned(), String::new()),
            |at| (at.text, at.unit.to_owned()),
        )
    };
    let to = if flight.to.is_empty() {
        "Current Flight"
    } else {
        &flight.to
    };
    let nothing = String::new;
    let times = vec![
        clock(flight.began_utc_s),
        (" - ".to_owned(), nothing()),
        clock(flight.ended_utc_s),
    ];
    let one = |value: String| vec![(value, nothing())];
    let length = (distance(flight.distance_nm), "NM".to_owned());
    // The line, where the name is and where the value begins.
    let lines = [
        (0.0, ("Date", 0.0), 95.0, one(began(suite, flight))),
        (0.0, ("", 0.0), 293.0, times),
        (1.0, ("From", 0.0), 95.0, one(flight.from.clone())),
        (1.0, ("To", 279.0), 339.0, one(to.to_owned())),
        (
            2.0,
            ("Hours", 0.0),
            95.0,
            one(hours(suite, flight.lasted_s)),
        ),
        (3.0, ("Distance", 0.0), 95.0, vec![length]),
    ];
    let style = bold(PageCaps::ROW, Theme::WHITE).left();
    for (row, (name, x), tab, value) in lines {
        let y = from.y + row * 22.0;
        ui.canvas.text(pt(from.x + x, y), style, name);
        let mut at = pt(from.x + tab, y);
        for (figure, unit) in &value {
            at.x = forms::measured_from(ui, at, style, (figure, unit));
        }
    }
}
