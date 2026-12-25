//! What the host of the display draws for it: the ground ahead, the maps and the charts.

/// The names of the map that fills a page or a window with a map: it has one of them.
const OF_A_PAGE: [&str; 2] = ["page", "chart"];

/// What the display's host draws of the ground ahead, the
/// [`sim_glass::MapContent::Conformal`] view.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HostTerrain {
    /// Nothing: the display does not ask for the view, and has its standard sky and ground.
    #[default]
    Absent,
    /// The view the display asks for, whose picture may lack ground without showing it. The
    /// display covers it.
    Coming,
    /// The view the display asks for, with all its ground.
    Whole,
}

/// What the display was told of its host.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Host {
    /// What it draws of the ground beneath the attitude indicator.
    pub(crate) terrain: HostTerrain,
    /// It draws the pages of the terminal charts.
    pub(crate) charts: bool,
    /// The names of the maps it was asked for and has no picture of.
    pub(super) failed: Vec<String>,
}

impl Host {
    /// One that was not heard of yet.
    pub(crate) const fn new() -> Self {
        Self {
            terrain: HostTerrain::Absent,
            charts: true,
            failed: Vec::new(),
        }
    }

    /// Whether the map named `id` has no picture.
    pub(crate) fn lacks(&self, id: &str) -> bool {
        self.failed.iter().any(|failed| failed == id)
    }

    /// Whether the map that fills the page, or the window in its place, has none.
    pub(crate) fn lacks_page(&self) -> bool {
        OF_A_PAGE.iter().any(|id| self.lacks(id))
    }
}
