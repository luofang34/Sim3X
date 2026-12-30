//! The fingers on the screen: a key is touched when the finger lifts where it came down, and a list
//! goes with a finger that moves over it (sec. 1.7.4).

use std::time::Duration;

use sim_glass::{Gesture, Point, TouchPhase, TouchTracker, pt};
use sim3x_navigator::{EditTouch, MapView, PageView, Screen, Touch};

use super::slider::Listed;
use super::{PLACE, map, touched};

/// The fingers on the screen of a navigator, for whoever shows it to a crew.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NavigatorFingers {
    tracker: TouchTracker,
    /// How far a finger has gone down the screen since the list last moved, pixels.
    dragged: f32,
    /// The finger came down on the map. It keeps hold of it, also when a key comes to lie there.
    has_map: bool,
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
            Gesture::Drag { start, at, by } => self.drag(screen, [start, at], by),
            Gesture::Down(at) => {
                self.dragged = 0.0;
                let at = in_unit(at);
                let page = map_on(screen).filter(|page| map::is_free(page, at));
                self.has_map = page.is_some();
                map::held(page?, at)
            }
            Gesture::DragEnd { .. } => self.lifted(screen, EditTouch::Drop),
            Gesture::Release | Gesture::Hold(_) | Gesture::Pinch { .. } => {
                self.lifted(screen, EditTouch::LetGo)
            }
        }
    }

    /// The finger goes away. What it held of the plan on the map is dropped there, or stays.
    fn lifted(&mut self, screen: &Screen, how: EditTouch) -> Option<Touch> {
        self.dragged = 0.0;
        map::lifted(map_on(screen).filter(|_| self.has_map)?, how)
    }

    /// The map goes with the finger, and the slider in its menu stands where the finger is. A list
    /// moves by whole rows, once the finger has gone as far.
    fn drag(&mut self, screen: &Screen, ends: [Point; 2], by: Point) -> Option<Touch> {
        let Screen::Page(view) = screen else {
            return None;
        };
        let [start, at] = ends.map(in_unit);
        if let PageView::Map(page) = &view.page {
            let touch = if self.has_map {
                map::moved(page, at, by)
            } else {
                map::slid(page, start, at)
            };
            if touch.is_some() {
                return touch;
            }
        }
        let rows_for_a_pixel = Listed::on(view)?.rows_for_a_pixel(start)?;
        self.dragged += by.y;
        let rows = (self.dragged * rows_for_a_pixel).trunc();
        if rows == 0.0 {
            return None;
        }
        self.dragged -= rows / rows_for_a_pixel;
        Some(Touch::Drag(rows as i32))
    }
}

/// The page with the map, or one that belongs to it.
fn map_on(screen: &Screen) -> Option<&MapView> {
    match screen {
        Screen::Page(view) => match &view.page {
            PageView::Map(page) => Some(page),
            _ => None,
        },
        _ => None,
    }
}

/// A place on the screen in the room of the unit.
fn in_unit(at: Point) -> Point {
    pt(at.x - PLACE.x, at.y - PLACE.y)
}
