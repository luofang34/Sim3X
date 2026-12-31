//! What a display remembers for itself: its page, its windows and its map. Everything
//! else is the avionics' and shared.

mod beside;
mod chart;
mod hazards;
mod hold;
mod look;
mod plans;

use std::collections::HashMap;

use sim3x_avionics::Suite;
use sim3x_avionics::earth::{LatLon, wrap_180};
use sim3x_avionics::navdata::{NavPoint, PointKind};
use sim3x_avionics::suite::settings::{DisplaySetup, Inset, Side, StartupPage};

use super::act::{ListId, Nearest, Page, PointFor, Popup, Tabs};
use super::cache::Cache;
use super::draft::Draft;
use super::host::Host;
use super::level::VolumeWatch;
use super::notice::Advised;

pub(crate) use beside::Beside;
pub(crate) use chart::{ChartAct, ChartLook, Extent};
pub(crate) use hazards::{HazardLook, look_ahead_s};
pub(crate) use hold::{HoldDraft, HoldLegs, HoldTarget, HoldWay, parse_hhmm, parse_mmss};
pub(crate) use look::{BAR_PX, BARS, MapLook, RANGES_NM, nearest_range, north_is_set};

/// What half the width of a small map spans at first, by its place in the list of ranges:
/// 8 nautical miles.
const FIRST_INSET: usize = 12;
/// The closest a small map can be, by its place there: its scale bar spans the least of all
/// ranges.
const CLOSEST_INSET: i32 = 2;

/// Scale bars across half the width of a small map.
pub(crate) const INSET_BARS: f64 = 148.4 / BAR_PX;
/// Seconds the heading stays drawn on the map's compass arc.
const HEADING_S: f64 = 10.0;
/// How far the heading turns before it is drawn again, degrees.
const TURNED_DEG: f64 = 10.0;

/// What the maps on the screen look at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Sight {
    pub(crate) centre: LatLon,
    /// What half of its width spans, nautical miles.
    pub(crate) reach_nm: f64,
    /// What its scale bar spans, nautical miles.
    pub(crate) scale_nm: f64,
}

/// A heading drawn on the map's compass arc.
#[derive(Debug, Clone, Copy, PartialEq)]
struct HeadingDrawn {
    heading_deg: f64,
    until_s: f64,
}

/// Screens the display can go back through.
const REMEMBERED: usize = 24;

/// What is on the screen, less the windows over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Screen {
    split: bool,
    page: Page,
}

/// What a display remembers for itself.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct State {
    /// The start-up page is still up.
    pub(crate) starting: bool,
    /// The host passes the start-up page.
    pub(crate) passing: bool,
    /// The flight instruments share the screen with a page.
    pub(crate) split: bool,
    pub(crate) page: Page,
    /// The last page that was not among the nearest.
    pub(crate) main_page: Page,
    /// The screens before this one, the last at the end.
    pub(crate) before: Vec<Screen>,
    pub(crate) popups: Vec<Popup>,
    pub(crate) map: MapLook,
    /// The flight plan that is being changed on the map.
    pub(crate) draft: Option<Draft>,
    /// Draft parameters for the user-defined hold editor popup.
    pub(crate) hold: Option<HoldDraft>,
    /// The terminal chart of the waypoint page.
    pub(crate) chart: ChartLook,
    /// What half the width of the inset maps spans, by window, as places in the list of
    /// ranges.
    pub(crate) inset_range: [usize; 2],
    /// The range of the map beside what is told of a place.
    pub(crate) beside: Beside,
    pub(crate) tabs: HashMap<Tabs, usize>,
    pub(crate) scrolls: HashMap<ListId, f32>,
    /// The widget the knob is on, counted among those that can be pressed.
    pub(crate) focus: Option<usize>,
    /// The knobs do their other job until this moment, seconds.
    pub(crate) other_until_s: Option<f64>,
    /// The waypoint the waypoint page shows.
    pub(crate) looked_up: Option<NavPoint>,
    /// The waypoint the direct-to window shows.
    pub(crate) direct: Option<NavPoint>,
    /// Why the last entry was not taken.
    pub(crate) refused: Option<&'static str>,
    /// What it was told of its host.
    pub(crate) host: Host,
    /// What it shows of the hazards.
    pub(crate) hazards: HazardLook,
    /// The volumes that changed lately.
    pub(crate) volumes: VolumeWatch,
    heading: Option<HeadingDrawn>,
    /// The accelerometer that came up by itself was put away.
    pub(crate) g_away: bool,
    /// When the present traffic alert began, seconds.
    pub(crate) traffic_since_s: Option<f64>,
    /// The message about the flight that stands over the page.
    pub(super) advised: Option<Advised>,
    /// What the pilot is looking for a waypoint on the map for.
    pub(crate) picking: Option<PointFor>,
    /// The kind of landmark the present position is given from.
    pub(crate) landmark: Option<PointKind>,
    /// The leg that the list of the flight plan was drawn up to.
    pub(crate) plan_leg: Option<usize>,
}

impl State {
    pub(crate) fn new() -> Self {
        Self {
            starting: true,
            passing: false,
            split: true,
            page: Page::Map,
            main_page: Page::Map,
            before: Vec::new(),
            popups: Vec::new(),
            map: MapLook::default(),
            draft: None,
            hold: None,
            chart: ChartLook::default(),
            inset_range: [FIRST_INSET; 2],
            beside: Beside::default(),
            tabs: HashMap::new(),
            scrolls: HashMap::new(),
            focus: None,
            other_until_s: None,
            looked_up: None,
            direct: None,
            refused: None,
            host: Host::new(),
            hazards: HazardLook::default(),
            volumes: VolumeWatch::default(),
            heading: None,
            g_away: false,
            traffic_since_s: None,
            advised: None,
            picking: None,
            landmark: None,
            plan_leg: None,
        }
    }

    /// Begins anew, as when power comes on. What the host draws stays as it is.
    pub(crate) fn restart(&mut self) {
        let host = std::mem::replace(&mut self.host, Host::new());
        *self = Self {
            host,
            ..Self::new()
        };
    }

    /// Follows what the avionics did since the last frame.
    pub(crate) fn follow(&mut self, suite: &Suite, now_s: f64) {
        if std::mem::take(&mut self.passing) && self.starting {
            self.begin(&suite.settings.display);
        }
        self.follow_start(suite);
        // A waypoint the pilot chose stays until the display would choose it too.
        let chosen = Self::chosen(suite).map(|point| (&point.ident, point.kind));
        let looked_up = self.looked_up.as_ref();
        if looked_up.map(|point| (&point.ident, point.kind)) == chosen {
            self.looked_up = None;
        }
        self.map.follow(suite);
        self.follow_plan(suite);
        self.beside.follow(self.beside(suite));
        let airport = self.subject(suite).map(|point| point.ident.to_string());
        self.chart.follow(airport.as_deref());
        self.follow_heading(suite, now_s);
        self.follow_received(suite);
        self.g_away &= super::pfd::calls_for_g(suite);
        let traffic = suite.hazards.traffic_alert();
        self.traffic_since_s = traffic.map(|_| self.traffic_since_s.unwrap_or(now_s));
        let window = self.starting || !self.popups.is_empty();
        self.advised = Advised::follow(self.advised, suite, window, now_s);
    }

    /// The heading comes up on the compass arc with the map, and again after a turn.
    fn follow_heading(&mut self, suite: &Suite, now_s: f64) {
        let arc = self.split && self.page == Page::Map && suite.settings.map.compass_arc;
        let heading = suite.sensed.attitude.and_then(|a| a.heading_deg);
        let Some(heading_deg) = heading.filter(|_| arc) else {
            self.heading = None;
            return;
        };
        let turned = |drawn: HeadingDrawn| wrap_180(heading_deg - drawn.heading_deg).abs();
        if self.heading.is_none_or(|drawn| turned(drawn) > TURNED_DEG) {
            self.heading = Some(HeadingDrawn {
                heading_deg,
                until_s: now_s + HEADING_S,
            });
        }
    }

    /// Whether the compass arc shows the heading now.
    pub(crate) fn heading_drawn(&self, now_s: f64) -> bool {
        self.heading.is_some_and(|drawn| now_s < drawn.until_s)
    }

    /// What the maps on the screen look at.
    pub(crate) fn sight(&self, suite: &Suite, cache: &Cache) -> Option<Sight> {
        let window = super::popup::with_map(self);
        if let Some(Popup::Tool(_)) = window {
            return super::popup::flight_look(self, suite);
        }
        // The setup of the map shows what the map's page looks at.
        let page = match window {
            Some(Popup::Setup(_)) => Page::Map,
            _ => self.page,
        };
        if let Some(beside) = self.sight_beside(suite, cache) {
            return Some(beside);
        }
        let here = suite.flight.last_fix.map(|fix| fix.at);
        if !self.split && window.is_none() {
            let insets = suite.settings.pfd.insets.iter().zip(self.inset_range);
            let maps = insets.filter(|(kind, _)| **kind == Inset::Map);
            let widest = maps.map(|(_, range)| range).max()?;
            let reach_nm = RANGES_NM.get(widest).copied()?;
            return here.map(|centre| Sight {
                centre,
                reach_nm,
                scale_nm: nearest_range(reach_nm / INSET_BARS),
            });
        }
        let subject = self.subject(suite).filter(|_| page == Page::Waypoint);
        let subject = subject.map(|point| point.at);
        let centre = self.map.centre.or(subject).or(here)?;
        Some(Sight {
            centre,
            reach_nm: self.map.range_nm(),
            scale_nm: self.map.scale_nm(),
        })
    }

    /// The waypoint its page shows: the one looked up, else the one the display chooses.
    pub(crate) fn subject<'a>(&'a self, suite: &'a Suite) -> Option<&'a NavPoint> {
        self.looked_up.as_ref().or_else(|| Self::chosen(suite))
    }

    /// The nearer of the airports of the plan, else the nearest airport.
    fn chosen(suite: &Suite) -> Option<&NavPoint> {
        let here = suite.sensed.gps.map(|fix| fix.at);
        let far = |point: &NavPoint| here.map_or(0.0, |at| at.distance_nm(point.at));
        let plan = &suite.fms.plan;
        let planned = plan
            .points()
            .chain(plan.destination())
            .filter(|point| point.is_airport())
            .min_by(|a, b| far(a).total_cmp(&far(b)));
        planned.or(suite.nearest_airport.as_ref())
    }

    /// Zooms an inset map in, or out when negative.
    pub(crate) fn zoom_inset(&mut self, inset: usize, steps: i32) {
        let last = RANGES_NM.len() as i32 - 1;
        if let Some(range) = self.inset_range.get_mut(inset) {
            *range = (*range as i32 - steps).clamp(CLOSEST_INSET, last) as usize;
        }
    }

    pub(crate) fn tab(&self, tabs: Tabs) -> usize {
        self.tabs.get(&tabs).copied().unwrap_or(0)
    }

    pub(crate) fn scroll(&self, list: ListId) -> f32 {
        self.scrolls.get(&list).copied().unwrap_or(0.0)
    }

    /// Scrolls a list down by `px`, as far as `limit`.
    pub(crate) fn scroll_by(&mut self, list: ListId, px: f32, limit: u32) {
        let at = self.scroll(list) + px;
        self.scrolls.insert(list, at.clamp(0.0, limit as f32));
    }

    /// Turns to `page`, splitting the screen when the flight instruments fill it.
    pub(crate) fn show(&mut self, page: Page) {
        self.turn_to(Screen { split: true, page });
    }

    /// Splits the screen or joins it.
    pub(crate) fn toggle_split(&mut self) {
        self.turn_to(Screen {
            split: !self.split,
            page: self.page,
        });
    }

    /// Returns to the screen before this one, if there was one.
    pub(crate) fn return_to_last(&mut self) {
        if let Some(screen) = self.before.pop() {
            self.put(screen);
        }
    }

    /// Goes from the start-up page to what the pilot has chosen to begin with.
    pub(crate) fn begin(&mut self, setup: &DisplaySetup) {
        self.put(Screen {
            split: setup.starts_split,
            page: first_page(setup.startup_page),
        });
    }

    fn turn_to(&mut self, screen: Screen) {
        let now = Screen {
            split: self.split,
            page: self.page,
        };
        if screen != now {
            self.before.push(now);
            let forgotten = self.before.len().saturating_sub(REMEMBERED);
            self.before.drain(..forgotten);
        }
        self.put(screen);
    }

    fn put(&mut self, screen: Screen) {
        if !matches!(screen.page, Page::Nearest(_)) {
            self.main_page = screen.page;
        }
        self.page = screen.page;
        self.split = screen.split;
        self.starting = false;
        self.picking = None;
        self.draft = None;
        self.popups.clear();
        self.scrolls.remove(&ListId::Page);
        self.plan_leg = None;
        self.focus = None;
    }

    pub(crate) fn open(&mut self, popup: Popup) {
        self.popups.push(popup);
        self.fresh_popup();
    }

    /// Opens the options of the flight instruments. The same touch on the instruments
    /// brings the display back from them, whatever else was opened there.
    pub(crate) fn turn_options(&mut self) {
        if self.popups.contains(&Popup::PfdOptions) {
            self.popups.clear();
            self.fresh_popup();
        } else {
            self.open(Popup::PfdOptions);
        }
    }

    pub(crate) fn close(&mut self) {
        self.popups.pop();
        self.fresh_popup();
    }

    /// A window just came up or went: lists start at their top and the knob on nothing.
    pub(crate) fn fresh_popup(&mut self) {
        self.scrolls.remove(&ListId::Popup);
        self.focus = None;
        self.refused = None;
    }

    /// The pages the outer ring turns through.
    pub(crate) fn pages(&self, suite: &Suite) -> Vec<Page> {
        if matches!(self.page, Page::Nearest(_)) {
            return nearest_pages(suite);
        }
        let mut pages = main_pages(suite);
        // Its own menu brings a page that was taken out back, as long as it is in sight.
        if !pages.contains(&self.page) {
            pages.push(self.page);
        }
        pages
    }

    /// Turns `by` pages on, stopping at the ends.
    pub(crate) fn turn_page(&mut self, by: i32, suite: &Suite) {
        let pages = self.pages(suite);
        let now = pages.iter().position(|page| *page == self.page);
        let last = pages.len() as i32 - 1;
        let next = (now.unwrap_or(0) as i32 + by).clamp(0, last.max(0)) as usize;
        if let Some(page) = pages.get(next) {
            self.show(*page);
        }
    }
}

/// The page the display begins with.
const fn first_page(chosen: StartupPage) -> Page {
    match chosen {
        StartupPage::Auto | StartupPage::Map => Page::Map,
        StartupPage::Charts => Page::Charts,
        StartupPage::Plan => Page::Plan,
        StartupPage::Weather => Page::Weather,
        StartupPage::Terrain => Page::Terrain,
        StartupPage::Info => Page::Info,
    }
}

/// The main pages this configuration has.
pub(crate) fn main_pages(suite: &Suite) -> Vec<Page> {
    let mut pages = vec![
        Page::Map,
        Page::Charts,
        Page::Waypoint,
        Page::Plan,
        Page::Weather,
        Page::Terrain,
        Page::Traffic,
        Page::Info,
        Page::Checklists,
        Page::Engine,
    ];
    pages.retain(|page| match page {
        Page::Traffic => suite.settings.hazards.traffic.page,
        Page::Checklists => suite.settings.display.checklist_page && suite.checks.has_file(),
        _ => true,
    });
    pages
}

/// The pages of what is nearest.
pub(crate) fn nearest_pages(_suite: &Suite) -> Vec<Page> {
    [
        Nearest::Airport,
        Nearest::Weather,
        Nearest::Vor,
        Nearest::Ndb,
        Nearest::Fix,
        Nearest::User,
        Nearest::City,
        Nearest::Centre,
        Nearest::FlightService,
        Nearest::VisualPoint,
        Nearest::Airspace,
    ]
    .map(Page::Nearest)
    .to_vec()
}

/// The page's full and short names.
pub(crate) const fn page_names(page: Page) -> [&'static str; 2] {
    match page {
        Page::Map => ["Map", "Map"],
        Page::Charts => ["Charts", "Cht"],
        Page::Waypoint => ["Waypoint", "Wpt"],
        Page::Plan => ["Active FPL", "FPL"],
        Page::Weather => ["Weather", "Wx"],
        Page::Terrain => ["Terrain", "Ter"],
        Page::Traffic => ["Traffic", "Trf"],
        Page::Info => ["Info", "Info"],
        Page::Engine => ["Engine", "Eng"],
        Page::Checklists => ["Checklists", "Chk"],
        Page::Nearest(nearest) => match nearest {
            Nearest::Airport => ["Nrst Apt", "Apt"],
            Nearest::Weather => ["Nrst Wx", "Wx"],
            Nearest::Vor => ["Nrst VOR", "VOR"],
            Nearest::Ndb => ["Nrst NDB", "NDB"],
            Nearest::Fix => ["Nrst Int", "INT"],
            Nearest::VisualPoint => ["Nrst VRP", "VRP"],
            Nearest::User => ["Nrst User", "USR"],
            Nearest::City => ["Nrst City", "CTY"],
            Nearest::Centre => ["Nrst ATC", "ATC"],
            Nearest::FlightService => ["Nrst FSS", "FSS"],
            Nearest::Airspace => ["Nrst Aspc", "ASPC"],
        },
    }
}

/// Whether the flight instruments are on the left when the screen is split.
pub(crate) fn instruments_left(suite: &Suite) -> bool {
    instruments_side(&suite.settings.display, super::eis::ABOARD) == Side::Left
}

/// Their side as it is set up: a choice only of a display without the engine `strip`.
pub(crate) const fn instruments_side(setup: &DisplaySetup, strip: bool) -> Side {
    if strip { Side::Left } else { setup.split_side }
}
