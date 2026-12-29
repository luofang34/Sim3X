//! The vertical calculator (190-01004-03 Rev. P, sec. 14.1): when a descent to an altitude at a
//! place along the plan has to begin, and how fast it has to be.
//!
//! Assumed, because no document that was searched tells it: the defaults, which are the values of
//! fig. 14-5 without messages, that what the crew has set outlasts the power, and that the waypoint
//! which it has chosen does not. While that is not in the plan the last one counts.

mod path;

use serde::{Deserialize, Serialize};
use sim3x_lines::Refused;

use crate::choices::choices;
use crate::navigator::Navigator;
use crate::number::NumberEntry;
use crate::plan::{DescentTarget, PlanPoint, PlanRow, WaypointKind};
use crate::scroll::Scroll;
use crate::units::AltitudeUnit;
use crate::view::LINES_IN_VIEW;

use super::UtilityPage;
pub(crate) use path::DescentPhase;

choices!(
    /// What the altitude at the end of the descent is counted from.
    AltitudeReference {
        /// The waypoint, which has to be an airport.
        Waypoint => "Above WPT",
        /// The sea.
        Sea => "MSL",
    }
);
choices!(
    /// The side of the waypoint on which the descent ends.
    OffsetSide {
        /// Before the aircraft gets there.
        Before => "Before",
        /// Behind it.
        After => "After",
    }
);

/// What the crew has set for the descent.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DescentSettings {
    /// The altitude at its end, feet.
    pub altitude_ft: f64,
    /// What that is counted from.
    pub reference: AltitudeReference,
    /// How fast it is, feet in a minute.
    pub rate_fpm: f64,
    /// How far from the waypoint it ends, nautical miles.
    pub offset_nm: f64,
    /// On which side of it.
    pub side: OffsetSide,
    /// The crew wants messages about it.
    pub has_messages: bool,
}

impl Default for DescentSettings {
    fn default() -> Self {
        Self {
            altitude_ft: 1_000.0,
            reference: AltitudeReference::Waypoint,
            rate_fpm: 400.0,
            offset_nm: 4.0,
            side: OffsetSide::Before,
            has_messages: false,
        }
    }
}

/// A number of the descent that the crew types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DescentNumber {
    /// The altitude at its end.
    Altitude,
    /// How fast it is.
    Rate,
    /// How far from the waypoint it ends.
    Offset,
}

impl DescentNumber {
    /// The name over its keypad (fig. 14-6 to 14-8).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Altitude => "Target Altitude",
            Self::Rate => "VS Profile",
            Self::Offset => "Target Offset",
        }
    }

    /// Whether it can be below zero.
    pub const fn has_sides(self) -> bool {
        matches!(self, Self::Altitude)
    }
}

/// A touch of the page with the calculator, or of one that belongs to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DescentTouch {
    /// The key of a number.
    Number(DescentNumber),
    /// 'Altitude Type'.
    Reference,
    /// 'Before' or 'After'.
    Side,
    /// 'Target Waypoint'.
    Target,
    /// A waypoint of the list, by its place in view.
    Line(usize),
    /// 'Menu'.
    Menu,
    /// 'Restore Defaults'.
    Restore,
    /// 'Display Messages'.
    Messages,
}

/// The page with the calculator, or one that belongs to it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum DescentPage {
    /// The one with all that is set.
    Shown,
    /// The menu.
    Menu,
    /// The keypad for one of the numbers, and whether it is below zero.
    Number(DescentNumber, NumberEntry, bool),
    /// The waypoints that can be chosen.
    Targets(Scroll),
}

/// What of the descent does not outlast the power.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Descent {
    /// The waypoint that the crew has chosen.
    chosen: Option<PlanPoint>,
    phase: DescentPhase,
}

impl Navigator {
    pub(super) fn touch_descent(
        &mut self,
        page: DescentPage,
        touch: DescentTouch,
    ) -> Result<(), Refused> {
        match (page, touch) {
            (DescentPage::Shown, DescentTouch::Number(number)) => {
                let value = self.descent_number(number);
                let entry = NumberEntry::limited(Some(value.abs()), self.descent_figures(number));
                self.open_descent(DescentPage::Number(number, entry, value < 0.0));
            }
            (DescentPage::Shown, DescentTouch::Reference) if self.can_be_above_waypoint() => {
                self.memory.descent.reference = match self.memory.descent.reference {
                    AltitudeReference::Waypoint => AltitudeReference::Sea,
                    AltitudeReference::Sea => AltitudeReference::Waypoint,
                };
                self.begin_descent_again();
            }
            (DescentPage::Shown, DescentTouch::Side) if self.can_end_behind() => {
                self.memory.descent.side = match self.memory.descent.side {
                    OffsetSide::Before => OffsetSide::After,
                    OffsetSide::After => OffsetSide::Before,
                };
                self.begin_descent_again();
            }
            (DescentPage::Shown, DescentTouch::Target) if self.targets() > 0 => {
                self.open_descent(DescentPage::Targets(Scroll::default()));
            }
            (DescentPage::Shown, DescentTouch::Menu) => self.open_descent(DescentPage::Menu),
            (DescentPage::Targets(scroll), DescentTouch::Line(line)) => {
                let row = self.target_line(scroll, line);
                let row = row.filter(|row| row.waypoint.is_some());
                self.session.descent.chosen = Some(row.ok_or(Refused::KeyInhibited)?.point());
                self.begin_descent_again();
                self.session.pages.back();
            }
            // That it leaves the menu is assumed, as of the other menus.
            (DescentPage::Menu, DescentTouch::Restore) => {
                self.memory.descent = DescentSettings::default();
                self.begin_descent_again();
                self.session.pages.back();
            }
            (DescentPage::Menu, DescentTouch::Messages) => {
                self.memory.descent.has_messages = !self.memory.descent.has_messages;
            }
            _ => return Err(Refused::KeyInhibited),
        }
        Ok(())
    }

    fn open_descent(&mut self, page: DescentPage) {
        self.open_utility(UtilityPage::Descent(page));
    }

    /// Another descent is planned, of which the crew was told nothing yet.
    fn begin_descent_again(&mut self) {
        self.session.descent.phase = DescentPhase::Level;
        self.follow_descent();
    }

    /// The waypoint that the crew has chosen for the end of its descent. Whoever has the plan looks
    /// for it there.
    pub const fn descent_point(&self) -> Option<PlanPoint> {
        self.session.descent.chosen
    }

    pub(crate) fn descent_target(&self) -> Option<DescentTarget> {
        self.plan()?.descent
    }

    /// Only the altitude at an airport can be counted from there (sec. 14.1.2).
    pub(crate) fn can_be_above_waypoint(&self) -> bool {
        let target = self.descent_target();
        target.is_none_or(|target| target.waypoint.kind == WaypointKind::Airport)
    }

    /// No descent ends behind the last waypoint (sec. 14.1.5).
    pub(crate) fn can_end_behind(&self) -> bool {
        self.descent_target().is_some_and(|target| !target.is_last)
    }

    /// What is set, as far as the waypoint takes it.
    pub(crate) fn descent(&self) -> DescentSettings {
        let mut set = self.memory.descent;
        if !self.can_be_above_waypoint() {
            set.reference = AltitudeReference::Sea;
        }
        if !self.can_end_behind() {
            set.side = OffsetSide::Before;
        }
        set
    }

    /// How many rows the list with the waypoints has: the legs that are still to be flown.
    pub(crate) fn targets(&self) -> usize {
        let Some(plan) = self.plan().filter(|plan| plan.direct.is_none()) else {
            return 0;
        };
        let first = plan.active.map(|active| active.line);
        first.map_or(0, |first| plan.lines.saturating_sub(first))
    }

    /// The place in the list of the plan of the first of those in view.
    pub(crate) fn first_target(&self, scroll: Scroll) -> usize {
        let active = self.plan().and_then(|plan| plan.active);
        let first = scroll.first(self.targets(), LINES_IN_VIEW);
        active.map_or(0, |active| active.line).saturating_add(first)
    }

    pub(crate) fn target_line(&self, scroll: Scroll, line: usize) -> Option<PlanRow> {
        let place = self.first_target(scroll).checked_add(line)?;
        self.plan()?.row(place).filter(|_| line < LINES_IN_VIEW)
    }

    /// One of the numbers, in the units of the crew.
    pub(crate) fn descent_number(&self, number: DescentNumber) -> f64 {
        let set = &self.memory.descent;
        let value = match number {
            DescentNumber::Altitude => set.altitude_ft,
            DescentNumber::Rate => set.rate_fpm,
            DescentNumber::Offset => set.offset_nm,
        };
        value * self.unit_of_descent(number)
    }

    /// What one of the unit's own is in that of the crew.
    const fn unit_of_descent(&self, number: DescentNumber) -> f64 {
        let units = &self.memory.settings.units;
        match number {
            DescentNumber::Altitude => units.altitude.of_a_foot(),
            DescentNumber::Rate => units.altitude.of_a_foot_in_a_minute(),
            DescentNumber::Offset => units.distance.of_a_mile(),
        }
    }

    /// How many figures it has at most, before the point and after it. Those of metres in a second
    /// are assumed.
    const fn descent_figures(&self, number: DescentNumber) -> [u32; 2] {
        match (number, self.memory.settings.units.altitude) {
            (DescentNumber::Altitude, _) => [5, 0],
            (DescentNumber::Rate, AltitudeUnit::Feet) => [4, 0],
            (DescentNumber::Rate, AltitudeUnit::Metres) => [2, 1],
            (DescentNumber::Offset, _) => [2, 0],
        }
    }

    /// 'Enter' on the keypad for one of the numbers. That a descent without any speed is refused is
    /// assumed.
    pub(crate) fn enter_descent(
        &mut self,
        number: DescentNumber,
        entry: &NumberEntry,
        is_minus: bool,
    ) -> Result<(), Refused> {
        let value = entry.value().ok_or(Refused::KeyInhibited)?;
        let value = value / self.unit_of_descent(number);
        let set = &mut self.memory.descent;
        match number {
            DescentNumber::Altitude => set.altitude_ft = if is_minus { -value } else { value },
            DescentNumber::Rate if value > 0.0 => set.rate_fpm = value,
            DescentNumber::Rate => return Err(Refused::ValueOutOfRange),
            DescentNumber::Offset => set.offset_nm = value,
        }
        self.begin_descent_again();
        self.session.pages.back();
        Ok(())
    }
}
