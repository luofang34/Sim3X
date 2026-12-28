//! What all the pictures are drawn with.

use sim_glass::{
    Canvas, CanvasBuffers, FaceId, Faces, GlassError, Keep, Rect, Rgba8, SceneSlot, Sheet, Text,
    UnitFrame,
};
use sim3x_second_radio::{SecondRadio, StartPicture, View};
use sim3x_transponder::{Screen, Transponder};

use crate::{second_radio, transponder};

/// The painter of the units' screens, with the memory it draws in.
#[derive(Debug, Clone)]
pub struct UnitFaces {
    buffers: CanvasBuffers,
}

impl UnitFaces {
    /// A painter that letters in `faces`.
    #[must_use]
    pub fn new(faces: Faces) -> Self {
        Self {
            buffers: CanvasBuffers::new(faces),
        }
    }

    /// What stands on the screen of `radio` now: nothing while it is dark.
    ///
    /// # Errors
    ///
    /// Returns why the picture could not be drawn in full; then there is none.
    pub fn of_second_radio(
        &mut self,
        radio: &SecondRadio,
    ) -> Result<Option<UnitFrame>, GlassError> {
        if let Some(view) = radio.view() {
            return self.second_radio(&view).map(Some);
        }
        let start = radio.start_picture();
        start.map(|it| self.second_radio_starts(it)).transpose()
    }

    /// What stands on the screen of `transponder` now: nothing while it is dark.
    ///
    /// # Errors
    ///
    /// Returns why the picture could not be drawn in full; then there is none.
    pub fn of_transponder(
        &mut self,
        transponder: &Transponder,
    ) -> Result<Option<UnitFrame>, GlassError> {
        let screen = transponder.screen();
        screen.map(|it| self.transponder(&it)).transpose()
    }

    /// The screen of the second radio while it works.
    ///
    /// # Errors
    ///
    /// Returns why the picture could not be drawn in full; then there is none.
    pub fn second_radio(&mut self, view: &View) -> Result<UnitFrame, GlassError> {
        self.frame(second_radio::SCREEN, second_radio::PLACE, |canvas| {
            second_radio::draw(canvas, view);
        })
    }

    /// The screen of the second radio while it starts.
    ///
    /// # Errors
    ///
    /// Returns why the picture could not be drawn in full; then there is none.
    pub fn second_radio_starts(&mut self, _picture: StartPicture) -> Result<UnitFrame, GlassError> {
        self.frame(second_radio::SCREEN, second_radio::PLACE, |canvas| {
            second_radio::start(canvas);
        })
    }

    /// The screen of the transponder.
    ///
    /// # Errors
    ///
    /// Returns why the picture could not be drawn in full; then there is none.
    pub fn transponder(&mut self, screen: &Screen) -> Result<UnitFrame, GlassError> {
        self.frame(transponder::SCREEN, whole(transponder::SCREEN), |canvas| {
            transponder::draw(canvas, screen);
        })
    }

    /// A frame of `size` pixels with one scene at `place`.
    fn frame(
        &mut self,
        size: [u32; 2],
        place: Rect,
        draw: impl FnOnce(&mut Canvas<'_>),
    ) -> Result<UnitFrame, GlassError> {
        let scene = SceneSlot {
            rect: place,
            scene: self.buffers.scene(draw)?,
            keep: Keep::Always,
        };
        let sheet = Sheet {
            maps: Vec::new(),
            scenes: vec![scene],
        };
        Ok(UnitFrame {
            size,
            brightness: 1.0,
            sheets: [sheet, Sheet::default()],
        })
    }
}

/// The whole of a screen of `size` pixels.
pub(crate) const fn whole([width, height]: [u32; 2]) -> Rect {
    Rect::new(0.0, 0.0, width as f32, height as f32)
}

/// Labels and values.
pub(crate) const fn bold(size: f32, colour: Rgba8) -> Text {
    Text::new(FaceId::Bold, size, colour)
}
