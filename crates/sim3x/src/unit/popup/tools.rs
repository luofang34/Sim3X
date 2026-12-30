//! The logs, the stored waypoints and weight and balance; and the menu of the tools.

mod balance;
mod flight_log;
mod messages;
mod proximity;
mod track_log;

use sim_glass::{PAGE_BAND, Rect, Theme, Ui};
use sim3x_avionics::command::Command;
use sim3x_avionics::suite::configuration::ConfigurationCommand;

use super::super::View;
use super::super::act::{Act, Tabs, Tool};
use super::super::forms::{self, Row};
use super::super::symbols::{self, Sign};
use super::{boards, card, cleaning, crew_alerts, databases, fuel_flow, stored, user_points};

pub(super) use flight_log::draw_flight_map;
pub(crate) use flight_log::flight_look;
pub(super) use messages::messages;

/// Draws a tool.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect, tool: Tool) {
    let (title, tiles) = match tool {
        Tool::StoredPlans => ("Flight Plan List", Vec::new()),
        Tool::UserPoints => ("User Waypoints", Vec::new()),
        Tool::TrackLog => ("Track Log", Vec::new()),
        Tool::FlightLog | Tool::FlightMap(..) => ("Flight Log", Vec::new()),
        Tool::WeightBalance => ("Weight & Balance", Vec::new()),
        Tool::Databases => ("Database Information", Vec::new()),
        Tool::CrewAlerts => ("CAS Messages", Vec::new()),
        Tool::More => return boards::tools(ui, view, window),
        Tool::WeightConfiguration => return balance::configuration(ui, view, window),
        Tool::DataLogConfiguration => {
            return data_log_configuration(ui, view, window);
        }
        Tool::Cleaning { right } => return cleaning::draw(ui, right),
        Tool::FlowCalibration => return fuel_flow::draw(ui, view, window),
        Tool::UpdateDatabases => return databases::updates(ui, view, window),
        Tool::SaveTrack(_) => ("Save Active Track", Vec::new()),
        Tool::SavedTrack(_) => ("Saved Track", Vec::new()),
    };
    let sign = sign(tool);
    let inside = if !is_page(tool) {
        ui.window(window, title, Some(Act::Nothing))
    } else {
        let lettered = if sign.is_some() { "" } else { title };
        let body = ui.page(window, lettered, Act::Nothing);
        let to_the_edge = matches!(
            tool,
            Tool::WeightBalance
                | Tool::FlightLog
                | Tool::TrackLog
                | Tool::StoredPlans
                | Tool::Databases
        );
        if to_the_edge {
            body
        } else {
            body.inset(super::MARGIN)
        }
    };
    if let Some(sign) = sign {
        let band = window.split_top(PAGE_BAND).0;
        forms::titled(ui, band, title, sign.wide(), |canvas, at| {
            symbols::sign(canvas, at, sign);
        });
    }
    let body = super::footer(ui, inside, tiles);
    match tool {
        Tool::StoredPlans => stored::list(ui, view, body),
        Tool::UserPoints => points(ui, view, body),
        Tool::TrackLog => track_log::list(ui, view, body),
        Tool::FlightLog => flight_log::list(ui, view, body),
        // It is drawn in the place of the page: see `draw_mapped`.
        Tool::FlightMap(..) => {}
        Tool::WeightBalance => balance::draw(ui, view, body),
        Tool::Databases => databases::information(ui, view, body),
        Tool::SaveTrack(part) => track_log::save(ui, view, body, part),
        Tool::SavedTrack(index) => track_log::saved(ui, view, body, index),
        Tool::CrewAlerts => crew_alerts::draw(ui, view, body),
        Tool::More
        | Tool::WeightConfiguration
        | Tool::DataLogConfiguration
        | Tool::Cleaning { .. }
        | Tool::UpdateDatabases
        | Tool::FlowCalibration => {}
    }
}

/// Data Log Configuration page (190-02472-00 Rev. F, sec. 8.8).
fn data_log_configuration(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect) {
    let body = boards::headed(ui, window, ("Data Log Configuration", Sign::Scope));
    ui.canvas.fill(body, Theme::BENEATH);
    let Some(set_up) = view.suite.status.display.configuration() else {
        return;
    };
    let toggle = Act::Send(Command::Configure(ConfigurationCommand::DataLogging(
        !set_up.data_logging,
    )));
    let rows = [Row::switch("Data Logging", set_up.data_logging, toggle)];
    forms::form(
        ui,
        view.state,
        super::super::act::ListId::Popup,
        body.inset(super::MARGIN),
        &rows,
    );
}

/// Whether a tool has a page of its own. The others are windows over the page.
pub(super) const fn is_page(tool: Tool) -> bool {
    !matches!(
        tool,
        Tool::FlowCalibration | Tool::SaveTrack(_) | Tool::SavedTrack(_)
    )
}

/// The sign before the title of a tool that has one.
const fn sign(tool: Tool) -> Option<Sign> {
    match tool {
        Tool::WeightBalance => Some(Sign::Scales),
        Tool::FlightLog => Some(Sign::Book),
        Tool::TrackLog => Some(Sign::Track),
        Tool::Databases => Some(Sign::Discs),
        _ => None,
    }
}

/// The rows of a tool's menu.
pub(super) fn menu(view: &View<'_>, tool: Tool) -> Vec<Row> {
    match tool {
        Tool::StoredPlans => super::stored::list_menu(view),
        Tool::TrackLog => track_log::menu(view),
        Tool::SavedTrack(index) => track_log::saved_menu(view, index),
        Tool::FlightLog => flight_log::menu(view),
        Tool::FlightMap(index, _) => flight_log::map_menu(view, index),
        Tool::WeightBalance => balance::menu(view),
        Tool::UserPoints if view.state.tab(Tabs::UserPoints) == 0 => user_menu(view),
        Tool::UserPoints => proximity::menu(view),
        _ => Vec::new(),
    }
}

/// The stored waypoints, and those with a circle around them.
fn points(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, area: Rect) {
    let names = ["Waypoints", "Proximity"];
    let body = forms::tabs(ui, view.state, area, Tabs::UserPoints, &names);
    if view.state.tab(Tabs::UserPoints) == 0 {
        user_points::list(ui, view, body);
    } else {
        proximity::list(ui, view, body);
    }
}

/// The menu of the stored waypoints.
fn user_menu(view: &View<'_>) -> Vec<Row> {
    let mark = |fix: sim3x_avionics::sensed::GpsFix| {
        let mark = Act::All(vec![Act::Close, user_points::mark_here(view, fix.at)]);
        Row::Button("Mark Present Position".to_owned(), mark)
    };
    let mark = view.suite.sensed.gps.map(mark).into_iter();
    mark.chain(card::points_menu(view)).collect()
}
