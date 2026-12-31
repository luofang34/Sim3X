//! Windows over the page.

mod boards;
mod card;
mod cleaning;
mod crew_alerts;
mod databases;
mod direct;
mod emergency;
mod feature;
mod find;
mod fuel_flow;
mod hazards;
mod hold;
mod lean;
mod menus;
mod modes;
mod navigator;
mod options;
mod plan;
mod point;
mod procedures;
mod radios;
mod received;
mod setup;
mod stored;
mod tools;
mod user_points;
mod vnav;

pub(crate) use boards::configuration;
pub(crate) use databases::{ABOUT_ALL, ABOUT_GROUND, draw as databases};
pub(crate) use find::{row as find_row, unknown as find_unknown};
pub(crate) use menus::{has_menu, procedures_airport};
pub(crate) use options::chooser;
pub(crate) use plan::limit;
#[cfg(test)]
pub(crate) use radios::choose_radio;
pub(crate) use radios::{frequency, offer};
pub(crate) use setup::{devices_menu, position_menu};
pub(crate) use tools::flight_look;
pub(crate) use user_points::{deleting, editing, is_stored, mark_here, new_user_point, storing};

use sim_glass::{ButtonLook, GlassError, PageCaps, Rect, Theme, Ui, pt};

use sim3x_avionics::Suite;
use sim3x_avionics::aircraft::StartupExtent;

use super::View;
use super::act::{Act, Choices, HazardWindow, ListId, PlanWindow, PointWindow, Popup, Setup, Tool};
use super::data_bar;
use super::eis;
use super::forms::{self, GAP, Tile};
use super::page;
use super::painter::{Painter, SCREEN};
use super::screen;
use super::state::State;
use super::style::bold;

/// Between the edge of a page of its own and what is on it, pixels.
const MARGIN: f32 = 7.0;

/// Whether `popup` is a page of its own, as the menus, the setup and the tools are: it takes the whole
/// half and the bar of the page with it. The others are windows over the page.
pub(crate) const fn is_page(popup: &Popup) -> bool {
    match popup {
        Popup::MainMenu
        | Popup::SetupMenu
        | Popup::Setup(_)
        | Popup::Messages
        | Popup::Hazard(HazardWindow::DataLink)
        | Popup::Plan(PlanWindow::Stored(_)) => true,
        Popup::Tool(tool) => tools::is_page(*tool),
        _ => false,
    }
}

/// Whether `popup` is one of the menus whose buttons have signs.
pub(crate) const fn is_board(popup: &Popup) -> bool {
    matches!(
        popup,
        Popup::MainMenu | Popup::SetupMenu | Popup::Tool(Tool::More)
    )
}

/// Darkens the page a window stands over, with its bar. The flight instruments stay as they
/// are.
pub(crate) fn veil(ui: &mut Ui<'_, '_, Act>, view: &View<'_>) {
    if view.suite.status.display.configuration().is_some() {
        ui.canvas.fill(SCREEN, Theme::VEIL);
    } else if view.state.split {
        ui.canvas.fill(area(view.suite), Theme::VEIL);
    }
}

/// Where windows stand: over the page, or where one would be.
pub(crate) fn area(suite: &Suite) -> Rect {
    let page = screen::panes(suite, true).page;
    page.unwrap_or(SCREEN)
}

/// Where `popup` stands. The graph and the stations of weight and balance lie side by side
/// over the whole of the flight instruments. Where the start-up page has the whole screen there
/// is nothing yet that a window has to stand beside, nor is there in the configuration mode.
fn place(view: &View<'_>, popup: &Popup) -> Rect {
    if view.suite.status.display.configuration().is_some() {
        return SCREEN.split_bottom(data_bar::STATUS_H).0;
    }
    let alone = view.suite.aircraft.startup == StartupExtent::Whole;
    if view.state.starting && alone {
        return SCREEN;
    }
    let half = area(view.suite);
    if view.state.split || *popup != Popup::Tool(Tool::WeightBalance) {
        return half;
    }
    let strip = eis::width(&view.suite.aircraft);
    Rect::new(strip, half.y, SCREEN.w - strip, half.h)
}

/// The place of the window or of the page `popup` on the screen. A window stands in the middle
/// of the half, and ends where the bar of the page begins.
fn outline(view: &View<'_>, popup: &Popup) -> Rect {
    let area = place(view, popup);
    if is_page(popup) {
        return area;
    }
    let [w, h] = match popup {
        Popup::PageMenu => menus::page_size(view),
        Popup::WindowMenu => menus::window_size(view),
        Popup::Emergency => emergency::size(view.suite),
        Popup::Hazard(about) => hazards::size(view, about),
        Popup::PfdOptions => options::size(view.suite),
        popup => size(popup),
    };
    let (body, _) = area.split_bottom(page::BAR_H);
    let window = Rect::centred(area.centre(), w.min(area.w - 8.0), h.min(body.h - 13.0));
    let y = window.y.min(body.bottom() - window.h);
    Rect::new(window.x, y, window.w, window.h)
}

/// Size of a window, pixels, no larger than its area.
fn size(popup: &Popup) -> [f32; 2] {
    match popup {
        Popup::Pad(pad) => super::pad::size(pad),
        Popup::Choices(choices) => {
            let rows = choices.options.len().min(10) as f32;
            [360.0, 56.0 + rows * forms::ROW]
        }
        Popup::Confirm { .. } => [380.0, 210.0],
        Popup::Timer => [300.0, 126.0],
        Popup::Audio => radios::AUDIO,
        Popup::SelectPage => menus::SELECT_PAGE,
        Popup::Radio(which) => radios::size(which),
        Popup::Plan(PlanWindow::Point(_)) => [400.0, 560.0],
        Popup::Plan(PlanWindow::Hold) => hold::SIZE,
        Popup::Plan(PlanWindow::Approach | PlanWindow::Options(_)) => [380.0, 340.0],
        Popup::Plan(PlanWindow::Received(_)) => received::SIZE,
        Popup::Card(_) => [440.0, 420.0],
        Popup::ModeController => modes::SIZE,
        Popup::Feature(_) => feature::SIZE,
        Popup::Point(
            PointWindow::Airspace(_) | PointWindow::Frequency(..) | PointWindow::Controllers(_),
        ) => [440.0, 360.0],
        Popup::Point(PointWindow::User(_)) => [500.0, 330.0],
        Popup::Point(PointWindow::Symbols(_)) => [420.0, 380.0],
        Popup::Tool(Tool::FlowCalibration) => fuel_flow::SIZE,
        Popup::Tool(Tool::SaveTrack(_) | Tool::SavedTrack(_)) => [460.0, 330.0],
        _ => [550.0, 637.0],
    }
}

/// The topmost open window with a map of its own, and the windows over it.
fn mapped(state: &State) -> Option<(&Popup, &[Popup])> {
    let has_map = |popup: &Popup| {
        matches!(
            popup,
            Popup::Direct | Popup::Setup(Setup::Map) | Popup::Tool(Tool::FlightMap(..))
        )
    };
    let popups = state.popups.as_slice();
    let place = popups.iter().rposition(has_map)?;
    Some((popups.get(place)?, popups.get(place + 1..)?))
}

/// The topmost open window with a map of its own.
pub(crate) fn with_map(state: &State) -> Option<&Popup> {
    mapped(state).map(|(window, _)| window)
}

/// Draws the window with a map of its own over the whole of `area`, if one is open: the scenes
/// of a page or of another window beneath would lie over that map. Returns the windows over it.
pub(crate) fn draw_mapped<'v>(
    p: &mut Painter<'_>,
    view: &View<'v>,
    area: Rect,
) -> Result<Option<&'v [Popup]>, GlassError> {
    let Some((window, over)) = mapped(view.state) else {
        return Ok(None);
    };
    match window {
        Popup::Direct => direct::draw(p, view, area)?,
        Popup::Tool(_) => tools::draw_flight_map(p, view, area)?,
        _ => page::map_setup(p, view, area)?,
    }
    Ok(Some(over))
}

/// Draws `popup`.
pub(crate) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, popup: &Popup) {
    let window = outline(view, popup);
    // Nothing beneath the window is reached past its edge.
    ui.hit(place(view, popup), Act::Nothing);
    match popup {
        Popup::Pad(pad) => {
            super::pad::show(ui, view, pad, window);
        }
        Popup::Choices(choices) => choose(ui, view, window, choices),
        Popup::Confirm { question, act } => confirm(ui, window, question, act),
        Popup::PfdOptions => options::pfd(ui, view, window),
        Popup::Timer => options::timer(ui, view, window),
        Popup::Messages => tools::messages(ui, view, window),
        Popup::Field(place) => options::fields(ui, view, window, *place),
        Popup::Emergency => emergency::draw(ui, view, window),
        Popup::MainMenu => boards::main(ui, view, window),
        Popup::PageMenu => menus::page(ui, view, window),
        Popup::WindowMenu => menus::of_window(ui, view, window),
        Popup::SelectPage => menus::select_page(ui, view, window),
        Popup::SetupMenu => boards::setup(ui, view, window),
        Popup::ModeController => modes::draw(ui, view, window),
        Popup::Audio => radios::audio(ui, view, window),
        Popup::Radio(which) => radios::draw(ui, view, window, which),
        Popup::Setup(page) => setup::draw(ui, view, window, *page),
        Popup::Tool(tool) => tools::draw(ui, view, window, *tool),
        Popup::LeanAssist => lean::draw(ui, view, window),
        Popup::Hazard(about) => hazards::draw(ui, view, window, about),
        // It has a map: see `draw_mapped`.
        Popup::Direct => {}
        Popup::Vnav => vnav::draw(ui, view, window),
        Popup::Plan(plan) => plan::draw(ui, view, window, *plan),
        Popup::Card(which) => card::draw(ui, view, window, *which),
        Popup::Procedures { airport, kind } => {
            procedures::list(ui, view, window, airport, *kind);
        }
        Popup::Procedure { airport, key } => procedures::one(ui, view, window, airport, key),
        Popup::Find(what) => find::draw(ui, view, window, *what),
        Popup::Feature(told) => feature::draw(ui, view, window, told),
        Popup::Point(point) => point::draw(ui, view, window, point),
    }
    refusal(ui, view, window);
}

/// Why what was entered was not taken, at the foot of the window.
fn refusal(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect) {
    let Some(why) = view.state.refused else {
        return;
    };
    let plate = Rect::centred(
        pt(window.centre().x, window.y + 112.0),
        window.w - 40.0,
        24.0,
    );
    ui.canvas.fill(plate, Theme::YELLOW);
    ui.canvas.text_fitted(
        plate.centre(),
        bold(PageCaps::LABEL, Theme::BLACK),
        plate.w,
        why,
    );
}

fn choose(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect, choices: &Choices) {
    let inside = ui.window(window, &choices.title, Some(Act::Nothing));
    let place = (ListId::Popup, inside, forms::ROW);
    let count = choices.options.len();
    forms::list(ui, view.state, place, count, |ui, index, cell| {
        if let Some((name, act)) = choices.options.get(index) {
            let look = ButtonLook::default().selected(choices.chosen == Some(index));
            forms::valued(ui, cell.inset(2.0), name, look, act.clone());
        }
    });
}

/// What refuses stands at the left and what accepts at the right, here as in every window and
/// on the keypad.
fn confirm(ui: &mut Ui<'_, '_, Act>, window: Rect, question: &str, act: &Act) {
    let inside = ui.window(window, "Confirm", Some(Act::Nothing));
    let (words, buttons) = inside.split_bottom(56.0);
    let lines = forms::wrapped(
        ui,
        bold(PageCaps::ROW, Theme::WHITE),
        words.w - 20.0,
        question,
    );
    ui.lines(words, &lines.join("\n"), bold(PageCaps::ROW, Theme::WHITE));
    let yes = Act::All(vec![Act::Close, act.clone()]);
    let tiles = vec![Tile::new("No", Act::Close), Tile::new("Yes", yes)];
    forms::grid(ui, buttons, 2, 50.0, tiles);
}

/// The strip of buttons at the foot of a window, and what is left above it.
fn footer(ui: &mut Ui<'_, '_, Act>, inside: Rect, tiles: Vec<Tile>) -> Rect {
    if tiles.is_empty() {
        return inside;
    }
    let (body, strip) = inside.split_bottom(52.0);
    let count = tiles.len();
    let strip = Rect::new(strip.x, strip.y + 4.0, strip.w, strip.h - 4.0);
    forms::grid(ui, strip, count, strip.h, tiles);
    Rect::new(body.x, body.y, body.w, body.h - GAP)
}
