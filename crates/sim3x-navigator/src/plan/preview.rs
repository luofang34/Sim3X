//! The picture of a way before it is flown (sec. 4.2.2 and 4.3.9.1).

use sim3x_lines::{Direction, Refused};

use crate::navigator::Navigator;
use crate::pages::Page;
use crate::procedures::{ApproachFix, LoadedProcedure, ProcedureKind, ProcedureWay, Selection};
use crate::scroll::Scroll;

use super::{
    AirwayName, AirwayPage, Hold, HoldAt, LegCourse, PlanPage, PointName, RowKind, Waypoint,
};

/// Rows of the list beside the map that the unit is told at once.
pub const PREVIEW_ROWS: usize = 16;
/// Points on the map that it is told.
pub const PREVIEW_MARKS: usize = 32;
/// Corners of the lines on the map that it is told.
pub const PREVIEW_CORNERS: usize = 128;

/// Rows in view beside the map at most.
pub(crate) const PREVIEW_IN_VIEW: usize = 8;

/// The lengths that the scale of a map has: in nautical miles, and as they are written
/// (table 8-2).
const RANGES: [(f64, &str); 25] = [
    (250.0 / FEET, "250 FT"),
    (400.0 / FEET, "400 FT"),
    (500.0 / FEET, "500 FT"),
    (750.0 / FEET, "750 FT"),
    (1_000.0 / FEET, "1000 FT"),
    (1_500.0 / FEET, "1500 FT"),
    (2_500.0 / FEET, "2500 FT"),
    (0.5, "0.5 NM"),
    (0.75, "0.75 NM"),
    (1.0, "1 NM"),
    (1.5, "1.5 NM"),
    (2.5, "2.5 NM"),
    (4.0, "4 NM"),
    (5.0, "5 NM"),
    (7.5, "7.5 NM"),
    (10.0, "10 NM"),
    (15.0, "15 NM"),
    (25.0, "25 NM"),
    (40.0, "40 NM"),
    (50.0, "50 NM"),
    (75.0, "75 NM"),
    (100.0, "100 NM"),
    (150.0, "150 NM"),
    (250.0, "250 NM"),
    (400.0, "400 NM"),
];
/// In a nautical mile.
const FEET: f64 = 6_076.115_5;

/// What is shown so.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PreviewOf {
    /// The plan.
    Plan,
    /// The plan of the catalogue with this number (sec. 4.3.9.2).
    Stored(u32),
    /// An airway between two of its points.
    Airway {
        /// It.
        airway: AirwayName,
        /// Where it is joined.
        entry: Waypoint,
        /// Where it is left.
        exit: PointName,
    },
    /// A procedure of an airport (sec. 6.2 to 6.4).
    Procedure(ProcedureWay),
    /// A hold that the crew makes at a waypoint (sec. 4.2.3.1 and 5.8).
    Hold(HoldAt, Hold),
}

/// How long the scale of a map is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MapRange(usize);

/// What the unit has to be told for such a page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewAsked {
    /// What it shows.
    pub of: PreviewOf,
    /// How long its scale is. None: as short as it can be with all of the way on the map.
    pub range: Option<MapRange>,
    /// The first row of the list that it wants.
    pub from: usize,
}

/// The answer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Preview {
    /// What it shows.
    pub of: PreviewOf,
    /// How many rows the whole list has.
    pub count: usize,
    /// The place in the list of the first of the rows.
    pub from: usize,
    /// The points of the way in their order. Before those of a procedure in a plan stands a row
    /// for it (fig. 4-82).
    pub rows: [Option<PreviewRow>; PREVIEW_ROWS],
    /// The procedures that have such rows, in the order of [`ProcedureKind::ALL`].
    pub procedures: [Option<LoadedProcedure>; ProcedureKind::ALL.len()],
    /// The map beside them.
    pub map: PreviewMap,
}

/// A point of the way, or the procedure to which those behind it belong.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewRow {
    /// What it is called.
    pub ident: PointName,
    /// What it is.
    pub kind: RowKind,
    /// What it is for, if it is one of the points of an approach that are for something.
    pub fix: Option<ApproachFix>,
    /// What is flown on a leg that ends at no point.
    pub course: Option<LegCourse>,
    /// An arc round a station leads there.
    pub is_arc: bool,
    /// The aircraft flies there now.
    pub is_active: bool,
}

/// A map with true north at its top. A place on it is so many lengths of its scale to the east
/// and to the north of its middle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewMap {
    /// How long its scale is.
    pub range: MapRange,
    /// The points on it, the most important first.
    pub marks: [Option<PreviewMark>; PREVIEW_MARKS],
    /// The corners of the lines in their order.
    pub corners: [Option<PreviewCorner>; PREVIEW_CORNERS],
    /// The aircraft, and the true track it makes.
    pub aircraft: Option<([f32; 2], Option<Direction>)>,
}

/// A point on the map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewMark {
    /// Where it is.
    pub at: [f32; 2],
    /// It.
    pub point: PreviewRow,
    /// It is on another way to the approach than the one that is shown.
    pub is_aside: bool,
}

/// A corner of a line on the map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewCorner {
    /// Where it is.
    pub at: [f32; 2],
    /// Nothing leads there from the corner before.
    pub begins: bool,
    /// The leg that is flown leads there.
    pub is_active: bool,
    /// It is on another way to the approach than the one that is shown (fig. 6-20).
    pub is_aside: bool,
}

/// The page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PreviewPage {
    /// The way on it.
    pub(crate) way: PreviewWay,
    pub(crate) range: Option<MapRange>,
    pub(crate) scroll: Scroll,
}

/// The way that the page shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum PreviewWay {
    /// The plan.
    Plan,
    /// The plan of the catalogue with this number.
    Stored(u32),
    /// An airway.
    Airway(AirwayPage),
    /// A procedure.
    Procedure(Selection),
    /// A hold.
    Hold(HoldAt, Hold),
}

/// A touch of a key at its right (fig. 4-70).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewTouch {
    /// 'In'.
    In,
    /// 'Out'.
    Out,
}

impl PreviewOf {
    /// How many lengths of its scale the map is wide and high (fig. 4-26 and 4-70).
    pub const fn window(self) -> [f32; 2] {
        match self {
            Self::Plan | Self::Stored(_) => [5.0, 4.8],
            Self::Airway { .. } | Self::Procedure(_) | Self::Hold(..) => [6.0, 4.8],
        }
    }

    /// Rows in view beside it (fig. 4-26, 4-82 and 6-20).
    pub const fn rows_in_view(self) -> usize {
        match self {
            Self::Plan | Self::Stored(_) => 7,
            Self::Airway { .. } | Self::Procedure(_) | Self::Hold(..) => PREVIEW_IN_VIEW,
        }
    }
}

impl MapRange {
    /// Each, the shortest first.
    pub fn all() -> impl Iterator<Item = Self> {
        (0..RANGES.len()).map(Self)
    }

    /// The shortest that is as long as `miles`, or the longest there is.
    pub fn of_at_least(miles: f64) -> Self {
        let mut all = Self::all();
        let is_enough = |range: &Self| range.nautical_miles() >= miles;
        all.find(is_enough).unwrap_or(Self(RANGES.len() - 1))
    }

    /// Its length.
    pub fn nautical_miles(self) -> f64 {
        RANGES.get(self.0).map_or(1.0, |range| range.0)
    }

    /// How it is written at the scale.
    pub fn as_str(self) -> &'static str {
        RANGES.get(self.0).map_or("", |range| range.1)
    }

    fn turned(self, touch: PreviewTouch) -> Option<Self> {
        let next = match touch {
            PreviewTouch::In => self.0.checked_sub(1)?,
            PreviewTouch::Out => self.0.checked_add(1)?,
        };
        RANGES.get(next).map(|_| Self(next))
    }
}

impl PreviewPage {
    pub(crate) const fn new(way: PreviewWay) -> Self {
        Self {
            way,
            range: None,
            scroll: Scroll::at(0),
        }
    }

    pub(crate) fn rows_in_view(&self) -> usize {
        self.of().unwrap_or(PreviewOf::Plan).rows_in_view()
    }

    pub(crate) fn of(&self) -> Option<PreviewOf> {
        let page = match self.way {
            PreviewWay::Plan => return Some(PreviewOf::Plan),
            PreviewWay::Stored(number) => return Some(PreviewOf::Stored(number)),
            PreviewWay::Procedure(selection) => return selection.way().map(PreviewOf::Procedure),
            PreviewWay::Hold(at, hold) => return Some(PreviewOf::Hold(at, hold)),
            PreviewWay::Airway(page) => page,
        };
        Some(PreviewOf::Airway {
            airway: page.airway?,
            entry: page.entry,
            exit: page.exit?,
        })
    }
}

impl Navigator {
    /// What the unit has to be told for the picture that it shows.
    pub fn preview(&self) -> Option<PreviewAsked> {
        const BEFORE: usize = (PREVIEW_ROWS - PREVIEW_IN_VIEW) / 2;
        let Page::Plan(PlanPage::Preview(page)) = self.session.pages.shown else {
            return None;
        };
        let first = page.scroll.first(self.preview_count(), page.rows_in_view());
        Some(PreviewAsked {
            of: page.of()?,
            range: page.range,
            from: first.saturating_sub(BEFORE),
        })
    }

    /// The answer to that.
    pub(crate) fn previewed(&self) -> Option<&Preview> {
        let Page::Plan(PlanPage::Preview(page)) = self.session.pages.shown else {
            return None;
        };
        let answer = self.inputs.preview.as_ref();
        answer.filter(|answer| Some(answer.of) == page.of())
    }

    /// How many rows its list has.
    pub(crate) fn preview_count(&self) -> usize {
        self.previewed().map_or(0, |preview| preview.count)
    }

    /// Opens the picture of a way.
    pub(crate) fn open_preview(&mut self, way: PreviewWay) {
        self.open(PlanPage::Preview(PreviewPage::new(way)));
    }

    /// Whether the key for `touch` does something.
    pub(crate) fn preview_turns(&self, touch: PreviewTouch) -> bool {
        self.preview_range(touch).is_some()
    }

    fn preview_range(&self, touch: PreviewTouch) -> Option<MapRange> {
        self.previewed()?.map.range.turned(touch)
    }

    pub(super) fn touch_preview(
        &mut self,
        page: PreviewPage,
        touch: PreviewTouch,
    ) -> Result<(), Refused> {
        // Fig. 4-26 and 6-6 have another key there.
        let is_there = matches!(page.way, PreviewWay::Plan | PreviewWay::Stored(_));
        let range = self.preview_range(touch).filter(|_| is_there);
        let range = Some(range.ok_or(Refused::KeyInhibited)?);
        let page = PreviewPage { range, ..page };
        self.session.pages.shown = Page::Plan(PlanPage::Preview(page));
        Ok(())
    }
}
