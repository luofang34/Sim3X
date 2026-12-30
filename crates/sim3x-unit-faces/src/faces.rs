//! What all the pictures are drawn with.

use sim_glass::{
    Canvas, CanvasBuffers, FaceId, Faces, GlassError, Keep, Rect, Rgba8, SceneSlot, Sheet, Text,
    UnitFrame,
};
use sim3x_navigator::{Navigator, Screen as NavigatorScreen};
use sim3x_second_radio::{SecondRadio, StartPicture, View};
use sim3x_standby::{StandbyDisplay, View as StandbyView};
use sim3x_transponder::{Screen, Transponder};

use crate::{OnMap, navigator, second_radio, standby, transponder};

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

    /// What stands on the screen of `radio` now, as light as the unit makes it: nothing while it
    /// is dark. Where nobody tells the unit how light the cockpit is, it has its full light.
    ///
    /// # Errors
    ///
    /// Returns why the picture could not be drawn in full; then there is none.
    pub fn of_second_radio(
        &mut self,
        radio: &SecondRadio,
    ) -> Result<Option<UnitFrame>, GlassError> {
        if let Some(view) = radio.view() {
            let frame = self.second_radio(&view)?;
            return Ok(Some(lit(frame, radio.light())));
        }
        let start = radio.start_picture();
        let frame = start.map(|it| self.second_radio_starts(it)).transpose()?;
        Ok(frame.map(|frame| lit(frame, radio.light())))
    }

    /// What stands on the screen of `transponder` now, as light as the unit makes it: nothing while
    /// it is dark. Where nobody tells the unit how light the cockpit is, it has its full light.
    ///
    /// # Errors
    ///
    /// Returns why the picture could not be drawn in full; then there is none.
    pub fn of_transponder(
        &mut self,
        transponder: &Transponder,
    ) -> Result<Option<UnitFrame>, GlassError> {
        let Some(screen) = transponder.screen() else {
            return Ok(None);
        };
        let frame = self.transponder(&screen)?;
        Ok(Some(lit(frame, transponder.light())))
    }

    /// What stands on the screen of `navigator` now, with what lies `on_map` if it shows one, as
    /// light as the unit makes it: nothing while it is dark. Where nobody tells the unit how light the cockpit is, it has its full light.
    ///
    /// # Errors
    ///
    /// Returns why the picture could not be drawn in full; then there is none.
    pub fn of_navigator(
        &mut self,
        navigator: &Navigator,
        on_map: &OnMap<'_>,
    ) -> Result<Option<UnitFrame>, GlassError> {
        let Some(screen) = navigator.screen() else {
            return Ok(None);
        };
        let frame = self.navigator(&screen, on_map)?;
        Ok(Some(lit(frame, navigator.light())))
    }

    /// What stands on the screen of `unit` now, as light as the unit makes it: nothing while it is
    /// dark. Where nobody tells the unit how light the cockpit is, it has its full light.
    ///
    /// # Errors
    ///
    /// Returns why the picture could not be drawn in full; then there is none.
    pub fn of_standby(&mut self, unit: &StandbyDisplay) -> Result<Option<UnitFrame>, GlassError> {
        let Some(view) = unit.view() else {
            return Ok(None);
        };
        let frame = self.standby(&view)?;
        Ok(Some(lit(frame, unit.light())))
    }

    /// The screen of the standby display.
    ///
    /// # Errors
    ///
    /// Returns why the picture could not be drawn in full; then there is none.
    pub fn standby(&mut self, view: &StandbyView) -> Result<UnitFrame, GlassError> {
        self.frame(standby::SCREEN, whole(standby::SCREEN), |canvas| {
            standby::draw(canvas, view);
        })
    }

    /// The screen of the navigator, with what lies `on_map` if it shows one.
    ///
    /// # Errors
    ///
    /// Returns why the picture could not be drawn in full; then there is none.
    pub fn navigator(
        &mut self,
        screen: &NavigatorScreen,
        on_map: &OnMap<'_>,
    ) -> Result<UnitFrame, GlassError> {
        let ground = navigator::ground(screen, on_map);
        let mut chart = Vec::new();
        let mut layer = |draw: &mut dyn FnMut(&mut Canvas<'_>)| {
            chart.push(SceneSlot {
                rect: navigator::PLACE,
                scene: self.buffers.scene(|canvas| draw(canvas))?,
                keep: Keep::Always,
            });
            Ok(())
        };
        navigator::chart(&mut layer, screen, on_map)?;
        let mut frame = self.frame(navigator::SCREEN, navigator::PLACE, |canvas| {
            navigator::draw(canvas, screen);
        })?;
        let [sheet, _] = &mut frame.sheets;
        sheet.maps.extend(ground);
        // What lies on the ground is beneath the columns and all that stands round it.
        sheet.scenes.splice(..0, chart);
        Ok(frame)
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

/// `frame` with the light that a unit gives it, if it says any.
fn lit(frame: UnitFrame, light: Option<f64>) -> UnitFrame {
    UnitFrame {
        brightness: light.map_or(frame.brightness, |light| light as f32),
        ..frame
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
