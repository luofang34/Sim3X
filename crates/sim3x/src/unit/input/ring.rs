//! What the inner ring of a knob does on a page, and what a press of it does there.

use sim_glass::{HitRegion, Rect};

use sim3x_avionics::Suite;
use sim3x_avionics::navdata::PointKind;

use crate::unit::DisplayUnit;
use crate::unit::act::waypoint_tab::CHARTS;
use crate::unit::act::{Act, Entry, HazardAct, MapAct, Page, PointFor, Popup, Tabs};
use crate::unit::page;
use crate::unit::state::ChartAct;

impl DisplayUnit {
    /// Moves the knob's cursor over what can be pressed on top.
    pub(super) fn move_focus(&mut self, by: i32) {
        let count = self.focusable().count();
        if count == 0 {
            return;
        }
        let last = count as i32 - 1;
        let next = match self.on_knob() {
            Some(at) => at as i32 + by,
            None if by > 0 => 0,
            None => last,
        };
        if (0..=last).contains(&next) {
            self.state.focus = Some(next as usize);
            return;
        }
        // Past the last row in sight the list moves instead.
        self.state.focus = Some(next.clamp(0, last) as usize);
        let list = self.hits.iter().rev().find_map(|hit| match hit.action {
            Act::Scroll(list, limit) => Some((list, limit)),
            _ => None,
        });
        if let Some((list, limit)) = list {
            self.state.scroll_by(list, by.signum() as f32 * 48.0, limit);
        }
    }

    /// The regions the knob's cursor moves over, topmost window only.
    pub(in crate::unit) fn focusable(&self) -> impl Iterator<Item = &sim_glass::HitRegion<Act>> {
        self.hits.iter().skip(self.top_from).filter(|hit| {
            !matches!(
                hit.action,
                Act::Nothing
                    | Act::Scroll(..)
                    | Act::Slide(_)
                    | Act::Map(MapAct::Look)
                    | Act::Chart(ChartAct::Look(_))
            )
        })
    }

    /// What the inner ring and a press of it do on the page of an airport.
    pub(in crate::unit) fn on_airport(&self, suite: &Suite) -> Option<&'static str> {
        let state = &self.state;
        let point = state.subject(suite)?;
        if state.page != Page::Waypoint || point.kind != PointKind::Airport {
            return None;
        }
        let detail = self.cache.detail(&point.ident);
        let charts = detail.is_some_and(|detail| !detail.charts.is_empty());
        if state.tab(Tabs::Waypoint) != CHARTS || !charts {
            Some("Tab / Edit WPT")
        } else if state.chart.expanded && state.host.charts {
            Some("Zoom Chart")
        } else {
            Some("Tab / Chart")
        }
    }

    /// The tabs down the side of the page, in their order.
    fn tabs(&self) -> impl Iterator<Item = usize> + '_ {
        let hits = self.hits.iter().skip(self.top_from);
        hits.filter_map(|hit| match hit.action {
            Act::Tab(Tabs::Waypoint, tab) => Some(tab),
            _ => None,
        })
    }

    /// Turns the tabs of the page on by `by`, if it has any.
    pub(super) fn turn_tab(&mut self, by: i32) -> bool {
        let tabs: Vec<usize> = self.tabs().collect();
        if tabs.is_empty() {
            return false;
        }
        let open = self.state.tab(Tabs::Waypoint);
        let at = tabs.iter().position(|tab| *tab == open).unwrap_or(0) as i32;
        let next = (at + by).clamp(0, tabs.len() as i32 - 1) as usize;
        if let Some(tab) = tabs.get(next) {
            self.turn_to_tab(Tabs::Waypoint, *tab);
        }
        true
    }

    /// The button that chooses a chart.
    fn chooser(&self) -> Option<usize> {
        if self.state.page != Page::Waypoint || self.state.tab(Tabs::Waypoint) != CHARTS {
            return None;
        }
        let is_choice = |hit: &HitRegion<Act>| matches!(hit.action, Act::Open(Popup::Choices(_)));
        self.focusable().position(is_choice)
    }

    /// What a press of the knob is for on the page of a waypoint while the knob has not been
    /// moved to anything: the choice of its chart, and otherwise which waypoint it is.
    pub(in crate::unit) fn on_waypoint(&self) -> Option<usize> {
        if self.state.page != Page::Waypoint || !self.state.popups.is_empty() || self.charted() {
            return None;
        }
        let other = Act::Enter(Entry::Point(PointFor::Look));
        let head = || self.focusable().position(|hit| hit.action == other);
        self.chooser().or_else(head)
    }

    /// Whether a press of the knob goes on to the next product of the weather page. It does
    /// not while something is pointed at on the map.
    pub(in crate::unit) fn changes_weather(&self) -> bool {
        let state = &self.state;
        state.page == Page::Weather
            && state.popups.is_empty()
            && state.focus.is_none()
            && state.map.cursor.is_none()
    }

    pub(super) fn change_weather(&mut self) {
        let next = page::next_product(&self.state);
        self.turn_to_tab(Tabs::Weather, next);
    }

    /// The box round the keys whose work the inner ring does: those of the page's range.
    pub(in crate::unit) fn zoomed_by_ring(&self) -> Option<Rect> {
        if !self.state.popups.is_empty() || !(self.maps() || self.charted()) {
            return None;
        }
        let is_key = |act: &Act| {
            matches!(
                act,
                Act::Map(MapAct::Zoom(_) | MapAct::Recentre)
                    | Act::Hazard(HazardAct::ZoomTraffic(_))
                    | Act::Chart(ChartAct::Zoom(_))
            )
        };
        let keys = self.hits.iter().filter(|hit| is_key(&hit.action));
        keys.map(|hit| hit.rect).reduce(|all, key| {
            let (x, y) = (all.x.min(key.x), all.y.min(key.y));
            let (right, bottom) = (all.right().max(key.right()), all.bottom().max(key.bottom()));
            Rect::new(x, y, right - x, bottom - y)
        })
    }
}
