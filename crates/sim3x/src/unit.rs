//! The display: a touch screen with two knobs and four keys.
//!
//! It draws from a copy of the avionics and hands back commands, so it runs as well
//! beside them as at the far end of a network. What it remembers for itself is only
//! which page and windows are up.

mod act;
mod cache;
mod data_bar;
mod detail;
mod draft;
mod drum;
mod eis;
mod fields;
mod forms;
mod held;
mod host;
mod input;
mod inset;
mod leg_name;
mod level;
mod notice;
mod out_of_order;
mod pad;
mod page;
mod painter;
mod pfd;
mod planning;
mod popup;
mod position;
mod reach;
mod reduce;
mod screen;
mod state;
pub(crate) mod style;
mod symbols;
mod updating;
mod user_symbols;

#[cfg(test)]
mod tests;

use std::time::Duration;

use sim_glass::{
    CanvasBuffers, Faces, GlassError, HitRegion, MapProjection, TouchTracker, UnitFrame,
};

use sim3x_avionics::Suite;
use sim3x_avionics::navdata::NavDb;

use act::{Act, Dragging};
use cache::Cache;
use state::State;

pub use host::{GroundView, HostTerrain};
pub use reach::{Moment, Reach, Touchable, Word, command_name, words};

/// Width and height of the screen, pixels.
pub const SCREEN_PX: [u32; 2] = [1_280, 768];

/// A key on the bezel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Key {
    /// What is nearest. Holding it brings what helps in an emergency.
    Nearest,
    /// Direct to a waypoint. Holding it begins an emergency glide, where the external
    /// navigator can steer one.
    DirectTo,
    /// The page's menu, and then the main menu.
    Menu,
    /// Back to the screen before. Holding it splits the screen or joins it.
    Back,
}

/// The display.
#[derive(Debug)]
pub struct DisplayUnit {
    buffers: CanvasBuffers,
    touch: TouchTracker,
    dragging: Dragging,
    /// When a finger went down on the key of the external navigator that is held to ask for
    /// an emergency glide.
    navigator_key: Option<Duration>,
    /// The ratio the fingers have spread by since the last change of range.
    spread: f32,
    hits: Vec<HitRegion<Act>>,
    /// Where the regions of the topmost window or the page begin.
    top_from: usize,
    state: State,
    cache: Cache,
    projection: Option<MapProjection>,
    screenshot: bool,
    /// It shows the configuration mode.
    configuring: bool,
    /// The whole screen is crossed out.
    blind: bool,
    refused: Option<GlassError>,
    /// What tells that the picture was saved.
    saved: notice::Saved,
}

/// What drawing and pressing work with.
#[derive(Clone, Copy)]
pub(crate) struct View<'a> {
    pub(crate) suite: &'a Suite,
    pub(crate) db: &'a dyn NavDb,
    pub(crate) state: &'a State,
    pub(crate) cache: &'a Cache,
    /// The display's clock, seconds.
    pub(crate) now_s: f64,
}

impl DisplayUnit {
    /// A display as power comes on, lettered in `faces`.
    #[must_use]
    pub fn new(faces: Faces) -> Self {
        Self {
            buffers: CanvasBuffers::new(faces),
            touch: TouchTracker::default(),
            dragging: Dragging::Nothing,
            navigator_key: None,
            spread: 1.0,
            hits: Vec::new(),
            top_from: 0,
            state: State::new(),
            cache: Cache::default(),
            projection: None,
            screenshot: false,
            configuring: false,
            blind: false,
            refused: None,
            saved: notice::Saved::Not,
        }
    }

    /// Tells the display what its host draws of the ground ahead. While that is not all of
    /// it, the display paints a plain sky and ground itself.
    pub const fn set_terrain(&mut self, terrain: HostTerrain) {
        self.state.host.terrain = terrain;
    }

    /// How it stands with the view of the ground ahead in `frame`, the one drawn last.
    #[must_use]
    pub fn ground_view(&self, frame: &UnitFrame) -> GroundView {
        let lacks_heights = !self.cache.ahead.charted();
        let lacks_picture = self.state.host.terrain != HostTerrain::Whole;
        if !frame.maps().any(|map| map.id == pfd::TERRAIN_AHEAD) {
            GroundView::NotAsked
        } else if lacks_heights || lacks_picture {
            GroundView::Covered {
                lacks_heights,
                lacks_picture,
            }
        } else {
            GroundView::Shown
        }
    }

    /// Forgets all that goes with the power.
    fn go_dark(&mut self) {
        self.state.restart();
        self.touch = TouchTracker::default();
        self.dragging = Dragging::Nothing;
        self.navigator_key = None;
        self.hits.clear();
        self.top_from = 0;
        self.projection = None;
        self.screenshot = false;
        self.refused = None;
        self.saved = notice::Saved::Not;
        self.configuring = false;
    }

    /// Tells the display whether its host can draw a page of the terminal charts now. While it
    /// cannot, the display says that the chart is not available.
    pub const fn set_terminal_charts(&mut self, drawn: bool) {
        self.state.host.charts = drawn;
    }

    /// Tells the display which of the maps it asked for have no picture, by their names. It
    /// crosses them out. Returns whether that is news: the frame it drew last then no longer
    /// fits, and is to be drawn again.
    #[must_use]
    pub fn set_failed_maps(&mut self, failed: Vec<String>) -> bool {
        let is_news = self.state.host.failed != failed;
        self.state.host.failed = failed;
        is_news
    }

    /// Passes the start-up page, as pressing its button does.
    pub const fn pass_startup(&mut self) {
        self.state.passing = true;
    }

    /// Whether the crew asked for a picture of the screen since this was last asked.
    pub const fn take_screenshot_request(&mut self) -> bool {
        std::mem::replace(&mut self.screenshot, false)
    }

    /// Tells the crew that the picture they asked for has been saved.
    pub const fn screenshot_saved(&mut self) {
        self.saved = notice::Saved::Just;
    }

    /// Draws the display at `now`, counted from any fixed moment. A part that cannot be
    /// drawn is crossed out, and [`refused`](Self::refused) says why.
    ///
    /// # Errors
    ///
    /// When not even a cross can be drawn.
    pub fn draw(
        &mut self,
        suite: &Suite,
        db: &dyn NavDb,
        now: Duration,
    ) -> Result<UnitFrame, GlassError> {
        screen::draw(self, suite, db, now.as_secs_f64())
    }
}
