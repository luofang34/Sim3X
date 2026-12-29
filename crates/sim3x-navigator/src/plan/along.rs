//! A point on the way before or behind a waypoint of the plan (sec. 4.2.1.4).

use sim3x_lines::Refused;

use crate::navigator::Navigator;
use crate::number::NumberEntry;
use crate::pages::Page;

use super::{PlanNumber, PlanPage, PlanPoint, PlanRequest};

/// How far from the waypoint it can lie, nautical miles.
const REACH_NM: core::ops::RangeInclusive<u16> = 1..=200;

/// Where such a point is to lie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlongTrack {
    /// The waypoint.
    pub point: PlanPoint,
    /// It lies before that, and not behind.
    pub is_before: bool,
}

impl AlongTrack {
    /// The name of the key that turns it round.
    pub const MODE: &str = "Mode";

    /// The word on that key.
    pub const fn mode(self) -> &'static str {
        if self.is_before { "Before" } else { "After" }
    }
}

impl Navigator {
    /// Opens the keypad for the distance from `point`. Before a waypoint is what fig. 4-16 has;
    /// that it is so at first is assumed. Nothing lies before the first one.
    pub(super) fn open_along(&mut self, point: PlanPoint) {
        let is_before = point.place > 0;
        let along = AlongTrack { point, is_before };
        self.open_number(PlanNumber::AlongTrack(along), Some(0.0));
    }

    pub(super) fn turn_along(
        &mut self,
        along: AlongTrack,
        entry: NumberEntry,
    ) -> Result<(), Refused> {
        if along.point.place == 0 {
            return Err(Refused::KeyInhibited);
        }
        let turned = AlongTrack {
            is_before: !along.is_before,
            ..along
        };
        let number = PlanNumber::AlongTrack(turned);
        self.session.pages.shown = Page::Plan(PlanPage::Number(number, entry));
        Ok(())
    }

    /// 'Enter' on that keypad.
    pub(super) fn enter_along(
        &mut self,
        along: AlongTrack,
        entry: &NumberEntry,
    ) -> Result<(), Refused> {
        let miles = entry.value().ok_or(Refused::KeyInhibited)? as u16;
        if !REACH_NM.contains(&miles) {
            // The key waits for no figure, so it has to say why it does nothing (fig. 4-16).
            self.refuse_request();
            return Err(Refused::ValueOutOfRange);
        }
        let sign = if along.is_before { -1 } else { 1 };
        self.request(PlanRequest::AlongTrack(along.point, sign * miles as i16))
    }
}
