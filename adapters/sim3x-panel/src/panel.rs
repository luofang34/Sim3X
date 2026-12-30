//! The panel, in a window or built into a cockpit.

mod ground_log;
mod hands;
#[cfg(test)]
mod tests;

use std::time::Duration;

use sim_glass::{Faces, SHEETS, SceneSlot, Sheet, UnitFrame};
use sim_glass_maps::GlassMaps;
use sim_glass_view::UnitView;
use sim_render::OverlayQuad;
use sim3x::DisplayUnit;
use sim3x::face::{FACE_PX, Face};
use sim3x::unit::{HostTerrain, SCREEN_PX};
use sim3x_avionics::Suite;
use sim3x_avionics::aircraft::GlideControl;
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::sensed::Yoke;
use sim3x_avionics::suite::afcs;
use sim3x_avionics::suite::light;
use tracing::error;
use web_time::Instant;

use crate::error::{PanelError, reasons};
use crate::placement::{GlassSize, Placement};
use ground_log::GroundLog;

/// What a panel is drawn with.
pub type Gpu<'a> = (&'a wgpu::Device, &'a wgpu::Queue);
/// The avionics a panel shows, and the database it looks things up in.
pub type Shown<'a> = (&'a Suite, &'a dyn NavDb);

/// The display in its bezel and the mode controller, and all they are drawn with.
pub struct Panel {
    face: Face,
    face_view: UnitView,
    display: DisplayUnit,
    screen_view: UnitView,
    maps: Option<GlassMaps>,
    /// Nobody has said yet what draws the maps.
    wants_maps: bool,
    /// Rows of the mouse wheel not yet turned into detents.
    wheel_owed: f64,
    /// Why the last drawing failed, if it did.
    failure: Option<String>,
    /// Why a map could not be drawn, while one cannot.
    maps_failure: Option<String>,
    ground: GroundLog,
    placement: Placement,
    /// The width and height of its screen in the cockpit it is built into, pixels, while that is
    /// seen.
    in_cockpit: Option<[u32; 2]>,
    /// It is seen in the window.
    in_window: bool,
    yoke: Yoke,
    clock: Instant,
}

impl Panel {
    /// The panel as its power comes on.
    ///
    /// # Errors
    ///
    /// When the lettering cannot be read, or the device cannot draw it.
    pub async fn new(device: &wgpu::Device) -> Result<Self, PanelError> {
        let faces = Faces::load()?;
        Ok(Self {
            face: Face::new(faces),
            face_view: UnitView::new(device, faces, FACE_PX).await?,
            display: DisplayUnit::new(faces),
            screen_view: UnitView::new(device, faces, SCREEN_PX).await?,
            maps: None,
            wants_maps: true,
            wheel_owed: 0.0,
            failure: None,
            maps_failure: None,
            ground: GroundLog::default(),
            placement: Placement::default(),
            in_cockpit: None,
            in_window: true,
            yoke: Yoke::default(),
            clock: Instant::now(),
        })
    }

    /// Goes on as it was on another graphics device, when the one before is lost. What drew
    /// its maps went with that one, so it waits for others.
    ///
    /// # Errors
    ///
    /// When the lettering cannot be read, or the device cannot draw it.
    pub async fn move_to(&mut self, device: &wgpu::Device) -> Result<(), PanelError> {
        let faces = Faces::load()?;
        for view in [&mut self.face_view, &mut self.screen_view] {
            *view = UnitView::new(device, faces, view.size()).await?;
        }
        // It is only drawn when it changes.
        self.face.forget_drawing();
        self.drop_maps();
        Ok(())
    }

    /// Goes on from the start-up page, which the crew passed before.
    pub fn pass_startup(&mut self) {
        self.display.pass_startup();
    }

    /// Whether the crew asked for a picture of the screen since this was last asked. The
    /// host saves [`screen`](Self::screen) and then says so with
    /// [`screenshot_saved`](Self::screenshot_saved).
    pub const fn take_screenshot_request(&mut self) -> bool {
        self.display.take_screenshot_request()
    }

    /// Has the display tell the crew that their picture was saved.
    pub const fn screenshot_saved(&mut self) {
        self.display.screenshot_saved();
    }

    /// The display's screen as it was last drawn, without the bezel, and its size, pixels.
    #[must_use]
    pub fn screen(&self) -> (&wgpu::TextureView, [u32; 2]) {
        (self.screen_view.screen(), self.screen_view.size())
    }

    /// Whether the screen as it was last drawn has all that one flies by: the attitude, the
    /// airspeed and the altitude.
    #[must_use]
    pub fn is_flown_by(&self, suite: &Suite) -> bool {
        self.display.is_flown_by(suite)
    }

    /// Whether it waits to be told what draws its maps.
    #[must_use]
    pub const fn wants_maps(&self) -> bool {
        self.wants_maps
    }

    /// Forgets the maps, whose engine is gone, and waits for others.
    pub fn drop_maps(&mut self) {
        self.maps = None;
        self.wants_maps = true;
    }

    /// Draws the maps with `maps`, or none: every map is then crossed out.
    pub fn use_maps(&mut self, maps: Option<GlassMaps>) {
        self.wants_maps = false;
        self.maps = maps;
        self.face.credit(&self.attribution().join("  "));
    }

    /// Stands in a window of `window_px`, clear of the left, top, right and bottom
    /// `margins`, pixels.
    pub fn stand_in(&mut self, window_px: [u32; 2], margins: [f32; 4]) {
        self.placement = self.placement.on(window_px, margins);
    }

    /// Says where the panel is seen from now on: in the window, and with a screen of so many
    /// pixels in the cockpit it is built into. There the bezel and the mode controller are the
    /// cockpit's own. The screen is drawn once for both, as large as the cockpit has it.
    pub const fn seen(&mut self, in_window: bool, in_cockpit: Option<[u32; 2]>) {
        self.in_window = in_window;
        self.in_cockpit = in_cockpit;
    }

    /// The width and height of the picture of the screen, pixels.
    fn screen_px(&self) -> [u32; 2] {
        self.in_cockpit
            .unwrap_or_else(|| self.placement.screen_px())
    }

    fn now(&self) -> Duration {
        self.clock.elapsed()
    }

    /// Draws the panel. What cannot be drawn is crossed out, and
    /// [`failure`](Self::failure) says why.
    pub fn draw(&mut self, gpu: Gpu<'_>, (suite, database): Shown<'_>) {
        let screen = self
            .draw_screen(gpu, (suite, database))
            .or_else(|error| self.cross_out(gpu, error));
        let refused = self
            .display
            .refused()
            .map_or(Ok(()), |error| Err(error.into()));
        let glide = suite.aircraft.navigators.emergency_glide;
        self.face.set_glide_switch(glide == GlideControl::Switch);
        self.face.set_controller(suite.aircraft.has_own_autopilot());
        let face = match self.in_window {
            true => self.draw_face(gpu, &suite.afcs.shown()),
            false => Ok(()),
        };
        let drawn = screen.and(refused).and(face);
        let failure = drawn.err().map(|error| reasons(&error));
        let failure = failure.or_else(|| self.maps_failure.clone());
        if let Some(error) = failure.as_ref().filter(|_| failure != self.failure) {
            error!(error, "a part of the glass panel cannot be drawn");
        }
        self.failure = failure;
    }

    /// Has the screen show the avionics.
    ///
    /// Only after its maps were drawn is it known which of them failed. The display is then
    /// asked again within the step: a map that failed has no picture, and the attitude would
    /// stand for a moment without its sky and ground. When the time for the maps runs out, one
    /// that was not reached keeps its last picture, and its failure is known one step later.
    fn draw_screen(
        &mut self,
        gpu: Gpu<'_>,
        (suite, database): Shown<'_>,
    ) -> Result<(), PanelError> {
        let now = self.now();
        self.tell_of_maps(suite);
        let mut frame = self.display.draw(suite, database, now)?;
        self.draw_maps(now, &frame);
        if self.display.set_failed_maps(self.failed_maps(&frame)) {
            self.tell_of_maps(suite);
            frame = self.display.draw(suite, database, now)?;
        }
        self.ground.tell(self.display.ground_view(&frame), now);
        frame.brightness = light::seen(frame.brightness, suite.sensed.cockpit_lux);
        self.show(gpu, &frame)
    }

    /// Tells the display what its maps can show.
    fn tell_of_maps(&mut self, suite: &Suite) {
        let charts = self.maps.as_ref().map(GlassMaps::draws_terminal_charts);
        self.display.set_terminal_charts(charts.unwrap_or(false));
        self.display.set_terrain(self.terrain(suite));
    }

    /// Brings the pictures of the maps `frame` asks for up to date.
    fn draw_maps(&mut self, now: Duration, frame: &UnitFrame) {
        let scale = f64::from(self.screen_px()[0]) / f64::from(SCREEN_PX[0]);
        let Some(maps) = &mut self.maps else {
            self.maps_failure = None;
            return;
        };
        match maps.draw(now, frame, scale) {
            Err(error) => self.maps_failure = Some(reasons(&error)),
            // One that failed may still wait for its next turn.
            Ok(()) if maps.failed().next().is_none() => self.maps_failure = None,
            Ok(()) => {}
        }
    }

    /// The names of the maps `frame` asks for that have no picture because they failed, or
    /// because there is nothing to draw them.
    fn failed_maps(&self, frame: &UnitFrame) -> Vec<String> {
        let mut failed: Vec<String> = match &self.maps {
            Some(maps) => maps.failed().map(str::to_owned).collect(),
            None => frame.maps().map(|map| map.id.clone()).collect(),
        };
        // Those that fail take turns, and another order is no news.
        failed.sort_unstable();
        failed
    }

    /// What the maps have drawn of the ground ahead from where the avionics now are.
    fn terrain(&self, suite: &Suite) -> HostTerrain {
        let Some(maps) = &self.maps else {
            return HostTerrain::Absent;
        };
        let here = suite.sensed.gps.map(|fix| fix.at);
        if here.is_some_and(|at| maps.shows_ground_from(at.lat_deg, at.lon_deg)) {
            HostTerrain::Whole
        } else {
            HostTerrain::Coming
        }
    }

    /// Crosses out the whole screen, which `error` kept from being drawn: its last picture
    /// must not pass for the present one.
    fn cross_out(&mut self, gpu: Gpu<'_>, error: PanelError) -> Result<(), PanelError> {
        let cross = self.display.out_of_order()?;
        self.show(gpu, &cross)?;
        Err(error)
    }

    /// Has the screen show `frame`, with the pictures its maps have.
    fn show(&mut self, (device, queue): Gpu<'_>, frame: &UnitFrame) -> Result<(), PanelError> {
        self.screen_view.resize(device, self.screen_px())?;
        let pictures = self.maps.as_ref().map(GlassMaps::pictures);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("glass panel"),
        });
        self.screen_view.encode(
            device,
            queue,
            &mut encoder,
            frame,
            pictures.as_deref().unwrap_or_default(),
        )?;
        queue.submit([encoder.finish()]);
        Ok(())
    }

    /// Draws the bezel and the mode controller when something on them changed.
    fn draw_face(
        &mut self,
        (device, queue): Gpu<'_>,
        shown: &afcs::Shown,
    ) -> Result<(), PanelError> {
        let face_px = self.placement.face_px();
        let resized = self.face_view.size() != face_px;
        self.face_view.resize(device, face_px)?;
        if resized {
            self.face.forget_drawing();
        }
        let Some(scene) = self.face.draw(shown)? else {
            return Ok(());
        };
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("glass panel face"),
        });
        self.face_view
            .encode(device, queue, &mut encoder, &face_frame(scene), &[])?;
        queue.submit([encoder.finish()]);
        Ok(())
    }

    /// The panel's pictures, the lowest first.
    #[must_use]
    pub fn quads(&self) -> [OverlayQuad<'_>; 2] {
        let face = OverlayQuad::vector_overlay(self.placement.face_rect(), self.face_view.screen());
        let screen = OverlayQuad::vector_panel(
            self.placement.screen_rect(),
            self.screen_view.screen(),
            true,
            false,
        );
        [face, screen]
    }

    /// How large the panel is shown.
    #[must_use]
    pub const fn size(&self) -> GlassSize {
        self.placement.size()
    }

    /// Shows the panel at `size`.
    pub const fn set_size(&mut self, size: GlassSize) {
        self.placement.set_size(size);
    }

    /// Shows the panel larger or smaller, and returns how large it now is.
    pub fn next_size(&mut self) -> GlassSize {
        self.placement.next_size()
    }

    /// Why the panel was not drawn at the last attempt.
    #[must_use]
    pub fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    /// Whether every map shown has all its tiles.
    #[must_use]
    pub fn settled(&self) -> bool {
        self.maps.as_ref().is_none_or(GlassMaps::settled)
    }

    /// The pixel of the window over a place on the display's screen.
    #[must_use]
    pub fn window_px_of(&self, on_screen: [f32; 2]) -> [f64; 2] {
        self.placement.window_px_of(on_screen)
    }

    /// Credits of the maps shown.
    #[must_use]
    pub fn attribution(&self) -> Vec<&'static str> {
        self.maps
            .as_ref()
            .map(GlassMaps::attribution)
            .unwrap_or_default()
    }
}

fn face_frame(scene: SceneSlot) -> UnitFrame {
    let mut sheets: [Sheet; SHEETS] = Default::default();
    if let Some(lowest) = sheets.first_mut() {
        lowest.scenes.push(scene);
    }
    UnitFrame {
        size: FACE_PX,
        brightness: 1.0,
        sheets,
    }
}
