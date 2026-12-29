//! The vertical calculator (sec. 14.1).

use sim3x_lines::Seconds;

use super::DirectLine;
use crate::home::{
    AltitudeReference, DescentNumber, DescentPage, DescentPhase, OffsetSide, UtilityKey,
};
use crate::navigator::Navigator;
use crate::number::NumberEntry;
use crate::plan::Waypoint;
use crate::view::LINES_IN_VIEW;

/// The page with the calculator, or one that belongs to it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DescentView {
    /// The one with all that is set.
    Shown(DescentShown),
    /// The menu, and whether the crew wants messages.
    Menu(bool),
    /// The keypad for one of the numbers, and whether it is below zero.
    Number(DescentNumber, NumberEntry, bool),
    /// The waypoints that can be chosen.
    Targets([Option<DirectLine>; LINES_IN_VIEW]),
}

impl DescentView {
    /// The title of the list.
    pub const TARGETS: &str = "Select VNAV Target";
    /// The two keys of the menu.
    pub const KEYS: [&str; 2] = ["Restore Defaults", "Display Messages"];

    /// What stands over the page with the calculator.
    pub const fn title() -> &'static str {
        UtilityKey::VerticalPlan.as_str()
    }
}

/// The page with the calculator (fig. 14-5).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DescentShown {
    /// The three numbers, in the units of the crew and in the order of [`Self::NUMBERS`].
    pub numbers: [f64; 3],
    /// What the altitude is counted from.
    pub reference: AltitudeReference,
    /// The waypoint leaves a choice of it.
    pub has_references: bool,
    /// The side of the waypoint on which the descent ends.
    pub side: OffsetSide,
    /// The waypoint leaves a choice of it.
    pub has_sides: bool,
    /// The waypoint. None without a plan that is flown.
    pub target: Option<Waypoint>,
    /// There is one to choose.
    pub has_targets: bool,
    /// How far the descent has come.
    pub status: DescentStatus,
    /// The vertical speed that leads to its end, feet in a minute, up positive.
    pub required_fpm: Option<f64>,
}

impl DescentShown {
    /// The numbers, and the names of their keys.
    pub const NUMBERS: [(DescentNumber, &str); 3] = [
        (DescentNumber::Altitude, "Target ALT"),
        (DescentNumber::Rate, "VS Profile"),
        (DescentNumber::Offset, "Offset"),
    ];
    /// The names of the key for what the altitude is counted from and of that for the waypoint.
    pub const NAMES: [&str; 2] = ["Altitude Type", "Target Waypoint"];
    /// The names of what is worked out.
    pub const RESULTS: [&str; 2] = ["Status", "VS Required"];
}

/// How far the descent has come.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DescentStatus {
    /// There is none, or nobody knows.
    Unknown,
    /// It has to begin after this time.
    Ahead(Seconds),
    /// It has to begin soon.
    Near,
    /// It has to be flown.
    Begun,
    /// Its end is near.
    Arrived,
}

impl DescentStatus {
    /// Its words. Only those for a descent that has to be flown stand in a figure (fig. 14-5). The
    /// others are assumed: before a time the name of the field for it, and else what the messages
    /// say (sec. 16, "VCALC").
    pub const fn words(self) -> &'static str {
        match self {
            Self::Unknown => "",
            Self::Ahead(_) => "Time to TOD",
            Self::Near => "Approaching TOD",
            Self::Begun => "Descend to target",
            Self::Arrived => "Approaching target",
        }
    }
}

impl Navigator {
    pub(super) fn descent_view(&self, page: DescentPage) -> DescentView {
        match page {
            DescentPage::Shown => DescentView::Shown(self.descent_shown()),
            DescentPage::Menu => DescentView::Menu(self.memory.descent.has_messages),
            DescentPage::Number(number, entry, is_minus) => {
                DescentView::Number(number, entry, is_minus)
            }
            DescentPage::Targets(scroll) => DescentView::Targets(core::array::from_fn(|line| {
                self.target_line(scroll, line).map(DirectLine::from)
            })),
        }
    }

    fn descent_shown(&self) -> DescentShown {
        let set = self.descent();
        DescentShown {
            numbers: DescentShown::NUMBERS.map(|(number, _)| self.descent_number(number)),
            reference: set.reference,
            has_references: self.can_be_above_waypoint(),
            side: set.side,
            has_sides: self.can_end_behind(),
            target: self.descent_target().map(|target| target.waypoint),
            has_targets: self.targets() > 0,
            status: self.descent_status(),
            required_fpm: self.descent_path().map(|path| path.required_fpm),
        }
    }

    fn descent_status(&self) -> DescentStatus {
        match self.descent_phase() {
            DescentPhase::Level => DescentStatus::Unknown,
            DescentPhase::Ahead => {
                let time = self.time_to_descent();
                time.map_or(DescentStatus::Unknown, DescentStatus::Ahead)
            }
            DescentPhase::Near => DescentStatus::Near,
            DescentPhase::Begun => DescentStatus::Begun,
            DescentPhase::Arrived => DescentStatus::Arrived,
        }
    }
}
