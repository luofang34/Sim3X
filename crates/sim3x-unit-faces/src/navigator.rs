//! The screen of the navigator, after the figures of 190-01004-03 Rev. P: sec. 1.7 for the parts
//! of the screen, sec. 1.6 and 2 for the pages of the start and of the radios, sec. 4 for those of the
//! flight plan, sec. 5 for that of a direct course, sec. 8 for that with the map, sec. 1.11 for that with the guidance, sec. 14 for
//! those of the utilities, sec. 16 for those of the system.
//!
//! The unit lays its screen out in a room of its own, which stands in the middle of the screen of
//! the aircraft; the few pixels that are left above and below it stay dark. Where the figures have
//! a small picture on a key, the key has its words alone.
//!
//! What can be touched stands in one table, [`keys::Key`]: the picture and the finger go by it.

mod air;
mod airspace;
mod airway;
mod catalog;
mod checklists;
mod column;
mod columns;
mod descent;
mod direct;
mod entered;
mod entries;
mod finger;
mod fuel_plan;
mod guidance;
mod hazards;
mod hold;
mod info;
mod keys;
mod logs;
mod map;
pub(crate) mod measured;
mod nearest;
mod pads;
mod page;
mod parallel;
mod plan;
mod planning;
mod prediction;
mod preview;
mod procedures;
mod reminders;
mod settings;
mod signs;
mod sky;
mod slider;
mod sought;
mod start;
mod trip_plan;
mod user;
mod utilities;
mod writing;

use sim_glass::{Canvas, Rect, pt};
use sim3x_navigator::{PageView, Screen, Touch, View};

pub use finger::NavigatorFingers;
pub use map::{Chosen, Nearby, OnMap};
pub(crate) use map::{chart, ground};

use keys::Key;
#[cfg(test)]
pub(crate) use map::{ACTIVE, MAP};
#[cfg(test)]
pub(crate) use preview::{AIRWAY, PLAN};
#[cfg(test)]
pub(crate) use signs::room;

/// Its size, pixels.
pub const SCREEN: [u32; 2] = [600, 287];

/// Where the unit's own room lies in it.
pub(crate) const PLACE: Rect = Rect::new(0.0, 10.5, 600.0, 266.0);

/// What a finger does at `at`, a place on the screen in pixels: nothing beside the keys, and
/// nothing on one that does nothing now.
pub(crate) fn touched(screen: &Screen, [x, y]: [f32; 2]) -> Option<Touch> {
    let at = pt(x - PLACE.x, y - PLACE.y);
    match screen {
        Screen::Start(_) => {
            let whole = Rect::new(0.0, 0.0, PLACE.w, PLACE.h);
            whole.contains(at).then_some(Touch::Anywhere)
        }
        Screen::Cleaning => None,
        Screen::Page(view) => {
            // A later key lies on top of an earlier one.
            let window = view.window.iter().flat_map(procedures::of_window);
            let keys: Vec<Key> = keys(view).into_iter().chain(window).collect();
            let mut keys = keys.into_iter().rev();
            match (keys.find(|key| key.rect.contains(at)), &view.page) {
                (Some(key), _) => key.touch,
                (None, PageView::Map(page)) if view.window.is_none() => map::touched(page, at),
                _ => None,
            }
        }
    }
}

/// Draws the screen of a unit that is on.
pub(crate) fn draw(canvas: &mut Canvas<'_>, screen: &Screen) {
    match screen {
        Screen::Start(picture) => start::picture(canvas, picture),
        Screen::Cleaning => start::cleaning(canvas),
        Screen::Page(view) => {
            page::draw(canvas, view);
            column::draw(canvas, view);
            for key in keys(view) {
                key.draw(canvas);
            }
            page::over(canvas, view);
            if let Some(window) = &view.window {
                procedures::window(canvas, window);
            }
        }
    }
}

/// Every key on the screen but those of a window over the page, under which the others wait. That
/// the radio goes on all the same is assumed.
fn keys(view: &View) -> Vec<Key> {
    let mut keys = column::keys(view);
    keys.extend(page::keys(view));
    if view.window.is_none() {
        return keys;
    }
    let waiting = keys.into_iter().map(|key| {
        let is_radio = key.touch == Some(Touch::ActiveWindow);
        key.working(is_radio)
    });
    waiting.collect()
}
