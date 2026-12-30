//! Lists that are longer than their window.

use sim3x_lines::Refused;

/// Where a list stands in its window (NUN-021).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Scroll {
    top: usize,
}

/// How far a list is moved: what its two keys and its slider go by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollKeys {
    /// The first of its rows in view.
    pub first: usize,
    /// How many are in view at once.
    pub in_view: usize,
    /// How many there are.
    pub rows: usize,
}

impl ScrollKeys {
    /// 'Up' leads somewhere. A key that leads nowhere is greyed (NUN-022).
    pub const fn up(&self) -> bool {
        self.first > 0
    }

    /// 'Down' leads somewhere.
    pub const fn down(&self) -> bool {
        self.first.saturating_add(self.in_view) < self.rows
    }
}

impl Scroll {
    /// A list whose row `top` is the first in view, as far as the list is long enough.
    pub(crate) const fn at(top: usize) -> Self {
        Self { top }
    }

    /// A list as it opens: the row that is `chosen` is in the middle of the three in view, as far as
    /// the list goes (fig. 1-25, 4-55, 14-19 and 15-22).
    pub(crate) fn round(chosen: Option<usize>) -> Self {
        Self::at(chosen.map_or(0, |chosen| chosen.saturating_sub(1)))
    }

    /// The first row in view, of `rows` through a window for `in_view` of them. The list may
    /// have become shorter since it was moved.
    pub(crate) fn first(self, rows: usize, in_view: usize) -> usize {
        self.top.min(rows.saturating_sub(in_view))
    }

    pub(crate) fn keys(self, rows: usize, in_view: usize) -> ScrollKeys {
        ScrollKeys {
            first: self.first(rows, in_view),
            in_view,
            rows,
        }
    }

    /// 'Up' or 'Down': one row, as the figure of the Home page has it; for the other lists
    /// that is assumed.
    pub(crate) fn step(&mut self, by: i32, rows: usize, in_view: usize) -> Result<(), Refused> {
        let before = self.first(rows, in_view);
        self.drag(by, rows, in_view);
        if self.top == before {
            Err(Refused::KeyInhibited)
        } else {
            Ok(())
        }
    }

    /// The list is dragged; it stops at its ends.
    pub(crate) fn drag(&mut self, by: i32, rows: usize, in_view: usize) {
        let first = self.first(rows, in_view);
        let far = by.unsigned_abs() as usize;
        self.top = if by < 0 {
            first.saturating_sub(far)
        } else {
            first.saturating_add(far)
        };
        self.top = self.first(rows, in_view);
    }
}
