//! Lists that are longer than their window.

use sim3x_lines::Refused;

/// Where a list stands in its window (NUN-021).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Scroll {
    top: usize,
}

/// The two keys that move a list. One that leads nowhere is greyed (NUN-022).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollKeys {
    /// 'Up' leads somewhere.
    pub up: bool,
    /// 'Down' leads somewhere.
    pub down: bool,
}

impl Scroll {
    /// A list whose row `top` is the first in view, as far as the list is long enough.
    pub(crate) const fn at(top: usize) -> Self {
        Self { top }
    }

    /// The first row in view, of `rows` through a window for `in_view` of them. The list may
    /// have become shorter since it was moved.
    pub(crate) fn first(self, rows: usize, in_view: usize) -> usize {
        self.top.min(rows.saturating_sub(in_view))
    }

    pub(crate) fn keys(self, rows: usize, in_view: usize) -> ScrollKeys {
        let first = self.first(rows, in_view);
        ScrollKeys {
            up: first > 0,
            down: first + in_view < rows,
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
