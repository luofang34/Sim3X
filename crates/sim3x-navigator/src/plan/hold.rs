//! A hold that the crew makes at a waypoint of the plan (sec. 4.2.3.1) or at the end of a direct
//! course (sec. 5.8).

use sim3x_lines::{Direction, Miles, Refused, Seconds};

use crate::choices::choices;
use crate::navigator::Navigator;
use crate::number::NumberEntry;
use crate::pages::Page;

use super::{
    DirectPage, Hand, PlanNumber, PlanPage, PlanPoint, PlanRequest, PointName, PreviewWay, Waypoint,
};

choices!(
    /// Which way the course goes that the crew enters for a hold.
    HoldWay {
        /// To the waypoint.
        Inbound => "Inbound",
        /// Away from it.
        Outbound => "Outbound",
    }
);

choices!(
    /// What ends the straight parts of a hold.
    HoldLegs {
        /// The time.
        Time => "Time",
        /// The distance.
        Distance => "Distance",
    }
);

choices!(
    /// A number that the crew enters for a hold.
    HoldNumber {
        /// The course.
        Course => "Course",
        /// How long a straight part takes, minutes and seconds.
        Time => "Leg Time",
        /// How long a straight part is, nautical miles.
        Distance => "Leg Distance",
        /// When the crew expects to be cleared on, hours and minutes in universal time.
        Cleared => "EFC",
    }
);

/// Progress on the outbound portion of an active holding pattern (sec. 6.7).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoldProgress {
    /// True while flying the outbound portion before turning inbound.
    pub is_outbound: bool,
    /// Timed leg target or distance leg flown/target.
    pub leg: HoldLeg,
}

/// What measures the outbound leg of an active holding pattern.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HoldLeg {
    /// Timed leg, target duration.
    Time(Seconds),
    /// Distance leg, distance flown outbound and target length.
    Distance {
        /// Distance flown on the outbound leg so far.
        flown: Miles,
        /// Target outbound length.
        target: Miles,
    },
}

/// What is displayed for an active holding pattern's outbound timer or distance (sec. 6.7).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HoldShown {
    /// Elapsed outbound seconds on a timed hold.
    Time {
        /// Elapsed time on the outbound leg.
        elapsed_s: f64,
        /// True while flying outbound before turning inbound.
        is_outbound: bool,
    },
    /// Distance flown outbound on a distance-based hold.
    Distance {
        /// Distance flown outbound so far.
        flown: Miles,
        /// True while flying outbound before turning inbound.
        is_outbound: bool,
    },
}

/// Tracks elapsed outbound time on a timed holding pattern (sec. 6.7).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct HoldTimer {
    is_running: bool,
    elapsed_s: f64,
}

impl HoldTimer {
    /// Advances the timer while flying outbound on a timed hold, resetting otherwise.
    pub(crate) fn follow(&mut self, progress: Option<HoldProgress>, step_s: f64) {
        match progress {
            Some(HoldProgress {
                is_outbound: true,
                leg: HoldLeg::Time(_),
            }) => {
                if !self.is_running {
                    self.elapsed_s = 0.0;
                    self.is_running = true;
                }
                self.elapsed_s += step_s;
            }
            _ => {
                self.is_running = false;
                self.elapsed_s = 0.0;
            }
        }
    }

    /// What should be displayed for `progress`, if a holding pattern is active.
    pub(crate) const fn shown(self, progress: Option<HoldProgress>) -> Option<HoldShown> {
        let Some(progress) = progress else {
            return None;
        };
        Some(match progress.leg {
            HoldLeg::Time(_) => HoldShown::Time {
                elapsed_s: self.elapsed_s,
                is_outbound: progress.is_outbound,
            },
            HoldLeg::Distance { flown, .. } => HoldShown::Distance {
                flown,
                is_outbound: progress.is_outbound,
            },
        })
    }
}

/// Whose waypoint has the hold.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HoldAt {
    /// That of the plan.
    Point(PlanPoint),
    /// That on the page for a direct course.
    Direct(Waypoint),
    /// The aircraft's present position (`P.POS`).
    PresentPosition,
}

impl HoldAt {
    /// What the waypoint is called.
    pub fn name(self) -> PointName {
        match self {
            Self::Point(point) => point.ident,
            Self::Direct(waypoint) => waypoint.ident,
            Self::PresentPosition => {
                crate::text::Text::new("P.POS").unwrap_or(crate::text::Text::EMPTY)
            }
        }
    }
}

/// The page for a hold with what is set on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoldPage {
    /// The course, counted as the crew wants it.
    pub course: Option<Direction>,
    /// Which way that goes.
    pub way: HoldWay,
    /// The way the turns go.
    pub turn: Hand,
    /// What ends the straight parts.
    pub legs: HoldLegs,
    /// How long they take, seconds.
    pub leg_s: u16,
    /// How long they are.
    pub leg: Option<Miles>,
    /// When the crew expects to be cleared on, minutes after midnight in universal time.
    pub cleared_min: Option<u16>,
}

/// A hold.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hold {
    /// The course to the waypoint.
    pub inbound: Direction,
    /// How far to the east of the true north the one lies from which that course is counted,
    /// degrees. None is the north of the compass at the waypoint.
    pub north_deg: Option<f64>,
    /// The way the turns go.
    pub turn: Hand,
    /// How long the straight parts are.
    pub length: HoldLength,
    /// When the crew expects to be cleared on, minutes after midnight in universal time.
    pub cleared_min: Option<u16>,
}

/// How long the straight parts of a hold are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HoldLength {
    /// They take that long.
    Time(Seconds),
    /// They are that long.
    Distance(Miles),
}

/// A touch of the page for a hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldTouch {
    /// A key that opens the keypad for a number.
    Number(HoldNumber),
    /// 'Direction'.
    Way,
    /// 'Turn'.
    Turn,
    /// 'Leg Type'.
    Legs,
    /// 'Preview'.
    Preview,
    /// 'Load Hold'.
    Load,
}

impl HoldPage {
    /// What stands on the page of fig. 4-30 beside the course, except for the time at its right:
    /// that this is so at first is assumed. Nobody tells a distance, so there is none.
    const fn first(course: Option<Direction>) -> Self {
        Self {
            course,
            way: HoldWay::Inbound,
            turn: Hand::Right,
            legs: HoldLegs::Time,
            leg_s: 60,
            leg: None,
            cleared_min: None,
        }
    }

    /// The course to the waypoint.
    pub fn inbound(&self) -> Option<Direction> {
        self.course_that_goes(HoldWay::Inbound)
    }

    /// The course away from it, on which the hold lies.
    pub fn outbound(&self) -> Option<Direction> {
        self.course_that_goes(HoldWay::Outbound)
    }

    fn course_that_goes(&self, way: HoldWay) -> Option<Direction> {
        let turn_deg = if self.way == way { 0.0 } else { 180.0 };
        Direction::new((self.course?.get() + turn_deg) % 360.0).ok()
    }

    /// The hold, once all of it is known.
    fn hold(&self, north_deg: Option<f64>) -> Option<Hold> {
        Some(Hold {
            inbound: self.inbound()?,
            north_deg,
            turn: self.turn,
            length: match self.legs {
                HoldLegs::Time => HoldLength::Time(Seconds::new(f64::from(self.leg_s)).ok()?),
                HoldLegs::Distance => HoldLength::Distance(self.leg?),
            },
            cleared_min: self.cleared_min,
        })
    }

    /// Whether all of it is known.
    pub fn is_whole(&self) -> bool {
        self.hold(None).is_some()
    }

    /// What stands on the keypad for `number` at first. Of a time it is the figures in a row.
    fn number(&self, number: HoldNumber) -> Option<f64> {
        let in_a_row = |value: u16| f64::from(value / 60 * 100 + value % 60);
        match number {
            HoldNumber::Course => self.course.map(Direction::get),
            HoldNumber::Time => Some(in_a_row(self.leg_s)),
            HoldNumber::Distance => self.leg.map(Miles::get),
            HoldNumber::Cleared => self.cleared_min.map(in_a_row),
        }
    }
}

/// Two numbers of which the second goes up to 59, from their figures in a row.
fn sixties(entry: &NumberEntry) -> Result<[u16; 2], Refused> {
    let value = entry.value().ok_or(Refused::KeyInhibited)? as u32;
    let first = u16::try_from(value / 100).map_err(|_| Refused::ValueOutOfRange)?;
    let second = (value % 100) as u16;
    if first > 99 || second > 59 {
        return Err(Refused::ValueOutOfRange);
    }
    Ok([first, second])
}

impl Navigator {
    /// Opens the page for a hold at `point` of the plan. The course is that of the leg which leads
    /// there; that is assumed.
    pub(super) fn open_hold(&mut self, point: PlanPoint) {
        let track = self
            .worked_plan()
            .and_then(|plan| plan.leg(point.place)?.track);
        let course = track.and_then(|track| self.angle(track));
        let page = HoldPage::first(course.map(|course| course.direction));
        self.open(PlanPage::Hold(HoldAt::Point(point), page));
    }

    /// Opens it for the aircraft's present position (`P.POS`), defaulting to the current heading
    /// or track in the crew's angle mode.
    pub(super) fn open_present_hold(&mut self) {
        let track = self
            .position()
            .and_then(|report| report.track)
            .and_then(|track| self.angle(track))
            .map(|angle| angle.direction);
        let heading = match self.memory.settings.units.angle {
            crate::units::NavAngle::Magnetic => self.inputs.heading,
            _ => self
                .true_heading()
                .and_then(|heading| self.angle(heading))
                .map(|angle| angle.direction),
        };
        self.open(PlanPage::Hold(
            HoldAt::PresentPosition,
            HoldPage::first(heading.or(track)),
        ));
    }

    /// Opens it for the waypoint on the page for a direct course, with the course to it
    /// (fig. 5-12) or with what was loaded there.
    pub(super) fn open_direct_hold(&mut self, direct: DirectPage) -> Result<(), Refused> {
        let at = HoldAt::Direct(direct.chosen.ok_or(Refused::KeyInhibited)?);
        let first = || HoldPage::first(self.direct_course(direct));
        let page = direct.hold.unwrap_or_else(first);
        self.open(PlanPage::Hold(at, page));
        Ok(())
    }

    pub(super) fn touch_hold(
        &mut self,
        (at, page): (HoldAt, HoldPage),
        touch: HoldTouch,
    ) -> Result<(), Refused> {
        let turned = match touch {
            HoldTouch::Way => HoldPage {
                way: match page.way {
                    HoldWay::Inbound => HoldWay::Outbound,
                    HoldWay::Outbound => HoldWay::Inbound,
                },
                ..page
            },
            HoldTouch::Turn => HoldPage {
                turn: match page.turn {
                    Hand::Left => Hand::Right,
                    Hand::Right => Hand::Left,
                },
                ..page
            },
            HoldTouch::Legs => HoldPage {
                legs: match page.legs {
                    HoldLegs::Time => HoldLegs::Distance,
                    HoldLegs::Distance => HoldLegs::Time,
                },
                ..page
            },
            HoldTouch::Number(number) => {
                self.open_number(PlanNumber::Hold(at, number), page.number(number));
                return Ok(());
            }
            HoldTouch::Preview => {
                if at == HoldAt::PresentPosition {
                    return Err(Refused::KeyInhibited);
                }
                let hold = self.hold_of(&page).ok_or(Refused::KeyInhibited)?;
                self.open_preview(PreviewWay::Hold(at, hold));
                return Ok(());
            }
            HoldTouch::Load => return self.load_hold(at, page),
        };
        self.session.pages.shown = Page::Plan(PlanPage::Hold(at, turned));
        Ok(())
    }

    pub(super) fn hold_of(&self, page: &HoldPage) -> Option<Hold> {
        page.hold(self.north_elsewhere())
    }

    /// 'Load Hold' beside its picture does what it does on its page. On a direct course nobody is
    /// asked for anything: the page of the course takes the hold.
    pub(super) fn load_previewed_hold(&mut self, way: PreviewWay) -> Result<(), Refused> {
        let PreviewWay::Hold(at, hold) = way else {
            return Err(Refused::KeyInhibited);
        };
        if let HoldAt::Point(point) = at {
            return self.request(PlanRequest::HoldAt(point, hold));
        }
        self.session.pages.back();
        match self.session.pages.shown {
            Page::Plan(PlanPage::Hold(at, page)) => self.load_hold(at, page),
            _ => Err(Refused::KeyInhibited),
        }
    }

    fn load_hold(&mut self, at: HoldAt, page: HoldPage) -> Result<(), Refused> {
        let hold = self.hold_of(&page).ok_or(Refused::KeyInhibited)?;
        match at {
            HoldAt::Point(point) => self.request(PlanRequest::HoldAt(point, hold)),
            HoldAt::PresentPosition => self.request(PlanRequest::HoldHere(hold)),
            HoldAt::Direct(_) => {
                self.session.pages.back();
                if let Page::Plan(PlanPage::Direct(direct)) = &mut self.session.pages.shown {
                    direct.hold = Some(page);
                }
                Ok(())
            }
        }
    }

    /// 'Enter' on the keypad for `number`.
    pub(super) fn enter_hold(
        &mut self,
        number: HoldNumber,
        entry: &NumberEntry,
    ) -> Result<(), Refused> {
        let course = match number {
            HoldNumber::Course => Some(self.entered_course(entry)?),
            _ => None,
        };
        let set = |page: HoldPage| -> Result<HoldPage, Refused> {
            Ok(match number {
                HoldNumber::Course => HoldPage { course, ..page },
                HoldNumber::Time => {
                    let [minutes, seconds] = sixties(entry)?;
                    let leg_s = minutes * 60 + seconds;
                    if leg_s == 0 {
                        return Err(Refused::ValueOutOfRange);
                    }
                    HoldPage { leg_s, ..page }
                }
                HoldNumber::Distance => {
                    let miles = entry.value().ok_or(Refused::KeyInhibited)?;
                    // Two figures before the point are what the key has room for.
                    if !(0.1..100.0).contains(&miles) {
                        return Err(Refused::ValueOutOfRange);
                    }
                    let leg = Some(Miles::new(miles)?);
                    HoldPage { leg, ..page }
                }
                HoldNumber::Cleared => {
                    let [hours, minutes] = sixties(entry)?;
                    if hours > 23 {
                        return Err(Refused::ValueOutOfRange);
                    }
                    let cleared_min = Some(hours * 60 + minutes);
                    HoldPage {
                        cleared_min,
                        ..page
                    }
                }
            })
        };
        let Some(Page::Plan(PlanPage::Hold(at, under))) = self.session.pages.under() else {
            return Err(Refused::KeyInhibited);
        };
        let page = set(under)?;
        self.session.pages.back();
        self.session.pages.shown = Page::Plan(PlanPage::Hold(at, page));
        Ok(())
    }
}
