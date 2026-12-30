//! The guidance along the plan, and the page 'Default Navigation' that shows it (sec. 1.11, 8.4
//! and 8.5).
//!
//! It comes from whoever has the plan, as the rows of the plan do. The unit shows it and asks for
//! what its crew wants of it.

use sim3x_lines::{Direction, Miles, Refused, Seconds};

use crate::choices::choices;
use crate::field::{Field, NAVIGATION_FIELDS};
use crate::home::HomeKey;
use crate::map::MapPage;
use crate::navigator::Navigator;
use crate::number::{COURSE_PLACES, NumberEntry};
use crate::output::ToFrom;
use crate::pages::{Page, Pages};
use crate::procedures::ApproachFix;
use crate::scroll::Scroll;
use crate::system::Setting;
use crate::text::Text;

use super::{HoldProgress, LegCourse, PlanRequest, PointName};

choices!(
    /// What the course indicator of the aircraft shows of this unit (sec. 8.4).
    CourseSource {
        /// The course along the plan.
        Gps => "GPS",
        /// What its receiver for navigation gets.
        Receiver => "VLOC",
    }
);

/// The leg that is flown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Leg {
    /// Where it begins.
    pub begin: LegBegin,
    /// What it leads to.
    pub to: LegPoint,
    /// What is flown after it.
    pub next: Option<LegPoint>,
    /// Whether that follows by itself.
    pub sequence: Sequence,
    /// How the aircraft is guided along it. None while nobody knows where it is.
    pub guidance: Option<Guidance>,
    /// Outbound timing or distance state when actively flying a holding pattern (sec. 6.7).
    pub hold: Option<HoldProgress>,
}

/// What a leg leads to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LegPoint {
    /// What it is called.
    pub ident: PointName,
    /// What it is for in the approach.
    pub fix: Option<ApproachFix>,
    /// What is flown until the leg ends at no point.
    pub course: Option<LegCourse>,
}

/// Where a leg begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegBegin {
    /// At a point.
    At(PointName),
    /// Where the aircraft was when the crew chose to fly direct.
    Direct,
    /// At no point that has a name.
    Nowhere,
}

/// Whether the plan goes on from one leg to the next.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sequence {
    /// It does. The crew can stop it in this way, if in any.
    Runs(Option<Stop>),
    /// This true course is held through that point.
    Held(Direction),
    /// It waits for the crew.
    Waits,
}

/// How the crew can stop the plan on the leg that is flown (sec. 8.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    /// With a course that is held through the point at the end of the leg.
    Course,
    /// It waits: such a leg takes no course.
    Waiting,
}

impl Sequence {
    /// What tells in the line along the bottom that the plan does not go on (sec. 8.5).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Runs(_) => "",
            Self::Held(_) => "OBS",
            Self::Waits => "SUSP",
        }
    }
}

/// How the aircraft is guided along the leg. Directions are true.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Guidance {
    /// The phase of flight in the letters of table 6-1.
    pub phase: Text<8>,
    /// The course.
    pub track: Direction,
    /// Where the course lies, as a share of full scale to the right. None on a leg without a line.
    pub needle: Option<f64>,
    /// How far the aircraft is to the right of the line, nautical miles. None on a leg without one.
    pub across_nm: Option<f64>,
    /// Whether the end of the leg lies ahead.
    pub to_from: Option<ToFrom>,
    /// The bearing to the point.
    pub bearing: Option<Direction>,
    /// How far it is.
    pub distance: Option<Miles>,
    /// How long it takes.
    pub enroute: Option<Seconds>,
    /// The end of the plan, if the way there is known.
    pub destination: Option<Destination>,
}

/// The end of the plan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Destination {
    /// How far it is along the plan.
    pub distance: Miles,
    /// How long that takes.
    pub enroute: Option<Seconds>,
}

/// The page with the guidance, and those that belong to it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum GuidancePage {
    /// It.
    Shown,
    /// Its menu.
    Menu,
    /// Its values, each a key that leads to others.
    Fields,
    /// The keypad for a course that is held.
    Course(NumberEntry),
}

/// A touch of those pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuidanceTouch {
    /// 'CDI'.
    Source,
    /// 'OBS', or 'SUSP' in its place.
    Hold,
    /// The leg, which leads to the flight plan.
    Leg,
    /// 'Map'.
    Map,
    /// 'Menu'.
    Menu,
    /// 'Configure User Fields'.
    Configure,
    /// 'Restore Defaults'.
    Restore,
    /// A value, by its place on the page.
    Field(usize),
}

/// What the key that holds a course does now (sec. 8.5).
#[derive(Debug, Clone, Copy, PartialEq)]
enum HoldKey {
    /// It holds this true course.
    Hold(Direction),
    /// It does nothing while there is no course to hold.
    Idle,
    /// It lets the course go.
    Release,
    /// It stops the plan on a leg that takes no course.
    Suspend,
    /// It lets the plan go on.
    Resume,
}

impl Navigator {
    /// The leg that is flown. Without a plan there is none.
    pub(crate) const fn leg(&self) -> Option<&Leg> {
        self.inputs.leg.as_ref()
    }

    /// The guidance along it, which rests on the position of this unit.
    pub(crate) fn guidance(&self) -> Option<&Guidance> {
        self.position()?;
        self.leg()?.guidance.as_ref()
    }

    /// What the course indicator shows of this unit.
    pub(crate) const fn course_source(&self) -> Option<CourseSource> {
        self.inputs.course_source
    }

    /// Opens the page on the Home page, from wherever the crew is.
    pub(crate) fn open_guidance(&mut self) {
        self.session.pages = Pages::first(Page::Home(Scroll::default()));
        self.open_from_home(HomeKey::DefaultNavigation);
    }

    fn hold_key(&self) -> HoldKey {
        if self.is_dead_reckoning() {
            return HoldKey::Idle;
        }
        let Some(leg) = self.leg() else {
            return HoldKey::Idle;
        };
        match leg.sequence {
            Sequence::Held(_) => HoldKey::Release,
            Sequence::Waits => HoldKey::Resume,
            Sequence::Runs(None) => HoldKey::Idle,
            Sequence::Runs(Some(Stop::Waiting)) => HoldKey::Suspend,
            Sequence::Runs(Some(Stop::Course)) => {
                let track = self.guidance().map(|guidance| guidance.track);
                track.map_or(HoldKey::Idle, HoldKey::Hold)
            }
        }
    }

    /// The word on that key, and whether it does something.
    pub(crate) fn hold_word(&self) -> (&'static str, bool) {
        match self.hold_key() {
            HoldKey::Hold(_) | HoldKey::Release => ("OBS", true),
            HoldKey::Idle => ("OBS", false),
            HoldKey::Suspend | HoldKey::Resume => ("SUSP", true),
        }
    }

    pub(crate) fn touch_guidance(&mut self, touch: GuidanceTouch) -> Result<(), Refused> {
        let Page::Guidance(shown) = self.session.pages.shown else {
            return Err(Refused::KeyInhibited);
        };
        match (shown, touch) {
            (GuidancePage::Shown, GuidanceTouch::Source) => self.change_source(),
            (GuidancePage::Shown, GuidanceTouch::Hold) => self.work_hold(),
            (GuidancePage::Shown, GuidanceTouch::Leg) => {
                self.open_plan();
                Ok(())
            }
            (GuidancePage::Shown, GuidanceTouch::Map) => {
                self.session.pages.open(Page::Map(MapPage::Shown));
                Ok(())
            }
            (GuidancePage::Shown, GuidanceTouch::Menu) => self.open_beside(GuidancePage::Menu),
            (GuidancePage::Menu, GuidanceTouch::Configure) => {
                self.session.pages.back();
                self.open_beside(GuidancePage::Fields)
            }
            // That it leaves the menu is assumed.
            (GuidancePage::Menu, GuidanceTouch::Restore) => {
                self.memory.settings.navigation_fields = NAVIGATION_FIELDS;
                self.session.pages.back();
                Ok(())
            }
            (GuidancePage::Fields, GuidanceTouch::Field(place)) => {
                self.open_choice(Setting::of_navigation(place).ok_or(Refused::KeyInhibited)?)
            }
            (GuidancePage::Shown, GuidanceTouch::Field(place)) => {
                let field = self.memory.settings.navigation_fields.get(place);
                self.work_field(*field.ok_or(Refused::KeyInhibited)?)
            }
            _ => Err(Refused::KeyInhibited),
        }
    }

    fn open_beside(&mut self, page: GuidancePage) -> Result<(), Refused> {
        self.session.pages.open(Page::Guidance(page));
        Ok(())
    }

    /// 'CDI' (sec. 8.4). While the indicator shows nothing of this unit the key does nothing: that
    /// is assumed.
    pub(crate) fn change_source(&mut self) -> Result<(), Refused> {
        if !self.setup.has_course_key {
            return Err(Refused::KeyInhibited);
        }
        let other = match self.course_source().ok_or(Refused::KeyInhibited)? {
            CourseSource::Gps => CourseSource::Receiver,
            CourseSource::Receiver => CourseSource::Gps,
        };
        self.ask_for(PlanRequest::Follow(other))
    }

    /// 'OBS' or 'SUSP' (sec. 8.5). The course of the leg is held at once, and the keypad for
    /// another stands over the page then. 'Cancel' leaves the one that is held; that is assumed.
    pub(crate) fn work_hold(&mut self) -> Result<(), Refused> {
        // A field at the side stays in reach while the keypad is shown.
        if matches!(
            self.session.pages.shown,
            Page::Guidance(GuidancePage::Course(_))
        ) {
            self.session.pages.back();
        }
        match self.hold_key() {
            HoldKey::Hold(track) => {
                self.ask_for(PlanRequest::Hold(track))?;
                let shown = self.angle(track).map(|angle| angle.direction.get());
                self.open_beside(GuidancePage::Course(NumberEntry::new(shown, COURSE_PLACES)))
            }
            HoldKey::Release => self.ask_for(PlanRequest::Release),
            HoldKey::Suspend => self.ask_for(PlanRequest::Suspend),
            HoldKey::Resume => self.ask_for(PlanRequest::Resume),
            HoldKey::Idle => Err(Refused::KeyInhibited),
        }
    }

    /// 'Enter' on the keypad for the course that is held.
    pub(crate) fn hold_entered(&mut self, entry: &NumberEntry) -> Result<(), Refused> {
        let course = self.entered_course(entry)?;
        let course = self.true_one(course).ok_or(Refused::KeyInhibited)?;
        self.ask_for(PlanRequest::Hold(course))?;
        self.session.pages.back();
        Ok(())
    }

    /// What a field does that is a key and not a value (tables 1-2 and 1-3).
    pub(crate) fn work_field(&mut self, field: Field) -> Result<(), Refused> {
        use crate::field::FieldFunction;
        match field {
            Field::Function(FieldFunction::Course) => self.change_source(),
            Field::Function(FieldFunction::Suspend) => self.work_hold(),
            Field::Function(FieldFunction::Timer) => self.run_timer(),
            Field::Function(FieldFunction::OnScene) => self.not_available(),
            Field::Page(page) => self.open_field_page(page),
            Field::Data(_) | Field::Function(FieldFunction::Off) => Err(Refused::KeyInhibited),
        }
    }
}
