//! What stands on the page with the guidance (190-01004-03 Rev. P, sec. 1.11, 8.4 and 8.5).

use crate::field::{Field, FieldPlace};
use crate::navigator::Navigator;
use crate::number::NumberEntry;
use crate::output::ToFrom;
use crate::plan::{CourseSource, GuidancePage, HoldShown, LegBegin, LegPoint, PointName, Sequence};
use crate::procedures::ApproachFix;

use super::Ink;
use super::angle::Angle;
use super::course::CourseView;
use super::system::FieldView;

/// The page with the guidance, or one that belongs to it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GuidanceView {
    /// It (fig. 1-22).
    Shown(GuidanceShown),
    /// Its menu (fig. 1-23).
    Menu,
    /// Its values, each a key that leads to others (fig. 1-24).
    Fields([FieldView; 6]),
    /// The keypad for a course that is held, counted as the crew wants it.
    Course(NumberEntry),
}

impl GuidanceView {
    /// The title of the page.
    pub const TITLE: &str = "Default Navigation";
    /// That of its menu.
    pub const MENU: &str = "Default Navigation Menu";
    /// The key for other values.
    pub const CONFIGURE: &str = "Configure User Fields";
    /// The key for the values of a unit that nobody has set.
    pub const RESTORE: &str = "Restore Defaults";
    /// The title of the keypad. The word is assumed.
    pub const COURSE: &str = "OBS Course";
}

/// What stands on the page itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GuidanceShown {
    /// The values, row by row. None where the crew wants nothing.
    pub fields: [Option<FieldView>; 6],
    /// The leg that is flown.
    pub leg: Option<LegView>,
    /// The needle of its course indicator, which shows the course along the plan whatever that of
    /// the aircraft shows (sec. 8.4). None without its guidance.
    pub needle: Option<NeedleView>,
    /// The key for the source, if the unit has it, and whether it does something now.
    pub source_key: Option<bool>,
    /// The word on the key that holds a course, and whether it does something now.
    pub hold_key: (&'static str, bool),
    /// Outbound timer or distance while actively flying a holding pattern (sec. 6.7).
    pub hold: Option<HoldShown>,
}

/// The leg that is flown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LegView {
    /// What stands before the point that it leads to.
    pub begin: BeginView,
    /// What it leads to.
    pub to: EndView,
    /// What is flown after it.
    pub next: Option<EndView>,
}

/// What a leg leads to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EndView {
    /// A point, or what else ends it, and what the point is for in the approach (fig. 8-48).
    At(PointName, Option<ApproachFix>),
    /// The turn onto the next leg, until which this is flown.
    Turn(CourseView),
}

/// What stands before the point to which the leg leads.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BeginView {
    /// Where the leg begins, if anywhere.
    Leg(LegBegin),
    /// The course that is held through the point (fig. 8-48). None stands for dashes.
    Held(Option<Angle>),
    /// What is flown on a leg that leads to no waypoint. That it stands there as a course that is
    /// held does is assumed: no figure has such a leg on this page.
    Flown(CourseView),
}

impl BeginView {
    /// The word before a course that is held.
    pub const HELD: &str = "obs";
}

/// The needle of the course indicator.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NeedleView {
    /// Where it stands, as a share of full scale to the right. None on a leg without a line.
    pub right: Option<f64>,
    /// Whether the point lies ahead.
    pub to_from: Option<ToFrom>,
}

impl CourseSource {
    /// Its colour in the line along the bottom. The figures have that of the satellites (fig. 1-22);
    /// the other is that of the picture on the key.
    pub const fn ink(self) -> Ink {
        match self {
            Self::Gps => Ink::Magenta,
            Self::Receiver => Ink::Green,
        }
    }
}

/// The state of the navigation in the line along the bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Annunciations {
    /// What the course indicator of the aircraft shows (sec. 8.4).
    pub source: Option<CourseSource>,
    /// The letters that tell that the plan does not go on by itself. Empty while it does.
    pub sequence: &'static str,
}

impl Navigator {
    pub(super) fn guidance_view(&self, page: GuidancePage) -> GuidanceView {
        match page {
            GuidancePage::Shown => GuidanceView::Shown(self.guidance_shown()),
            GuidancePage::Menu => GuidanceView::Menu,
            GuidancePage::Fields => {
                let fields = self.memory.settings.navigation_fields;
                GuidanceView::Fields(fields.map(|field| self.view_of(field)))
            }
            GuidancePage::Course(entry) => GuidanceView::Course(entry),
        }
    }

    fn guidance_shown(&self) -> GuidanceShown {
        let fields = self.memory.settings.navigation_fields;
        let leg = self.leg();
        GuidanceShown {
            fields: fields.map(|field| (!field.is_off()).then(|| self.view_of(field))),
            leg: leg.map(|leg| LegView {
                begin: match leg.sequence {
                    Sequence::Held(course) => BeginView::Held(self.angle(course)),
                    Sequence::Runs(_) | Sequence::Waits => match leg.to.course {
                        Some(course) if !course.is_all => {
                            BeginView::Flown(self.course_view(course))
                        }
                        _ => BeginView::Leg(leg.begin),
                    },
                },
                to: self.leg_end(&leg.to),
                next: leg.next.map(|next| self.leg_end(&next)),
            }),
            needle: self.guidance().map(|guidance| NeedleView {
                right: guidance.needle,
                to_from: (!self.is_dead_reckoning())
                    .then_some(guidance.to_from)
                    .flatten(),
            }),
            source_key: self
                .setup
                .has_course_key
                .then(|| self.course_source().is_some()),
            hold_key: self.hold_word(),
            hold: self.session.hold_timer.shown(leg.and_then(|leg| leg.hold)),
        }
    }

    fn leg_end(&self, leg: &LegPoint) -> EndView {
        match leg.course {
            Some(course) if course.is_all => EndView::Turn(self.course_view(course)),
            _ => EndView::At(leg.ident, leg.fix),
        }
    }

    /// `field` with its value.
    pub(super) fn view_of(&self, field: Field) -> FieldView {
        FieldView {
            field,
            value: self.value_of(field),
        }
    }

    /// Nothing of it stands there before the start pages are over; that is assumed.
    pub(super) fn annunciations(&self) -> Annunciations {
        if !self.session.is_started {
            return Annunciations::default();
        }
        let sequence = self.leg().map_or("", |leg| leg.sequence.as_str());
        Annunciations {
            source: self.course_source(),
            sequence,
        }
    }

    /// The field at the right, unless it is set to 'OFF'.
    pub(super) fn field_view(&self) -> Option<FieldView> {
        let field = self.memory.settings.field_at(FieldPlace::Side)?;
        (!field.is_off()).then(|| self.view_of(field))
    }
}
