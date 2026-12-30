//! What stands on the picture of a way (190-01004-03 Rev. P, sec. 4.2.2 and 4.3.9.1).

use crate::navigator::Navigator;
use crate::plan::{
    PREVIEW_IN_VIEW, PreviewMap, PreviewOf, PreviewPage, PreviewRow, PreviewTouch, PreviewWay,
};
use crate::text::Text;
use crate::view::{Right, ScrollKeys};

use super::course::CourseView;

/// The picture of the plan or of an airway (fig. 4-26 and 4-70).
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
}

/// A row of the list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewLine {
    /// The point, or what ends a leg that ends at none.
    pub row: PreviewRow,
    /// The heading or the course of such a leg (fig. 4-82).
    pub course: Option<CourseView>,
}

impl PreviewView {
    /// The title of that of the plan. That of an airway has its ends and its name.
    pub const TITLE: &str = "Flight Plan Preview";
    /// What stands over the points of an airway.
    pub const SEQUENCE: &str = "Sequence";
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
            Some(PreviewLine {
                row,
                course: row.course.map(|course| self.course_view(course)),
            })
        };
        PreviewView {
            of: page.of().unwrap_or(PreviewOf::Plan),
            lines: core::array::from_fn(line),
            scroll,
            map: shown.map(|preview| preview.map),
        }
    }

    /// The key at the right of it.
    pub(super) fn right_of_preview(&self, page: PreviewPage) -> Right {
        if matches!(page.way, PreviewWay::Airway(_)) {
            return Right::LoadAirway;
        }
        let [closer, farther] =
            [PreviewTouch::In, PreviewTouch::Out].map(|touch| self.preview_turns(touch));
        Right::Zoom { closer, farther }
    }
}
