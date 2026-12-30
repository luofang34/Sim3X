//! The lists that are longer than their window: where the rows stand that move, and the slider
//! beside them that tells which of them are in view (sec. 1.7.4; fig. 3-31, 14-19, 15-1 and 15-41).

use sim_glass::{Canvas, Point, Rect, Theme};
use sim3x_navigator::{
    InfoView, NearestView, PageView, PlanPageView, RemindersView, Right, ScrollKeys, UtilitiesView,
    View,
};

use super::entries::{self, GAP, ROWS, VALUES};
use super::{
    airway, catalog, direct, hazards, map, prediction, preview, reminders, settings, user,
};

/// How wide the slider is.
const WIDE: f32 = 3.0;
/// As short as it gets in the longest list. Assumed.
const LEAST: f32 = 10.0;
/// How far from the slider a finger still has hold of it. Assumed.
const REACH: f32 = 8.0;

/// The window through which a list is seen.
#[derive(Debug, Clone, Copy)]
pub(super) struct Window {
    /// Its rows.
    pub(super) rows: Rect,
    /// What is left between two of them.
    pub(super) gap: f32,
    /// How far the slider is from them.
    pub(super) beside: f32,
}

impl Window {
    /// That of a list whose slider stands right beside its rows.
    pub(super) const fn of(rows: Rect) -> Self {
        Self {
            rows,
            gap: GAP,
            beside: 1.0,
        }
    }
}

/// The list of a page, as far as it is moved.
pub(super) struct Listed {
    window: Window,
    keys: ScrollKeys,
}

impl Listed {
    /// That on the page of `view`: none on one whose rows stay where they are.
    pub(super) fn on(view: &View) -> Option<Self> {
        let keys = match (&view.right, &view.page) {
            (Right::Scroll(keys), _) => *keys,
            // At the right of a picture are the keys for its scale.
            (_, PageView::Planning(PlanPageView::Preview(page))) => page.scroll,
            _ => return None,
        };
        Some(Self {
            window: window(&view.page),
            keys,
        })
    }

    /// How far apart the rows are, pixels.
    fn pitch(&self) -> f32 {
        let Window { rows, gap, .. } = self.window;
        (rows.h + gap) / self.keys.in_view.max(1) as f32
    }

    /// How many rows are out of view.
    fn hidden(&self) -> usize {
        self.keys.rows.saturating_sub(self.keys.in_view)
    }

    /// The slider: none where the whole list is in view (fig. 6-5). It is to the window what the
    /// rows in view are to the list.
    fn slider(&self) -> Option<Rect> {
        let hidden = self.hidden();
        if hidden == 0 {
            return None;
        }
        let Window { rows, beside, .. } = self.window;
        let part = self.keys.in_view as f32 / self.keys.rows as f32;
        let high = (rows.h * part).max(LEAST);
        let above = (rows.h - high) * self.keys.first as f32 / hidden as f32;
        Some(Rect::new(rows.right() + beside, rows.y + above, WIDE, high))
    }

    /// How many rows down the list goes for each pixel that a finger goes down which came to the
    /// screen at `start`: none for one that came down beside the list. What the finger pulls down
    /// comes from further up; the slider goes the way of the list itself.
    pub(super) fn rows_for_a_pixel(&self, start: Point) -> Option<f32> {
        let rows = self.window.rows;
        if rows.contains(start) {
            return Some(-1.0 / self.pitch());
        }
        let slider = self.slider()?;
        let wide = slider.right() + REACH - rows.right();
        let room = Rect::new(rows.right(), rows.y, wide, rows.h);
        room.contains(start)
            .then(|| self.hidden() as f32 / (rows.h - slider.h))
    }

    pub(super) fn draw(&self, canvas: &mut Canvas<'_>) {
        if let Some(slider) = self.slider() {
            canvas.fill(slider, Theme::WHITE);
        }
    }
}

/// The window of the list on `page`.
fn window(page: &PageView) -> Window {
    match page {
        PageView::Home(_) | PageView::System(_) | PageView::Nearest(NearestView::Menu(_)) => {
            settings::ROWS_OF_TILES
        }
        PageView::Utilities(page) => match page {
            UtilitiesView::Descent(_) | UtilitiesView::Stretch(_) => Window::of(ROWS),
            UtilitiesView::Checklists(page) => match page {
                sim3x_navigator::ChecklistsView::List(_) => Window::of(super::checklists::LIST),
                _ => Window::of(ROWS),
            },
            UtilitiesView::Logs(_) => Window::of(ROWS),
            UtilitiesView::Date(page) => {
                let rows = page.list.map(|list| prediction::rows_of(list.part));
                Window::of(rows.unwrap_or(ROWS))
            }
            UtilitiesView::Reminders(RemindersView::List(_)) => Window::of(reminders::LINES),
            _ => settings::ROWS_OF_TILES,
        },
        PageView::Owns(_) => Window::of(entries::OWN),
        PageView::Choice(page) => Window::of(entries::values_of(page)),
        PageView::Info(InfoView::Runways(_) | InfoView::Vrps(_) | InfoView::Notices(_)) => {
            Window::of(VALUES)
        }
        PageView::Settings(page) => settings::window(page.page),
        PageView::User(_) => Window::of(user::LIST),
        PageView::Map(_) => Window::of(map::LIST),
        PageView::Hazards(_) => Window::of(hazards::LIST),
        PageView::Planning(page) => match page {
            PlanPageView::Direct(_) => Window::of(direct::inside()),
            PlanPageView::AirwayList(_) => Window::of(airway::LIST),
            PlanPageView::Preview(page) => preview::window(page),
            PlanPageView::Catalog(_) => Window::of(catalog::LIST),
            _ => Window::of(ROWS),
        },
        _ => Window::of(ROWS),
    }
}
