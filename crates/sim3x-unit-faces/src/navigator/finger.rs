//! The fingers on the screen: a key is touched when the finger lifts where it came down, and a list
//! goes with a finger that moves over it (sec. 1.7.4).

use std::time::Duration;

use sim_glass::{Gesture, Point, TouchPhase, TouchTracker, pt};
use sim3x_navigator::{PageView, Screen, Touch};

use super::slider::Listed;
use super::{PLACE, map, touched};

/// The fingers on the screen of a navigator, for whoever shows it to a crew.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NavigatorFingers {
    tracker: TouchTracker,
    /// How far a finger has gone down the screen since the list last moved, pixels.
    dragged: f32,
}

impl NavigatorFingers {
    /// What the unit that shows `screen` is to do when finger `id` is at `at` in `phase`, a place
    /// on the screen in pixels: mostly nothing.
    pub fn touch(
        &mut self,
        screen: &Screen,
        id: u32,
        phase: TouchPhase,
        [x, y]: [f32; 2],
    ) -> Option<Touch> {
        // The unit does nothing for a finger that rests, so nobody asks how long it has been there.
        let gesture = self.tracker.touch(id, phase, pt(x, y), Duration::ZERO)?;
        match gesture {
            Gesture::Tap(at) => touched(screen, [at.x, at.y]),
            Gesture::Drag { start, at, by } => self.drag(screen, [start, at], by.y),
            Gesture::Down(_)
            | Gesture::DragEnd { .. }
            | Gesture::Release
            | Gesture::Hold(_)
            | Gesture::Pinch { .. } => {
                self.dragged = 0.0;
                None
            }
        }
    }

    /// The slider in the menu of the map stands where the finger is. A list moves by whole rows,
    /// once the finger has gone as far.
    fn drag(&mut self, screen: &Screen, ends: [Point; 2], down_px: f32) -> Option<Touch> {
        let Screen::Page(view) = screen else {
            return None;
        };
        let [start, at] = ends.map(|at| pt(at.x - PLACE.x, at.y - PLACE.y));
        if let PageView::Map(page) = &view.page
            && let Some(touch) = map::dragged(page, start, at)
        {
            return Some(touch);
        }
        let rows_for_a_pixel = Listed::on(view)?.rows_for_a_pixel(start)?;
        self.dragged += down_px;
        let rows = (self.dragged * rows_for_a_pixel).trunc();
        if rows == 0.0 {
            return None;
        }
        self.dragged -= rows / rows_for_a_pixel;
        Some(Touch::Drag(rows as i32))
    }
}
