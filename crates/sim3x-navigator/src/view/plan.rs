//! What stands on the pages with the flight plan (190-01004-03 Rev. P, sec. 4).

use sim3x_lines::{Direction, Miles};

use crate::keyboard::KeySet;
use crate::name::NameEntry;
use crate::navigator::Navigator;
use crate::number::NumberEntry;
use crate::plan::{
    Beside, IDENT_PLACES, PLAN_IN_VIEW, Place, PlanField, PlanKey, PlanNumber, PlanPage, PlanPoint,
    PlanQuestion, PlanRow, PointName, RowKind, Waypoint, WaypointKey,
};
use crate::procedures::{LoadedProcedure, ProcedureKind};
use crate::scroll::Scroll;
use crate::text::Text;
use crate::units::NavAngle;
use crate::view::LINES_IN_VIEW;
use crate::view::airway::{AirwayListView, AirwayOptionsView, AirwayView};
use crate::view::direct::DirectView;
use crate::view::hold::HoldView;
use crate::view::parallel::ParallelView;
use crate::view::preview::PreviewView;

/// A page that has to do with the plan.
#[expect(
    clippy::large_enum_variant,
    reason = "the unit is one value that is copied whole, without a heap"
)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlanPageView {
    /// The list of its points.
    List(PlanListView),
    /// What can be done with one of them.
    Options(WaypointView),
    /// What can be done with the whole.
    Menu(PlanMenuView),
    /// The question before something is done.
    Asks(QuestionView),
    /// The keypad for an identifier.
    Ident(IdentView),
    /// The waypoints that have it.
    Several(SeveralView),
    /// The page for a direct course.
    Direct(DirectView),
    /// The page for a course beside the plan.
    Parallel(ParallelView),
    /// The page for a hold.
    Hold(HoldView),
    /// What can be done with an airway.
    AirwayOptions(AirwayOptionsView),
    /// The page on which an airway is put together.
    Airway(AirwayView),
    /// A list on it.
    AirwayList(AirwayListView),
    /// The picture of the plan or of an airway.
    Preview(PreviewView),
    /// The keypad for a number.
    Number(PlanNumber, NumberEntry),
}

/// The list of the points of the plan (sec. 4.2).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlanListView {
    /// Where the plan begins and where it ends, for the title.
    pub ends: [PointName; 2],
    /// The point outside the plan to which the aircraft flies, which stands there instead
    /// (sec. 5.6).
    pub direct: Option<Waypoint>,
    /// What the two columns of figures show.
    pub columns: [PlanField; 2],
    /// Those in view.
    pub lines: [Option<PlanLine>; PLAN_IN_VIEW],
}

/// A line of the list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlanLine {
    /// A point of the plan.
    Point(PointLine),
    /// What several legs belong to, before their points (fig. 4-27 and 6-7).
    Head(HeadLine),
    /// The key for one more.
    Add,
}

impl PlanLine {
    /// The words of that key.
    pub const ADD: &str = "Add Waypoint";
}

/// What several legs belong to in its line, which is a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeadLine {
    /// What that is.
    pub head: Head,
    /// While its points are not shown: the leg that is flown begins or ends at one of them. That
    /// the mark stands here then is assumed.
    pub leg: Option<LegMark>,
}

/// What several legs of the plan belong to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Head {
    /// An airway.
    Airway {
        /// Its name.
        name: Text<24>,
        /// The point at which it is left.
        exit: PointName,
    },
    /// A procedure of this kind (fig. 6-7, 6-14 and 6-22).
    Procedure(ProcedureKind, LoadedProcedure),
}

/// A point of the plan in its line, which is a key.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointLine {
    /// Its identifier, or what is flown until a leg ends that ends at no point.
    pub ident: PointName,
    /// Its name, which a hold has not.
    pub name: Text<24>,
    /// What the line stands for.
    pub kind: RowKind,
    /// The figures beside it.
    pub values: [PlanValue; 2],
    /// The leg that is flown begins or ends there.
    pub leg: Option<LegMark>,
    /// The leg is flown beside the plan (sec. 4.3.5).
    pub is_beside: bool,
    /// It is on the airway in the last [`HeadLine`] of one before it, from which a line leads here.
    pub branch: Option<Branch>,
}

/// How the line that leads from the row of an airway to its points goes on at one of them
/// (fig. 4-27).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Branch {
    /// To the next point.
    GoesOn,
    /// Nowhere.
    Ends,
}

/// The mark of the leg that is flown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegMark {
    /// It begins there.
    From,
    /// It ends there.
    To,
    /// The aircraft flies to the point by itself.
    Direct,
}

/// A figure beside a point. None stands for dashes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlanValue {
    /// A course.
    Angle(Option<Angle>),
    /// A distance.
    Distance(Option<Miles>),
}

/// An angle as the crew wants it counted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Angle {
    /// It.
    pub direction: Direction,
    /// What it is counted from.
    pub from: NavAngle,
}

/// The options of a waypoint (sec. 4.2.1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaypointView {
    /// The waypoint.
    pub point: PlanPoint,
    /// What its row stands for.
    pub kind: RowKind,
    /// The keys that are there, and whether they do anything now.
    pub keys: [Option<(WaypointKey, bool)>; WaypointKey::ALL.len()],
}

impl WaypointView {
    /// What stands behind the identifier in the title.
    pub const fn title(&self) -> &'static str {
        match self.kind {
            RowKind::Hold => "Hold Options",
            RowKind::Airway { .. } => AirwayOptionsView::TITLE,
            RowKind::Waypoint(_) | RowKind::AlongTrack | RowKind::Leg | RowKind::Procedure(_) => {
                "Waypoint Options"
            }
        }
    }
}

/// The menu of the plan (sec. 4.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlanMenuView {
    /// Its keys, and whether they do anything now.
    pub keys: [(PlanKey, bool); PlanKey::ALL.len()],
    /// The aircraft flies beside the plan, which a key ends then (sec. 4.3.5).
    pub is_beside: bool,
}

impl PlanMenuView {
    /// Its title.
    pub const TITLE: &str = "Active Flight Plan Menu";

    /// The words of `key`.
    pub const fn words(&self, key: PlanKey) -> &'static str {
        match key {
            PlanKey::ParallelTrack if self.is_beside => "Deactivate PTK",
            _ => key.as_str(),
        }
    }
}

/// The question before something is done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuestionView {
    /// It.
    pub question: PlanQuestion,
    /// Where the leg begins that would be flown.
    pub from: Option<PointName>,
    /// The name of the airway that would be taken out.
    pub airway: Option<Text<24>>,
}

impl QuestionView {
    /// Its words. Those for a leg and for a hold are of the guide, the others are ours.
    pub const fn words(&self) -> &'static str {
        match self.question {
            PlanQuestion::Activate(_) => "Activate Leg?",
            PlanQuestion::Remove(_) => "Remove Waypoint?",
            PlanQuestion::RemoveHold(_) => "Remove Holding Pattern?",
            PlanQuestion::RemoveAirway(_) => "Remove Airway?",
            PlanQuestion::Delete => "Delete Flight Plan?",
        }
    }

    /// The row that it is about.
    pub const fn point(&self) -> Option<PlanPoint> {
        match self.question {
            PlanQuestion::Activate(point)
            | PlanQuestion::Remove(point)
            | PlanQuestion::RemoveHold(point)
            | PlanQuestion::RemoveAirway(point) => Some(point),
            PlanQuestion::Delete => None,
        }
    }
}

/// The keypad for an identifier (sec. 1.12 and 4.1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IdentView {
    /// What was entered.
    pub entry: NameEntry<IDENT_PLACES>,
    /// The keys in view.
    pub keys: KeySet,
    /// The waypoint in the field: that which is called so, or the first in the alphabet that
    /// begins so.
    pub found: Option<Place>,
    /// Several are called so.
    pub has_several: bool,
    /// The nearest that begins so, on a key of its own.
    pub predicted: Option<Place>,
}

impl IdentView {
    /// What stands under the field when several are called so.
    pub const SEVERAL: &str = "Duplicates found";
    /// What stands there when none begins so. The words are ours.
    pub const NONE: &str = "Not found";
    /// The name of the key with the nearest.
    pub const PREDICTED: &str = "FastFind";
}

/// The waypoints that are called alike.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeveralView {
    /// How they are called.
    pub ident: PointName,
    /// Those in view.
    pub lines: [Option<Place>; LINES_IN_VIEW],
}

impl SeveralView {
    /// Its title, which is that of the same window on the display.
    pub const TITLE: &str = "Duplicates Found";
}

impl Navigator {
    pub(super) fn plan_page(&self, page: PlanPage) -> PlanPageView {
        match page {
            PlanPage::List(moved) => PlanPageView::List(self.plan_list(self.list_scroll(moved))),
            PlanPage::Direct(page) => PlanPageView::Direct(self.direct_view(page)),
            PlanPage::Parallel(track) => PlanPageView::Parallel(self.parallel_view(track)),
            PlanPage::Hold(at, page) => PlanPageView::Hold(HoldView { at, page }),
            PlanPage::AirwayOptions(..) => PlanPageView::AirwayOptions(self.airway_options()),
            PlanPage::Airway(page) => PlanPageView::Airway(Self::airway_view(page)),
            PlanPage::AirwayList(page, choice, scroll) => {
                PlanPageView::AirwayList(self.airway_list_view(page, choice, scroll))
            }
            PlanPage::Preview(page) => PlanPageView::Preview(self.preview_view(page)),
            PlanPage::Number(number, entry) => PlanPageView::Number(number, entry),
            PlanPage::Options(point, kind, _) => PlanPageView::Options(WaypointView {
                point,
                kind,
                keys: WaypointKey::ALL.map(|key| Some((key, self.waypoint_key(key, point, kind)?))),
            }),
            PlanPage::Menu => PlanPageView::Menu(PlanMenuView {
                keys: PlanKey::ALL.map(|key| (key, self.plan_key_works(key))),
                is_beside: matches!(self.beside_the_plan(), Beside::Flown(_)),
            }),
            PlanPage::Asks(question) => {
                let view = QuestionView {
                    question,
                    from: None,
                    airway: None,
                };
                let of = |point: PlanPoint| {
                    let plan = self.plan()?;
                    Some((plan.before(point.place), plan.airway(point.place)))
                };
                let (from, airway) = view.point().and_then(of).unwrap_or_default();
                let airway = airway.map(|airway| airway.name);
                PlanPageView::Asks(QuestionView {
                    from,
                    airway,
                    ..view
                })
            }
            PlanPage::Ident(page) => {
                let places = self.places();
                PlanPageView::Ident(IdentView {
                    entry: page.entry,
                    keys: self.memory.settings.keyboard.keys(self.session.key_set),
                    found: places.and_then(|places| places.found.into_iter().next().flatten()),
                    has_several: places.is_some_and(|places| places.count() > 1),
                    predicted: places.and_then(|places| places.predicted),
                })
            }
            PlanPage::Several(page, scroll) => {
                let mut shown = self.several_from(scroll);
                let ident = Text::new(page.entry.text().as_str());
                PlanPageView::Several(SeveralView {
                    ident: ident.unwrap_or(Text::EMPTY),
                    lines: core::array::from_fn(|_| shown.next()),
                })
            }
        }
    }

    fn plan_list(&self, scroll: Scroll) -> PlanListView {
        let columns = PlanField::USUAL;
        let plan = self.plan();
        let first = scroll.first(self.plan_rows(), PLAN_IN_VIEW);
        let line = |nth: usize| {
            let line = first.saturating_add(nth);
            if line == self.plan_lines() {
                return Some(PlanLine::Add);
            }
            let row = plan?.row(line)?;
            if row.is_head() {
                return Some(PlanLine::Head(HeadLine {
                    head: self.head(&row)?,
                    leg: row.is_airway().then(|| self.airway_mark(line)).flatten(),
                }));
            }
            Some(PlanLine::Point(PointLine {
                ident: row.ident,
                name: row.name,
                kind: row.kind,
                values: columns.map(|column| self.plan_value(column, &row)),
                leg: self.leg_mark(&row),
                is_beside: row.is_beside,
                branch: row.is_under_head.then(|| self.branch(line)),
            }))
        };
        PlanListView {
            ends: plan.map_or([Text::EMPTY; 2], |plan| plan.ends),
            direct: plan.and_then(|plan| plan.direct),
            columns,
            lines: core::array::from_fn(line),
        }
    }

    fn head(&self, row: &PlanRow) -> Option<Head> {
        if let RowKind::Procedure(kind) = row.kind {
            return Some(Head::Procedure(kind, self.procedures().loaded(kind)?));
        }
        Some(Head::Airway {
            name: row.name,
            exit: row.ident,
        })
    }

    /// How the line of the points under the row of an airway goes on at the one in `line`.
    fn branch(&self, line: usize) -> Branch {
        let next = line.checked_add(1).and_then(|next| self.plan()?.row(next));
        if next.is_some_and(|row| row.is_under_head) {
            Branch::GoesOn
        } else {
            Branch::Ends
        }
    }

    /// The mark on the row of an airway at `line`, which stands for the leg that is flown or
    /// for the one before it.
    fn airway_mark(&self, line: usize) -> Option<LegMark> {
        let plan = self.plan()?;
        let active = plan.active?;
        if active.line == line {
            return Some(if active.is_direct {
                LegMark::Direct
            } else {
                LegMark::To
            });
        }
        let hides_points = plan
            .row(line.checked_add(1)?)
            .is_none_or(|row| !row.is_under_head);
        let begins = !active.is_direct && active.line.checked_sub(1) == Some(line);
        (begins && hides_points).then_some(LegMark::From)
    }

    fn leg_mark(&self, row: &PlanRow) -> Option<LegMark> {
        let place = row.place;
        let active = self.plan()?.active?;
        if active.place == place {
            return Some(if active.is_direct {
                LegMark::Direct
            } else {
                LegMark::To
            });
        }
        let begins = !active.is_direct && active.place.checked_sub(1) == Some(place);
        begins.then_some(LegMark::From)
    }

    fn plan_value(&self, column: PlanField, row: &PlanRow) -> PlanValue {
        match column {
            PlanField::DesiredTrack => {
                PlanValue::Angle(row.track.and_then(|track| self.angle(track)))
            }
            PlanField::Distance => PlanValue::Distance(row.distance),
            PlanField::Total => PlanValue::Distance(row.total),
        }
    }

    /// The `true_one` as the crew wants its angles counted (NSY-039). None while the variation
    /// is not known.
    pub(crate) fn angle(&self, true_one: Direction) -> Option<Angle> {
        self.angle_from(true_one, self.north_deg()?)
    }

    /// The same at a place where the compass has its north `variation_deg` to the east of the
    /// true one.
    pub(crate) fn angle_there(&self, true_one: Direction, variation_deg: f64) -> Option<Angle> {
        self.angle_from(true_one, self.north_with(Some(variation_deg))?)
    }

    fn angle_from(&self, true_one: Direction, north_deg: f64) -> Option<Angle> {
        Some(Angle {
            direction: turned(true_one, -north_deg)?,
            from: self.memory.settings.units.angle,
        })
    }

    /// The true direction of one that the crew has counted as it wants its angles.
    pub(crate) fn true_one(&self, shown: Direction) -> Option<Direction> {
        turned(shown, self.north_deg()?)
    }

    /// How far to the east of the true north the one lies from which the crew counts, degrees.
    pub(crate) fn north_deg(&self) -> Option<f64> {
        self.north_with(self.inputs.variation_deg)
    }

    fn north_with(&self, variation_deg: Option<f64>) -> Option<f64> {
        let units = &self.memory.settings.units;
        match units.angle {
            NavAngle::Magnetic => variation_deg,
            NavAngle::True => Some(0.0),
            NavAngle::User => Some(f64::from(units.variation)),
        }
    }
}

/// `direction` turned by `by_deg` to the right.
fn turned(direction: Direction, by_deg: f64) -> Option<Direction> {
    let turned = direction.get() + by_deg;
    let turned = match turned {
        _ if turned < 0.0 => turned + 360.0,
        _ if turned >= 360.0 => turned - 360.0,
        _ => turned,
    };
    Direction::new(turned).ok()
}
