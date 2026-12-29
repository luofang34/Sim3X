//! What stands on the picture of a way (190-01004-03 Rev. P, sec. 4.2.2 and 4.3.9.1).

use crate::navigator::Navigator;
use crate::plan::{PREVIEW_IN_VIEW, PreviewMap, PreviewOf, PreviewPage, PreviewRow, PreviewTouch};
use crate::view::Right;

/// The picture of the plan or of an airway (fig. 4-26 and 4-70).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewView {
    /// What it shows.
    pub of: PreviewOf,
    /// The rows of the list in view.
    pub lines: [Option<PreviewRow>; PREVIEW_IN_VIEW],
    /// The map beside it, once that is known.
    pub map: Option<PreviewMap>,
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
        let first = page.scroll.first(self.preview_count(), PREVIEW_IN_VIEW);
        let line = |line: usize| {
            let nth = first.checked_add(line)?.checked_sub(shown?.from)?;
            shown?.rows.get(nth).copied().flatten()
        };
        PreviewView {
            of: page.of().unwrap_or(PreviewOf::Plan),
            lines: core::array::from_fn(line),
            map: shown.map(|preview| preview.map),
        }
    }

    /// The key at the right of it.
    pub(super) fn right_of_preview(&self, page: PreviewPage) -> Right {
        if page.airway.is_some() {
            return Right::LoadAirway;
        }
        let [closer, farther] =
            [PreviewTouch::In, PreviewTouch::Out].map(|touch| self.preview_turns(touch));
        Right::Zoom { closer, farther }
    }
}
