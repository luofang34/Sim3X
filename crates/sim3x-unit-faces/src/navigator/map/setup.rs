//! The lists of what the crew can set for the map (sec. 8.1.2; fig. 8-11).

use sim_glass::{Canvas, PageCaps, Point, Rect, Theme, pt};
use sim3x_navigator::{MapSetupLine, MapSetupView, MapTab, MapTouch, Touch};

use super::super::direct::{OTHER, chosen_tab, tab_frame};
use super::super::entries::{row, shown};
use super::super::keys::{Key, Look};
use crate::faces::bold;

const TITLE: Point = pt(274.0, 12.0);
/// The tabs on both sides of the list, and the frame round it.
const TABS: [Rect; 2] = [
    Rect::new(76.0, 27.0, 80.0, 221.0),
    Rect::new(392.0, 27.0, 80.0, 221.0),
];
const IN_A_COLUMN: usize = 3;
const FRAME: Rect = Rect::new(158.0, 24.0, 232.0, 226.0);
/// The lines in view, beside which the slider has its place.
pub(in crate::navigator) const LIST: Rect = Rect::new(168.0, 32.0, 204.0, 210.0);

fn tabs() -> impl Iterator<Item = (Rect, MapTab)> {
    let columns = MapTab::ALL.chunks(IN_A_COLUMN).zip(TABS);
    columns.flat_map(|(tabs, column)| {
        let tabs = tabs.iter().enumerate();
        tabs.map(move |(nth, tab)| (column.cell([1, IN_A_COLUMN], [0, nth], 6.0), *tab))
    })
}

pub(super) fn keys(page: &MapSetupView) -> Vec<Key> {
    let tabs = tabs().map(|(place, tab)| (place, Look::Bare, MapTouch::Tab(tab)));
    let lines = shown(&page.lines).map(|(nth, line)| {
        let place = row(LIST, page.lines.len(), nth);
        match line {
            MapSetupLine::Item(item, value) => {
                let look = Look::Value(item.as_str().to_owned(), value.to_owned());
                (place, look, MapTouch::Item(item))
            }
            MapSetupLine::Usual => {
                let look = Look::Words("Restore Defaults".to_owned(), false);
                (place, look, MapTouch::Usual)
            }
        }
    });
    let keys = tabs.chain(lines);
    keys.map(|(place, look, touch)| Key::new(place, look, Touch::Map(touch)))
        .collect()
}

pub(super) fn draw(canvas: &mut Canvas<'_>, page: &MapSetupView) {
    canvas.text(TITLE, bold(PageCaps::LABEL, Theme::WHITE), "Map Setup");
    tab_frame(canvas, FRAME);
    for (place, tab) in tabs() {
        if tab == page.tab {
            chosen_tab(canvas, place, FRAME);
        } else {
            canvas.rounded(place, 6.0, Some(OTHER), None);
        }
        let style = bold(PageCaps::LABEL, Theme::BLACK);
        canvas.text_fitted(place.centre(), style, place.w - 8.0, tab.as_str());
    }
}
