//! What stands on the pages with airspaces (190-01004-03 Rev. P, sec. 12.8).

use crate::choices::choices;
use crate::navigator::Navigator;
use crate::nearest::{AirspaceSector, AirspaceStatus, NearAirspace};
use crate::scroll::Scroll;
use crate::text::Text;
use crate::view::LINES_IN_VIEW;

choices!(
    /// Why the list of airspaces is empty, so that nobody takes what is not known for what is not
    /// there. The guide does not tell what stands there then; the words are assumed.
    NoAirspace {
        /// None is near or entered soon.
        Near => "None near or ahead",
        /// The unit does not know where the aircraft is, or how high.
        Position => "No position",
        /// It has no database of them.
        Database => "No airspace database",
        /// The crew has switched on the alerts of no kind (sec. 15.5.3).
        Alerts => "Airspace alerts are off",
    }
);

/// The list of the airspaces of which the crew has to know (fig. 12-18).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirspacesView {
    /// Those in view.
    pub lines: [Option<NearAirspace>; LINES_IN_VIEW],
    /// Why there are none.
    pub none: Option<NoAirspace>,
}

impl AirspacesView {
    /// Its title.
    pub const TITLE: &str = "Nearest Airspace";
    /// What stands over how they stand to the aircraft.
    pub const STATUS: &str = "Status";
}

/// An airspace (fig. 12-19).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirspaceView {
    /// It.
    pub sector: AirspaceSector,
    /// Who controls it.
    pub contact: Text<24>,
    /// How it stands to the aircraft, and the seconds until that enters it.
    pub standing: Option<(AirspaceStatus, Option<f64>)>,
    /// Whether 'Frequencies' leads anywhere.
    pub has_frequencies: bool,
}

impl AirspaceView {
    /// Its title.
    pub const TITLE: &str = "Airspace Info";
    /// The words of its key for the frequencies.
    pub const FREQUENCIES: &str = "Frequencies";
    /// What stands before the ceiling and before the floor.
    pub const LIMITS: [&str; 2] = ["MAX ALT:", "MIN ALT:"];
    /// A floor that is the ground.
    pub const GROUND: &str = "Surface";
}

impl Navigator {
    pub(super) fn airspaces_view(&self, scroll: Scroll) -> AirspacesView {
        let first = scroll.first(self.airspaces().count(), LINES_IN_VIEW);
        let mut near = self.airspaces().skip(first).copied();
        let lines = core::array::from_fn(|_| near.next());
        let is_empty = lines.iter().all(Option::is_none);
        AirspacesView {
            lines,
            none: is_empty.then(|| self.why_no_airspace()),
        }
    }

    fn why_no_airspace(&self) -> NoAirspace {
        let alerts = &self.memory.settings.alerts;
        match &self.inputs.airspaces {
            None => NoAirspace::Position,
            Some(told) if !told.has_database => NoAirspace::Database,
            Some(_) if !alerts.airspace.contains(&true) => NoAirspace::Alerts,
            Some(_) => NoAirspace::Near,
        }
    }

    pub(super) fn airspace_view(&self, sector: AirspaceSector) -> AirspaceView {
        let facts = self.airspace_facts();
        AirspaceView {
            sector,
            contact: facts.map_or(Text::EMPTY, |facts| facts.contact),
            standing: facts.and_then(|facts| facts.standing),
            has_frequencies: self.service_count() > 0,
        }
    }
}
