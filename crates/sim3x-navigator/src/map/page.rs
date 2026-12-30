//! What the crew does on the page with the map, and which way is up there.

use sim3x_lines::{Direction, PositionReport, Refused};

use crate::navigator::Navigator;
use crate::pages::Page;

use super::{MapRange, Zoom};

/// The range that holds until the crew zooms, nautical miles. Assumed.
const USUAL_NM: f64 = 5.0;
/// From this range on north is up, nautical miles (table 8-2).
const NORTH_UP_NM: f64 = 40.0;
/// Slower than this the aircraft has no track that says anything, and the last one stays up,
/// knots. The guide says so of an aircraft whose heading nobody tells the unit (sec. 8.1); that it
/// holds for every other is assumed.
const LEAST_KT: f64 = 5.0;

/// A touch on the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapTouch {
    /// 'Menu'.
    Menu,
    /// 'In' or 'Out'.
    Zoom(Zoom),
}

/// What is up on the map (sec. 8.1.2.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MapUp {
    /// True north.
    North,
    /// The track of the aircraft.
    Track,
}

impl MapUp {
    /// Its words under the arrow to the north (fig. 8-1). Those for north are assumed.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::North => "NORTH UP",
            Self::Track => "TRK UP",
        }
    }
}

/// How the crew has the map. That it holds until power goes is assumed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct MapLook {
    /// The range, once the crew has zoomed.
    range: Option<MapRange>,
    /// The last true track that said something.
    track: Option<Direction>,
}

impl MapLook {
    /// As it is when power comes.
    pub(crate) const USUAL: Self = Self {
        range: None,
        track: None,
    };

    /// How much of the ground is shown.
    pub(crate) fn range(&self) -> MapRange {
        self.range
            .unwrap_or_else(|| MapRange::of_at_least(USUAL_NM))
    }

    /// What is up.
    pub(crate) fn up(&self) -> MapUp {
        if self.range().nautical_miles() < NORTH_UP_NM {
            MapUp::Track
        } else {
            MapUp::North
        }
    }

    /// The true track, or the last one that said something.
    pub(crate) const fn track(&self) -> Option<Direction> {
        self.track
    }

    fn follow(&mut self, position: &PositionReport) {
        let is_slow = |speed: f64| speed < LEAST_KT;
        let speed = position.ground_speed.map(|speed| speed.get());
        if !speed.is_some_and(is_slow) {
            self.track = position.track.or(self.track);
        }
    }
}

impl Navigator {
    /// Whether the page with the map is shown, so that someone has to lend what lies on it.
    pub fn shows_map(&self) -> bool {
        self.is_on() && self.shown() == Page::Map
    }

    /// The map keeps the last track also while another page is shown.
    pub(crate) fn follow_map(&mut self) {
        if let Some(position) = self.position() {
            self.session.map.follow(&position);
        }
    }

    pub(crate) fn touch_map(&mut self, touch: MapTouch) -> Result<(), Refused> {
        if !self.shows_map() {
            return Err(Refused::KeyInhibited);
        }
        match touch {
            MapTouch::Menu => self.not_available(),
            MapTouch::Zoom(zoom) => {
                let range = self.zoomed(zoom).ok_or(Refused::KeyInhibited)?;
                self.session.map.range = Some(range);
                Ok(())
            }
        }
    }

    /// The range to which a key of the map leads.
    pub(crate) fn zoomed(&self, zoom: Zoom) -> Option<MapRange> {
        self.session.map.range().turned(zoom)
    }
}
