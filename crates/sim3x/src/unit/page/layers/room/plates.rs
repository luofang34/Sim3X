//! Plates on the screen, found by where they are: a map can have ten thousand masts, and
//! every word on it asks which of them it would cover.

use sim_glass::{Point, Rect};

use super::overlap;

/// The side of a cell, pixels.
const CELL_PX: f32 = 32.0;
/// Cells across the screen and down it. What stands farther out is in the outermost.
const COLUMNS: usize = 40;
const ROWS: usize = 24;

/// Plates, each in every cell it reaches into.
#[derive(Debug, Clone, Default)]
pub(crate) struct Plates {
    cells: Vec<Vec<Rect>>,
}

/// The first and the last cell of a row of `count` that `from..to` reaches into.
fn cells(from: f32, to: f32, count: usize) -> std::ops::RangeInclusive<usize> {
    // A place before the first cell becomes the first.
    let cell = |at: f32| ((at / CELL_PX) as usize).min(count - 1);
    cell(from)..=cell(to)
}

fn reached(plate: &Rect) -> impl Iterator<Item = usize> + use<> {
    let columns = cells(plate.x, plate.right(), COLUMNS);
    let rows = cells(plate.y, plate.bottom(), ROWS);
    rows.flat_map(move |row| columns.clone().map(move |column| row * COLUMNS + column))
}

impl Plates {
    /// Adds a plate.
    pub(crate) fn push(&mut self, plate: Rect) {
        self.cells.resize(COLUMNS * ROWS, Vec::new());
        for cell in reached(&plate) {
            if let Some(cell) = self.cells.get_mut(cell) {
                cell.push(plate);
            }
        }
    }

    /// The plates that share anything with `plate`. One that reaches into several cells may
    /// come more than once.
    fn beneath(&self, plate: Rect) -> impl Iterator<Item = &Rect> {
        let cells = reached(&plate).filter_map(|cell| self.cells.get(cell));
        cells.flatten().filter(move |other| overlap(other, &plate))
    }

    /// Whether nothing stands where `plate` would.
    pub(crate) fn leave_free(&self, plate: Rect) -> bool {
        self.beneath(plate).next().is_none()
    }

    /// Whether nothing stands where `plate` would but what stands at `symbol` too, whose own
    /// lettering `plate` is.
    pub(super) fn leave_free_beside(&self, symbol: Point, plate: Rect) -> bool {
        self.beneath(plate).all(|other| other.contains(symbol))
    }
}

impl Extend<Rect> for Plates {
    fn extend<I: IntoIterator<Item = Rect>>(&mut self, plates: I) {
        for plate in plates {
            self.push(plate);
        }
    }
}

impl FromIterator<Rect> for Plates {
    fn from_iter<I: IntoIterator<Item = Rect>>(plates: I) -> Self {
        let mut all = Self::default();
        all.extend(plates);
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plate_is_found_wherever_it_is_covered() {
        let at = |x: f32, y: f32| Rect::new(x, y, 50.0, 9.0);
        let some = [at(-40.0, 20.0), at(630.0, 380.0), at(1_270.0, 760.0)];
        let plates: Plates = some.into_iter().collect();
        for plate in some {
            assert_eq!(plates.beneath(plate).next(), Some(&plate));
            let corner = Rect::new(plate.right() - 1.0, plate.bottom() - 1.0, 9.0, 9.0);
            assert!(!plates.leave_free(corner));
            let beside = Rect::new(plate.right() + 1.0, plate.y, 9.0, 9.0);
            assert!(plates.leave_free(beside));
        }
        assert!(Plates::default().leave_free(at(0.0, 0.0)));
    }
}
