//! The figures beside the points of the plan (190-01004-03 Rev. P, sec. 4.3.6).

use sim3x_lines::{Height, Miles, Seconds};

use crate::clock::Clock;
use crate::navigator::Navigator;
use crate::plan::{LegAltitude, PlanColumn, PlanRow};

use super::angle::Angle;

/// A figure beside a point. None stands for dashes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlanValue {
    /// A course, or the angle of a descent.
    Angle(Option<Angle>),
    /// A distance.
    Distance(Option<Miles>),
    /// How long a leg takes.
    Duration(Option<Seconds>),
    /// A time of day.
    Time(Option<Clock>),
    /// The altitude at the point. It is that of the databases, and nothing guides the aircraft to
    /// it (table 4-1).
    Altitude(Option<LegAltitude>),
    /// Another height.
    Height(Option<Height>),
}

impl Navigator {
    /// What stands in `column` beside the point of `row`.
    pub(super) fn plan_value(&self, column: PlanColumn, row: &PlanRow) -> PlanValue {
        let mut told = self.inputs.legs.iter().flatten();
        let more = told.find(|leg| leg.place == row.place);
        match column {
            PlanColumn::DesiredTrack => {
                PlanValue::Angle(row.track.and_then(|track| self.angle(track)))
            }
            PlanColumn::Distance => PlanValue::Distance(row.distance),
            PlanColumn::Total => PlanValue::Distance(row.total),
            PlanColumn::Enroute => PlanValue::Duration(more.and_then(|leg| leg.enroute)),
            PlanColumn::Arrival => {
                let until = more.and_then(|leg| leg.until);
                PlanValue::Time(until.and_then(|until| self.clock_in(until)))
            }
            PlanColumn::Altitude => PlanValue::Altitude(more.and_then(|leg| leg.altitude)),
            PlanColumn::SafeAltitude => PlanValue::Height(more.and_then(|leg| leg.safe)),
            PlanColumn::PathAngle => PlanValue::Angle(None),
        }
    }
}
