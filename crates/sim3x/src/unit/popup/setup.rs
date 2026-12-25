//! The setup pages.

use sim_glass::{PAGE_BAND, Rect, Ui};

mod alarms;
mod bar;
mod devices;
mod display;
mod flying;
mod rows;
mod units;

pub(crate) use devices::menu as devices_menu;
pub(crate) use units::position_menu;

use sim3x_avionics::command::{Command, Setting};

use super::super::View;
use super::super::act::{Act, Setup};
use super::super::forms::{self, Row};
use super::super::symbols::{self, Sign};

/// Draws a page of the setup.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, window: Rect, page: Setup) {
    let (title, rows) = match page {
        Setup::Devices => return devices::draw(ui, view, window),
        Setup::PairedDevices => return devices::paired(ui, view, window),
        Setup::DataBar => ("Data Bar Setup", bar::rows(view)),
        Setup::Display => ("Display Setup", display::rows(view)),
        Setup::Sound => ("Sound Setup", display::sound(view)),
        Setup::Units => ("Units Setup", units::rows(view)),
        Setup::Time => ("Time Setup", units::time(view)),
        // It has a map: see `draw_mapped`.
        Setup::Map => return,
        Setup::Position => ("Position Setup", units::position(view)),
        Setup::Alarms => ("Alarms Setup", alarms::rows(view)),
        Setup::Airspace => ("Airspace Alarms", alarms::airspace(view)),
        Setup::Pfd => ("PFD Setup", flying::pfd(view)),
        Setup::Transponder => ("Transponder Setup", flying::transponder(view)),
        Setup::Autopilot => ("Autopilot Setup", flying::autopilot(view)),
        Setup::Director => ("Flight Director Setup", flying::director(view)),
        Setup::Navigation => ("Navigation Setup", flying::navigation(view)),
        Setup::Keyboard => ("Keyboard Setup", flying::keyboard(view)),
        Setup::Engine => ("Engine Setup", flying::engine(view)),
    };
    let body = titled(ui, window, title, Sign::Setup(page));
    rows::draw(ui, view.state, body, &rows);
}

/// Draws the page itself with `title`, before which its `sign` stands.
fn titled(ui: &mut Ui<'_, '_, Act>, window: Rect, title: &str, sign: Sign) -> Rect {
    let body = ui.page(window, "", Act::Nothing);
    let band = window.split_top(PAGE_BAND).0;
    forms::titled(ui, band, title, sign.wide(), |canvas, at| {
        symbols::sign(canvas, at, sign);
    });
    body
}

fn set(setting: Setting) -> Act {
    Act::Send(Command::Set(setting))
}

/// A setting that is one of two things, each a part of its button: the second of `names`
/// is what it is while `on`.
fn either<G: Clone>(
    group: &G,
    name: &'static str,
    on: bool,
    names: [&'static str; 2],
    put: impl Fn(&mut G, bool) -> Setting,
) -> Row {
    let sides = [false, true].into_iter().zip(names).map(|(value, side)| {
        let mut changed = group.clone();
        let act = set(put(&mut changed, value));
        (side.to_owned(), value == on, act)
    });
    Row::Buttons(name.to_owned(), sides.collect())
}

/// A choice among the values of a group of settings.
fn choice<G: Clone, T: Copy + PartialEq>(
    group: &G,
    name: &str,
    now: T,
    values: &[(&str, T)],
    put: impl Fn(&mut G, T) -> Setting,
) -> Row {
    let chosen = values.iter().position(|(_, value)| *value == now);
    let options = values
        .iter()
        .map(|(label, value)| {
            let mut changed = group.clone();
            let setting = put(&mut changed, *value);
            ((*label).to_owned(), Act::SendClose(Command::Set(setting)))
        })
        .collect();
    Row::choice(name, chosen.unwrap_or(0), options)
}
