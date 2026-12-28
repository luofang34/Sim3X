//! The display on its screen in the drawn cockpit, and whether the panel is needed in the window
//! beside it.
//!
//! An aircraft whose model has the display built in shows it there. The panel is then laid over
//! the window only while the crew cannot read that screen, as from outside, or when they ask
//! for it. A glance aside does not bring it, since it would cover what the pilot looks at.

use sim3x_panel::{GlassSize, Panel};
use simulate_app::{CockpitScreen, PanelFrame, ScreenPicture};

use crate::controls::MAIN_DISPLAY;

/// Where the panel is seen.
#[derive(Default)]
pub(super) struct Glass {
    /// The crew can read the screen in the cockpit, at the latest when they look ahead again.
    is_read: bool,
    /// The crew asked for the panel in the window all the same.
    is_called: bool,
    /// The aircraft has a screen for it that somebody can see.
    is_seen: bool,
    /// The panel lay over the window when it was last asked whether it went.
    was_in_window: bool,
    lit: Option<Lit>,
}

/// What the screen in the cockpit shows.
struct Lit {
    is_flown_by: bool,
    steps: u64,
    /// Another number for each picture.
    drawing: u64,
}

impl Glass {
    /// Whether the panel lies over the window.
    pub(super) const fn is_in_window(&self) -> bool {
        self.is_called || !self.is_read
    }

    /// Whether the panel no longer lies over the window since this was last asked.
    pub(super) const fn has_left_window(&mut self) -> bool {
        let was = self.was_in_window;
        self.was_in_window = self.is_in_window();
        was && !self.was_in_window
    }

    /// Whether the screen in the cockpit shows the display.
    pub(super) const fn is_lit(&self) -> bool {
        self.is_seen && self.lit.is_some()
    }

    /// Tells `panel` where it is seen in this `frame`. One that fills the window hides the
    /// cockpit with its screen.
    pub(super) fn look(&mut self, frame: &PanelFrame<'_>, panel: &mut Panel) {
        let places = frame.cockpit_screens();
        let place = places.iter().find(|place| place.name == MAIN_DISPLAY);
        self.is_read = place.is_some_and(|place| place.in_view || place.in_view_ahead);
        let hidden = self.is_in_window() && panel.size() == GlassSize::Whole;
        let place = place.filter(|_| !hidden);
        self.is_seen = place.is_some();
        panel.seen(self.is_in_window(), place.map(|place| place.size_px));
    }

    /// Notes that the panel was drawn, `steps` steps after its power came on.
    pub(super) fn drawn(&mut self, is_flown_by: bool, steps: u64) {
        let before = self.lit.as_ref().map_or(0, |lit| lit.drawing);
        self.lit = Some(Lit {
            is_flown_by,
            steps,
            drawing: before.wrapping_add(1),
        });
    }

    /// What `panel` has for the screen in the cockpit.
    pub(super) fn screen<'a>(&self, panel: &'a Panel) -> Option<CockpitScreen<'a>> {
        let lit = self.lit.as_ref().filter(|_| self.is_seen)?;
        Some(CockpitScreen {
            name: MAIN_DISPLAY,
            primary: lit.is_flown_by,
            steps: lit.steps,
            picture: ScreenPicture::Texture {
                texture: panel.screen().0.texture(),
                drawing: lit.drawing,
            },
        })
    }

    /// Takes the next of the sizes in the window. While the screen in the cockpit can be read,
    /// none is one of them.
    pub(super) fn next_size(&mut self, panel: &mut Panel) {
        if self.is_in_window() {
            self.is_called = panel.next_size() == GlassSize::Whole;
        } else {
            self.is_called = true;
        }
    }
}
