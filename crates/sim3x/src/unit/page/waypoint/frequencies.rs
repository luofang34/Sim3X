//! The frequencies of an airport or an airspace.

use sim_glass::{ButtonLook, PageCaps, Rect, Ui};

use sim3x_avionics::navdata::{AirportFrequency, NavPoint};

use super::super::super::View;
use super::super::super::act::{Act, ListId, PointWindow, Popup};
use super::super::super::forms;
use super::super::super::popup::{frequency, offer};

/// The name of a service and how much of it there is: `RX` when it can only be received, `TX`
/// when it can only be called, `PT` when it is not always there, a star when more is known of it.
fn name(service: &AirportFrequency) -> String {
    let marks = [
        service.usable.mark(),
        service.part_time.then_some("PT"),
        (!service.notes.is_empty()).then_some("*"),
    ];
    let mut name = service.service.clone();
    for mark in marks.into_iter().flatten() {
        name.push_str("  ");
        name.push_str(mark);
    }
    name
}

/// The tab; pressing a frequency offers it to a radio, and the button beside it tells what
/// else is known of it.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, area: Rect, point: &NavPoint) {
    let detail = view.cache.detail(&point.ident);
    let rows = detail.map_or(&[][..], |detail| &detail.airport.frequencies);
    list(ui, view, (ListId::Page, area), &point.ident, rows);
}

/// The services of one place, called by its name.
pub(crate) fn list(
    ui: &mut Ui<'_, '_, Act>,
    view: &View<'_>,
    (id, area): (ListId, Rect),
    of: &str,
    rows: &[AirportFrequency],
) {
    if rows.is_empty() {
        forms::nothing(ui, area, "No Frequencies");
        return;
    }
    let place = (id, area.inset(4.0), 46.0);
    forms::list(ui, view.state, place, rows.len(), |ui, index, cell| {
        let Some(row) = rows.get(index) else { return };
        let cell = cell.inset(2.0);
        let (tuned, about) = if row.notes.is_empty() {
            (cell, None)
        } else {
            let (tuned, about) = cell.split_left(cell.w - 46.0);
            (tuned, Some(about))
        };
        let called = format!("{of} {}", row.service);
        let called = called.trim_start();
        let act = offer(view.suite, called, row.khz);
        frequency(ui, tuned, &name(row), row.khz, act);
        if let Some(about) = about {
            let button = Rect::new(about.x + 4.0, about.y, about.w - 4.0, about.h);
            let title = format!("{called}  {:.3}", f64::from(row.khz) / 1_000.0);
            let window = PointWindow::Frequency(title, row.notes.clone());
            let look = ButtonLook::default().sized(PageCaps::ROW);
            ui.button(button, "i", look, Act::Open(Popup::Point(window)));
        }
    });
}
