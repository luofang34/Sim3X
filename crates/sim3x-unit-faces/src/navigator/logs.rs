//! Read-only Flight Log page under Utilities (190-01004-03 Rev. P, sec. 14).

use sim_glass::{Canvas, PageCaps, Theme, pt};
use sim3x_navigator::{LOGS_IN_VIEW, LogEntry, LogsView};

use super::entries::{ROWS, frame, row};
use super::settings::title;
use crate::faces::bold;

pub(super) fn draw(canvas: &mut Canvas<'_>, page: &LogsView) {
    title(canvas, LogsView::TITLE);
    if page.total == 0 {
        let style = bold(PageCaps::ROW, Theme::LABEL);
        canvas.text(ROWS.centre(), style, "No Flights Logged");
        return;
    }
    for (nth, entry) in page.entries.into_iter().enumerate() {
        let Some(entry) = entry else { continue };
        let place = row(ROWS, LOGS_IN_VIEW, nth);
        draw_entry(canvas, place, entry);
    }
}

fn draw_entry(canvas: &mut Canvas<'_>, place: sim_glass::Rect, entry: LogEntry) {
    frame(canvas, place);
    let route = route_label(entry);
    let route_colour = if entry.is_active {
        Theme::MAGENTA
    } else {
        Theme::WHITE
    };
    let left = bold(PageCaps::ROW, route_colour).left();
    let y = place.centre().y;
    canvas.text_fitted(pt(place.x + 12.0, y), left, 180.0, &route);
    let minutes = (entry.duration_s / 60.0).max(0.0);
    let hours = (minutes / 60.0) as u32;
    let mins = (minutes % 60.0) as u32;
    let info = format!("{:.1} NM  {hours:02}:{mins:02}", entry.distance_nm.max(0.0));
    let right = bold(PageCaps::LABEL, Theme::CYAN).right();
    canvas.text_fitted(pt(place.right() - 12.0, y), right, 160.0, &info);
}

fn route_label(entry: LogEntry) -> String {
    let from = if entry.from.is_empty() {
        "----"
    } else {
        entry.from.as_str()
    };
    let to = if entry.is_active {
        "ACTIVE"
    } else if entry.to.is_empty() {
        "----"
    } else {
        entry.to.as_str()
    };
    format!("{from} > {to}")
}
