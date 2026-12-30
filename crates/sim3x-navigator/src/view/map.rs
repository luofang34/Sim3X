//! What the unit says itself of its map. The ground and everything that lies on it is put there by
//! those who draw it.

use sim3x_lines::{Direction, Latitude, Longitude};

use crate::map::{MapRange, MapUp, Zoom};
use crate::navigator::Navigator;

use super::frame::Right;

/// The page with the map (fig. 8-1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapPageView {
    /// How long its scale is.
    pub range: MapRange,
    /// What is up on it.
    pub up: MapUp,
    /// Where it looks. None while no position is known: then there is no map.
    pub looks: Option<MapLooks>,
}

/// Where a map looks, and the aircraft in its middle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapLooks {
    /// Where the aircraft is.
    pub at: (Latitude, Longitude),
    /// The true direction that is up. None: north.
    pub up: Option<Direction>,
    /// The true direction in which the nose points. None while nobody can say.
    pub nose: Option<Direction>,
}

impl MapPageView {
    /// What stands in place of the map while no position is known (sec. 1.10).
    pub const NO_POSITION: &str = "No GPS Position";
}

impl Navigator {
    pub(super) fn map_view(&self) -> MapPageView {
        let map = &self.session.map;
        // The nose tells more than the track, which the wind turns: that is assumed. An aircraft
        // that has not moved yet has no track.
        let nose = self.true_heading().or(map.track());
        let up = match map.up() {
            MapUp::North => None,
            MapUp::Track => map.track().or(nose),
        };
        MapPageView {
            range: map.range(),
            up: map.up(),
            looks: self.position().map(|position| MapLooks {
                at: (position.latitude, position.longitude),
                up,
                nose,
            }),
        }
    }

    pub(super) fn right_of_map(&self) -> Right {
        let [closer, farther] = [Zoom::In, Zoom::Out].map(|zoom| self.zoomed(zoom).is_some());
        Right::Zoom { closer, farther }
    }
}
