//! What stands where the display cannot draw what it should.
//!
//! An old picture looks like a working instrument. A red cross does not, so nothing that
//! failed to be drawn is ever left standing as it last was.

use sim_glass::{Canvas, GlassError, LayerId, Lost, Rect, Theme, UnitFrame};
use sim3x_avionics::Suite;

use super::DisplayUnit;
use super::painter::{Painter, SCREEN};

/// Crosses out all of `pane`.
pub(super) fn cross(c: &mut Canvas<'_>, pane: Rect) {
    c.layer(LayerId::Failure);
    c.fill(pane, Theme::BLACK);
    c.crossed(pane, Lost::INSTRUMENT);
}

impl DisplayUnit {
    /// The whole screen crossed out, for when a frame of [`draw`](Self::draw) could not be
    /// shown. Until the next one that can, the keys still work and nothing else does.
    ///
    /// # Errors
    ///
    /// When even that is refused.
    pub fn out_of_order(&mut self) -> Result<UnitFrame, GlassError> {
        self.blind = true;
        self.hits.clear();
        self.projection = None;
        let mut p = Painter::new(&mut self.buffers, None);
        p.scene(|ui| cross(ui.canvas, SCREEN))?;
        Ok(p.frame)
    }

    /// Whether the last picture has all that one flies by: the attitude, the airspeed and the
    /// altitude, as `suite` knows them. A host can hide instruments of its own then.
    #[must_use]
    pub fn is_flown_by(&self, suite: &Suite) -> bool {
        let is_drawn = !self.blind && self.refused.is_none() && !self.state.starting;
        let sensed = &suite.sensed;
        is_drawn
            && suite.status.display.is_on()
            && sensed.attitude.is_some()
            && sensed.air.is_some()
    }

    /// Why a part of the last picture is crossed out.
    #[must_use]
    pub const fn refused(&self) -> Option<GlassError> {
        self.refused
    }
}
