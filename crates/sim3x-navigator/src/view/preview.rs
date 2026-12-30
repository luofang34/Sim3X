//! What stands on the picture of a way (190-01004-03 Rev. P, sec. 4.2.2 and 4.3.9.1).

use crate::map::Zoom;
use crate::navigator::Navigator;
use crate::plan::{
    PREVIEW_IN_VIEW, PreviewMap, PreviewOf, PreviewPage, PreviewRow, PreviewWay, RowKind,
};
use crate::procedures::{LoadedProcedure, ProcedureKind, Selection};
use crate::text::Text;
use crate::view::{Right, ScrollKeys};

use super::course::CourseView;
use super::procedures::SelectionView;

/// The picture of a plan, of an airway, of a procedure (fig. 4-26, 4-70 and 6-20) or of a hold.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewView {
    /// What it shows.
    pub of: PreviewOf,
    /// The rows of the list in view.
    pub lines: [Option<PreviewLine>; PREVIEW_IN_VIEW],
    /// How far that list is moved, which only a finger does.
    pub scroll: ScrollKeys,
    /// The map beside it, once that is known.
    pub map: Option<PreviewMap>,
    /// The procedure, if it shows one.
    pub procedure: Option<SelectionView>,
}

/// A row of the list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewLine {
    /// The point, or what ends a leg that ends at none.
    pub row: PreviewRow,
    /// The heading or the course of such a leg (fig. 4-82).
    pub course: Option<CourseView>,
    /// The procedure that the row stands for.
    pub procedure: Option<LoadedProcedure>,
}

impl PreviewView {
    /// The title of that of the plan. That of an airway has its ends and its name, that of a
    /// procedure all that was chosen, and that of a hold is that of its page.
    pub const TITLE: &str = "Flight Plan Preview";
    /// What stands over the points of an airway, of a procedure and of a hold.
    pub const SEQUENCE: &str = "Sequence";
    /// The row of a hold there (fig. 6-20).
    pub const HOLD: &str = "Hold";
    /// That of an arc round a station (fig. 6-6).
    pub const ARC: &str = "DME Arc";
}

impl Navigator {
    pub(super) fn preview_view(&self, page: PreviewPage) -> PreviewView {
        let shown = self.previewed();
        let in_view = page.rows_in_view();
        let scroll = page.scroll.keys(self.preview_count(), in_view);
        let line = |line: usize| {
            let line = Some(line).filter(|line| *line < in_view)?;
            let nth = scroll.first.checked_add(line)?.checked_sub(shown?.from)?;
            let mut row = shown?.rows.get(nth).copied().flatten()?;
            if row.course.is_some_and(|course| course.is_all) {
                row.ident = Text::EMPTY;
            }
            let mut procedures = ProcedureKind::ALL.into_iter().zip(shown?.procedures);
            let is_it = |(kind, _): &(ProcedureKind, _)| row.kind == RowKind::Procedure(*kind);
            Some(PreviewLine {
                row,
                course: row.course.map(|course| self.course_view(course)),
                procedure: procedures.find(is_it).and_then(|(_, loaded)| loaded),
            })
        };
        PreviewView {
            of: page.of().unwrap_or(PreviewOf::Plan),
            lines: core::array::from_fn(line),
            scroll,
            map: shown.map(|preview| preview.map),
            procedure: match page.way {
                PreviewWay::Procedure(selection) => Some(self.selection_view(&selection)),
                _ => None,
            },
        }
    }

    /// The key at the right of it.
    pub(super) fn right_of_preview(&self, page: PreviewPage) -> Right {
        match page.way {
            PreviewWay::Plan | PreviewWay::Stored(_) | PreviewWay::Waypoint(_) => {}
            PreviewWay::Airway(_) => return Right::LoadAirway,
            PreviewWay::Hold(..) => return Right::LoadHold(true),
            PreviewWay::Procedure(Selection { kind, .. }) => {
                return Right::LoadProcedure(kind, self.key_of_preview(kind));
            }
        }
        let [closer, farther] = [Zoom::In, Zoom::Out].map(|touch| self.preview_turns(touch));
        Right::Zoom { closer, farther }
    }
}
