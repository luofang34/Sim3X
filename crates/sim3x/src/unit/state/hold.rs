//! Draft state for the touchscreen user-defined hold editor popup.

use sim3x_avionics::Suite;
use sim3x_avionics::earth::wrap_360;
use sim3x_avionics::legs::{Length, Path, Side};
use sim3x_avionics::navdata::NavPoint;
use sim3x_avionics::suite::fms::{CrewHold, PlanLeg};

use super::super::planning::Worked;

/// Seconds in one UTC day.
const DAY_S: f64 = 86_400.0;
/// Eight cardinal/intercardinal compass names, starting at north.
const SIDES: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];

/// Where the hold being edited will be placed.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum HoldTarget {
    /// A leg of the flight plan being worked on (either the fix leg or its crew-hold leg).
    PlanLeg(usize),
    /// Direct-to hold at the given waypoint.
    Direct(Box<NavPoint>),
    /// Direct-to hold at the aircraft's present position (`P.POS`).
    PresentPosition,
}

/// Whether the entered course points toward or away from the holding fix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HoldWay {
    /// Course toward the fix.
    Inbound,
    /// Course away from the fix.
    Outbound,
}

/// Whether straight hold legs are measured by time or distance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HoldLegs {
    /// Duration in seconds.
    Time,
    /// Distance in nautical miles.
    Distance,
}

/// Editable holding-pattern parameters shown in the Hold popup.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct HoldDraft {
    /// Destination fix or leg for this hold.
    pub(crate) target: HoldTarget,
    /// Short identifier shown in titles and preview.
    pub(crate) label: String,
    /// Entered course, degrees magnetic.
    pub(crate) course_deg: f64,
    /// Whether `course_deg` is inbound or outbound.
    pub(crate) way: HoldWay,
    /// Direction of turns in the pattern.
    pub(crate) turn: Side,
    /// Whether straight legs use time or distance.
    pub(crate) legs: HoldLegs,
    /// Outbound leg time, seconds.
    pub(crate) leg_s: u16,
    /// Outbound leg distance, nautical miles.
    pub(crate) leg_nm: f64,
    /// Expected further clearance time, minutes after midnight UTC.
    pub(crate) efc_min: Option<u16>,
}

impl HoldDraft {
    /// Creates a draft for a flight plan leg, prefilling from an existing crew hold when present.
    pub(crate) fn for_plan_leg(suite: &Suite, worked: Worked, index: usize) -> Option<Self> {
        let plan = worked.plan(suite)?;
        let planned = plan.legs.get(index)?;
        let variation = suite.flight.variation_deg;
        let label = planned.ident().to_owned();
        if planned.is_crew_hold() {
            return Some(Self::from_existing(
                HoldTarget::PlanLeg(index),
                label,
                planned,
                variation,
            ));
        }
        // If the immediately following leg is already a crew hold at this fix, edit it.
        if let Some(next) = plan
            .legs
            .get(index.wrapping_add(1))
            .filter(|leg| leg.is_crew_hold())
        {
            return Some(Self::from_existing(
                HoldTarget::PlanLeg(index.wrapping_add(1)),
                next.ident().to_owned(),
                next,
                variation,
            ));
        }
        let leg_course = index
            .checked_sub(1)
            .and_then(|prev| plan.legs.get(prev)?.place())
            .zip(planned.place())
            .map(|(from, to)| wrap_360(from.course_deg(to) - variation));
        let course_deg = leg_course.unwrap_or_else(|| heading_or_zero(suite));
        Some(Self::defaults(
            HoldTarget::PlanLeg(index),
            label,
            course_deg,
        ))
    }

    /// Creates a draft for a direct-to hold at `point`.
    pub(crate) fn for_direct(suite: &Suite, point: NavPoint) -> Self {
        let label = point.ident.to_string();
        let course_deg = suite
            .sensed
            .gps
            .map(|fix| wrap_360(fix.at.course_deg(point.at) - suite.flight.variation_deg))
            .unwrap_or_else(|| heading_or_zero(suite));
        Self::defaults(HoldTarget::Direct(Box::new(point)), label, course_deg)
    }

    /// Creates a draft for a hold at the aircraft's present position (`P.POS`).
    pub(crate) fn for_present_position(suite: &Suite) -> Self {
        let track = suite
            .sensed
            .gps
            .map(|fix| wrap_360(fix.track_deg - suite.flight.variation_deg));
        let course_deg = heading_opt(suite).or(track).unwrap_or(0.0);
        Self::defaults(HoldTarget::PresentPosition, "P.POS".to_owned(), course_deg)
    }

    fn defaults(target: HoldTarget, label: String, course_deg: f64) -> Self {
        Self {
            target,
            label,
            course_deg: wrap_360(course_deg),
            way: HoldWay::Inbound,
            turn: Side::Right,
            legs: HoldLegs::Time,
            leg_s: 60,
            leg_nm: 4.0,
            efc_min: None,
        }
    }

    fn from_existing(target: HoldTarget, label: String, leg: &PlanLeg, variation_deg: f64) -> Self {
        let mut draft = Self::defaults(target, label, 0.0);
        if let Path::Hold {
            inbound_deg,
            turn,
            length,
        } = leg.leg().path()
        {
            draft.course_deg = wrap_360(*inbound_deg - variation_deg);
            draft.turn = *turn;
            match *length {
                Length::Time(s) => {
                    draft.legs = HoldLegs::Time;
                    draft.leg_s = s.round().clamp(1.0, 5_999.0) as u16;
                }
                Length::Distance(nm) => {
                    draft.legs = HoldLegs::Distance;
                    draft.leg_nm = nm.clamp(0.1, 99.9);
                }
            }
        }
        if let Some(cleared_s) = leg.cleared_s() {
            let secs = cleared_s.rem_euclid(DAY_S);
            draft.efc_min = Some(((secs / 60.0).round() as u16) % 1_440);
        }
        draft
    }

    /// Magnetic inbound course toward the fix.
    pub(crate) fn inbound_deg(&self) -> f64 {
        match self.way {
            HoldWay::Inbound => wrap_360(self.course_deg),
            HoldWay::Outbound => wrap_360(self.course_deg + 180.0),
        }
    }

    /// Magnetic outbound course away from the fix (where the racetrack lies).
    pub(crate) fn outbound_deg(&self) -> f64 {
        wrap_360(self.inbound_deg() + 180.0)
    }

    /// Cardinal or intercardinal side of the fix on which the hold lies.
    pub(crate) fn side(&self) -> &'static str {
        let index = ((self.outbound_deg() + 22.5) / 45.0).floor() as usize % SIDES.len();
        SIDES.get(index).copied().unwrap_or("N")
    }

    /// Short title for the popup header.
    pub(crate) fn title(&self) -> String {
        if self.target == HoldTarget::PresentPosition {
            "Hold at PPOS".to_owned()
        } else {
            format!("Hold at {}", self.label)
        }
    }

    /// Converts the draft to a validated `CrewHold` command payload.
    pub(crate) fn to_crew_hold(&self, now_utc_s: Option<f64>) -> Result<CrewHold, &'static str> {
        let length = match self.legs {
            HoldLegs::Time if self.leg_s == 0 => return Err("Enter time above 0:00"),
            HoldLegs::Time => Length::Time(f64::from(self.leg_s)),
            HoldLegs::Distance if !(0.1..=99.9).contains(&self.leg_nm) => {
                return Err("Enter 0.1 to 99.9 NM");
            }
            HoldLegs::Distance => Length::Distance(self.leg_nm),
        };
        let cleared_s = match (self.efc_min, now_utc_s) {
            (None, _) => None,
            (Some(min), Some(now_s)) => Some(next_utc(f64::from(min) * 60.0, now_s)),
            (Some(_), None) => return Err("No GPS time for EFC"),
        };
        Ok(CrewHold {
            inbound_deg: self.inbound_deg(),
            turn: self.turn,
            length,
            cleared_s,
        })
    }

    /// Formats leg time as `M:SS`.
    pub(crate) fn format_time(&self) -> String {
        format!("{}:{:02}", self.leg_s / 60, self.leg_s % 60)
    }

    /// Formats leg time as numeric keypad prefill `MMSS`.
    pub(crate) fn prefill_time(&self) -> String {
        format!("{}{:02}", self.leg_s / 60, self.leg_s % 60)
    }

    /// Formats optional EFC time as `HH:MM UTC` or `None`.
    pub(crate) fn format_efc(&self) -> String {
        self.efc_min.map_or_else(
            || "None".to_owned(),
            |min| format!("{:02}:{:02} UTC", min / 60, min % 60),
        )
    }

    /// Formats optional EFC time as numeric keypad prefill `HHMM`.
    pub(crate) fn prefill_efc(&self) -> String {
        self.efc_min
            .map_or_else(String::new, |min| format!("{:02}{:02}", min / 60, min % 60))
    }
}

/// Parses an `MMSS` integer into seconds, rejecting zero or seconds >= 60.
pub(crate) fn parse_mmss(typed: &str) -> Result<u16, &'static str> {
    let raw: u32 = typed.parse().map_err(|_| "Enter MMSS")?;
    let minutes = u16::try_from(raw / 100).map_err(|_| "Enter 0:01 to 99:59")?;
    let seconds = (raw % 100) as u16;
    if minutes > 99 || seconds > 59 || (minutes == 0 && seconds == 0) {
        return Err("Enter 0:01 to 99:59");
    }
    Ok(minutes.wrapping_mul(60).wrapping_add(seconds))
}

/// Parses an `HHMM` integer into minutes past midnight UTC (empty clears to `None`).
pub(crate) fn parse_hhmm(typed: &str) -> Result<Option<u16>, &'static str> {
    if typed.is_empty() {
        return Ok(None);
    }
    let raw: u32 = typed.parse().map_err(|_| "Enter HHMM")?;
    let hours = raw / 100;
    let minutes = raw % 100;
    if hours > 23 || minutes > 59 {
        return Err("Enter 0000 to 2359");
    }
    Ok(Some((hours * 60 + minutes) as u16))
}

fn heading_opt(suite: &Suite) -> Option<f64> {
    suite
        .sensed
        .attitude
        .and_then(|a| a.heading_deg)
        .map(wrap_360)
}

fn heading_or_zero(suite: &Suite) -> f64 {
    heading_opt(suite).unwrap_or(0.0)
}

/// Next occurrence of `day_s` seconds after midnight UTC at or after `now_s`.
fn next_utc(day_s: f64, now_s: f64) -> f64 {
    let ahead = (day_s - now_s) % DAY_S;
    now_s + ahead + if ahead < 0.0 { DAY_S } else { 0.0 }
}
