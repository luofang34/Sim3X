//! What stands beside the points of the plan: two columns of figures that the crew chooses
//! (190-01004-03 Rev. P, sec. 4.3.6).
//!
//! The course and the distances come with every row of the plan. What takes more work comes only
//! for the legs in view, and only while a column shows it.

use sim3x_lines::{Height, Refused, Seconds};

use crate::choices::choices;
use crate::navigator::Navigator;
use crate::pages::Page;
use crate::scroll::Scroll;
use crate::system::Setting;

use super::{PLAN_IN_VIEW, PlanPage};

choices!(
    /// What a column shows, in the order of the list (fig. 4-55).
    PlanColumn {
        /// The altitude at the point.
        Altitude => "ALT - Altitude",
        /// The distance over all legs up to there.
        Total => "CUM - Cumulative Distance",
        /// The length of the leg.
        Distance => "DIS - Distance",
        /// Its desired track.
        DesiredTrack => "DTK - Desired Track",
        /// The altitude that clears everything along it.
        SafeAltitude => "ESA - Enroute Safe Altitude",
        /// The time of day at its end.
        Arrival => "ETA - Estimated Time of Arrival",
        /// How long it takes.
        Enroute => "ETE - Estimated Time Enroute",
        /// The angle of the descent. It belongs to the vertical navigation, which an installer has
        /// to enable (sec. 4.3.3.1). None is known to have done so, and so it is not known.
        PathAngle => "FPA - Flight Path Angle",
    }
);

impl PlanColumn {
    /// Those of a unit that nobody has set (sec. 4.2). With vertical navigation enabled the first
    /// would be the altitude (sec. 4.3.6).
    pub const USUAL: [Self; 2] = [Self::DesiredTrack, Self::Distance];

    /// Its letters.
    pub const fn letters(self) -> &'static str {
        match self {
            Self::Altitude => "ALT",
            Self::Total => "CUM",
            Self::Distance => "DIS",
            Self::DesiredTrack => "DTK",
            Self::SafeAltitude => "ESA",
            Self::Arrival => "ETA",
            Self::Enroute => "ETE",
            Self::PathAngle => "FPA",
        }
    }

    /// Whether it is more than the rows of the plan tell.
    const fn is_asked_for(self) -> bool {
        matches!(
            self,
            Self::Altitude | Self::SafeAltitude | Self::Arrival | Self::Enroute
        )
    }
}

/// A touch of the page on which they are chosen (fig. 4-54).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnTouch {
    /// The key of a column, by its place.
    Field(usize),
    /// 'Restore Defaults'.
    Restore,
}

/// The legs of which the unit wants to know more than their rows tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegsAsked {
    /// The places in the plan of those in view.
    pub places: [Option<usize>; Self::COUNT],
    /// What stands beside them.
    pub columns: [PlanColumn; 2],
}

impl LegsAsked {
    /// How many there are at most.
    pub const COUNT: usize = PLAN_IN_VIEW;

    /// Whether `column` is one of those beside them.
    pub fn shows(&self, column: PlanColumn) -> bool {
        self.columns.contains(&column)
    }
}

/// What of a leg does not stand in its row. What is not known is none, and so is the altitude that
/// clears everything while no column shows it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LegMore {
    /// Its place in the plan.
    pub place: usize,
    /// How long it takes, or how long still.
    pub enroute: Option<Seconds>,
    /// How long it is until its end is reached.
    pub until: Option<Seconds>,
    /// The altitude at its end.
    pub altitude: Option<LegAltitude>,
    /// The one that clears everything along it.
    pub safe: Option<Height>,
}

/// The altitude at which a point is to be passed (fig. 4-48).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LegAltitude {
    /// It.
    At(Height),
    /// It or a higher one.
    AtOrAbove(Height),
    /// It or a lower one.
    AtOrBelow(Height),
    /// Any from the first, which is the lower, to the second.
    Between(Height, Height),
}

impl Navigator {
    pub(super) fn touch_columns(&mut self, touch: ColumnTouch) -> Result<(), Refused> {
        let settings = &mut self.memory.settings;
        match touch {
            ColumnTouch::Field(place) => {
                let setting = Setting::PlanColumn(place);
                let chosen = setting.chosen(settings).ok_or(Refused::KeyInhibited)?;
                // Fig. 4-55 has the one that holds in the middle.
                let scroll = Scroll::at(chosen.saturating_sub(1));
                self.session.pages.open(Page::Choice(setting, scroll));
            }
            ColumnTouch::Restore => settings.plan_columns = PlanColumn::USUAL,
        }
        Ok(())
    }

    /// The legs of which the list of the plan on which the crew works shows more than their rows
    /// tell.
    pub fn asks_legs(&self) -> Option<LegsAsked> {
        let Page::Plan(PlanPage::List(moved) | PlanPage::Stored(_, moved)) =
            self.session.pages.shown
        else {
            return None;
        };
        let columns = self.memory.settings.plan_columns;
        if !columns.into_iter().any(PlanColumn::is_asked_for) {
            return None;
        }
        let plan = self.worked_plan()?;
        let first = self
            .list_scroll(moved)
            .first(self.plan_rows(), PLAN_IN_VIEW);
        let place = |nth: usize| {
            let row = plan.row(first.saturating_add(nth))?;
            (!row.is_head()).then_some(row.place)
        };
        Some(LegsAsked {
            places: core::array::from_fn(place),
            columns,
        })
    }
}
