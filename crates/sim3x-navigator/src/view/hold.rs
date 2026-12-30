//! What stands on the page for a hold (190-01004-03 Rev. P, sec. 4.2.3.1 and 5.8).

use crate::plan::{Hand, HoldAt, HoldLegs, HoldNumber, HoldPage};

/// The page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoldView {
    /// Whose waypoint it is.
    pub at: HoldAt,
    /// What is set.
    pub page: HoldPage,
}

impl HoldView {
    /// Its title.
    pub const TITLE: &str = "Hold At Waypoint";
    /// Its title when holding at the aircraft's present position (`P.POS`).
    pub const TITLE_HERE: &str = "Hold At Present Pos";
    /// The names of the keys that change between two values.
    pub const WAY: &str = "Direction";
    /// The way of the turns.
    pub const TURN: &str = "Turn";
    /// What ends the straight parts.
    pub const LEGS: &str = "Leg Type";

    /// The page title for this hold target.
    pub const fn title(&self) -> &'static str {
        match self.at {
            HoldAt::PresentPosition => Self::TITLE_HERE,
            HoldAt::Point(_) | HoldAt::Direct(_) => Self::TITLE,
        }
    }

    /// The turns in words.
    pub const fn turn(&self) -> &'static str {
        match self.page.turn {
            Hand::Right => "Right Turn",
            Hand::Left => "Left Turn",
        }
    }

    /// The number that says how long the straight parts are.
    pub const fn length(&self) -> HoldNumber {
        match self.page.legs {
            HoldLegs::Time => HoldNumber::Time,
            HoldLegs::Distance => HoldNumber::Distance,
        }
    }

    /// The side of the waypoint on which the hold lies: that from which the aircraft comes. The
    /// figures have one of the four winds; that there are eight is assumed.
    pub fn side(&self) -> Option<&'static str> {
        const WINDS: [&str; 8] = ["S", "SW", "W", "NW", "N", "NE", "E", "SE"];
        let inbound_deg = self.page.inbound()?.get();
        let nth = ((inbound_deg + 22.5) / 45.0) as usize % WINDS.len();
        WINDS.get(nth).copied()
    }
}
