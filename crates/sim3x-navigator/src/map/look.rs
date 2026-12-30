//! How much of the ground the map shows, and which way is up on it.

use sim3x_lines::{Direction, PositionReport};

use crate::navigator::Navigator;
use crate::plan::PointName;

use super::{MapRange, Orientation, OwnSetup};

/// Slower than this the aircraft has no track that says anything, and the last one stays up,
/// knots. The guide says so of an aircraft whose heading nobody tells the unit (sec. 8.1); that it
/// holds for every other is assumed.
const LEAST_KT: f64 = 5.0;

/// What is up on the map (sec. 8.1.2.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MapUp {
    /// True north.
    North,
    /// The track of the aircraft.
    Track,
    /// Its nose.
    Heading,
}

impl MapUp {
    /// Its words under the arrow to the north (fig. 8-1). All but those for the track are assumed.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::North => "NORTH UP",
            Self::Track => "TRK UP",
            Self::Heading => "HDG UP",
        }
    }
}

/// Who has set the range that holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SetBy {
    /// Nobody changes it: there is no waypoint, or the crew does not want it.
    Nobody,
    /// The map itself.
    Map,
    /// The crew, with 'In' or 'Out'.
    Crew,
}

/// How the crew has the map, as far as that is forgotten without power. That it is is assumed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct MapLook {
    range: MapRange,
    set_by: SetBy,
    /// The last true track that said something.
    track: Option<Direction>,
    /// The waypoint to which the active leg led in the step before.
    leads_to: Option<PointName>,
    /// The aircraft was in the air then.
    was_in_air: bool,
}

impl MapLook {
    /// As it is when power comes. That the range is this one is assumed.
    pub(crate) const USUAL: Self = Self {
        range: MapRange::Nm5,
        set_by: SetBy::Nobody,
        track: None,
        leads_to: None,
        was_in_air: false,
    };

    /// How long the scale is.
    pub(crate) const fn range(&self) -> MapRange {
        self.range
    }

    /// The map has set that itself, which stands over the scale (fig. 8-35).
    pub(crate) fn has_zoomed_itself(&self) -> bool {
        self.set_by == SetBy::Map
    }

    /// The crew sets it.
    pub(super) fn zoom(&mut self, range: MapRange) {
        self.range = range;
        self.set_by = SetBy::Crew;
    }

    /// What is up. From the range that `own` names on it is north.
    pub(crate) fn up(&self, own: &OwnSetup) -> MapUp {
        let is_far = |from: MapRange| self.range.nautical_miles() >= from.nautical_miles();
        if own.north_up_from.is_some_and(is_far) {
            return MapUp::North;
        }
        match own.orientation {
            Orientation::North => MapUp::North,
            Orientation::Track => MapUp::Track,
            Orientation::Heading => MapUp::Heading,
        }
    }

    /// The true track, or the last one that said something.
    pub(crate) const fn track(&self) -> Option<Direction> {
        self.track
    }

    fn turn_with(&mut self, position: &PositionReport) {
        let is_slow = |speed: f64| speed < LEAST_KT;
        let speed = position.ground_speed.map(|speed| speed.get());
        if !speed.is_some_and(is_slow) {
            self.track = position.track.or(self.track);
        }
    }

    /// The map takes the range that `fits`, unless the crew has zoomed. Another waypoint, the
    /// take-off or the range at which it would be itself give it back to the map ("Auto Zoom").
    fn zoom_itself(
        &mut self,
        fits: Option<MapRange>,
        leads_to: Option<PointName>,
        is_in_air: bool,
    ) {
        let goes_on = self.leads_to.is_some() && self.leads_to != leads_to;
        let has_left = is_in_air && !self.was_in_air;
        self.leads_to = leads_to;
        self.was_in_air = is_in_air;
        if goes_on || has_left || self.set_by != SetBy::Crew {
            self.set_by = SetBy::Nobody;
        }
        match fits {
            Some(range) if self.set_by == SetBy::Nobody || self.range == range => {
                self.range = range;
                self.set_by = SetBy::Map;
            }
            _ => {}
        }
    }

    /// The map no longer zooms by itself, so nothing waits to be given back to it.
    fn stay(&mut self) {
        self.set_by = SetBy::Nobody;
    }
}

impl Navigator {
    /// Whether the aircraft is known to be on the ground.
    fn is_on_ground(&self) -> bool {
        let speed = self.position().and_then(|position| position.ground_speed);
        speed.is_some() && !self.session.trip.is_in_air()
    }

    /// The map keeps the last track also while another page is shown.
    pub(crate) fn follow_map(&mut self) {
        if let Some(position) = self.position() {
            self.session.map.turn_with(&position);
        }
        if self.memory.settings.map.own.zooms_itself {
            let fits = self.fitting_range();
            let leads_to = self.leg().map(|leg| leg.to.ident);
            let is_in_air = self.session.trip.is_in_air();
            self.session.map.zoom_itself(fits, leads_to, is_in_air);
        } else {
            self.session.map.stay();
        }
    }

    /// On the ground the longest range that has the taxiways: that it is the longest, and that the
    /// crew's shortest for the flight does not hold there, is assumed. In the air the shortest with
    /// the next waypoint within the ring round the aircraft, as far as the crew lets it go. That it
    /// is the ring is assumed. If its longest is shorter than its shortest the former holds; that is
    /// assumed.
    fn fitting_range(&self) -> Option<MapRange> {
        if self.is_on_ground()
            && let Some(range) = self.memory.settings.map.aviation.taxiways
        {
            return Some(range);
        }
        let miles = self.guidance()?.distance?.get();
        let [closest, farthest] = self.memory.settings.map.own.zooms_within;
        let fits = MapRange::of_at_least(miles / MapRange::SCALES_IN_RING);
        Some(fits.longer(closest).shorter(farthest))
    }
}
