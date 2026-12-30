//! The ground beneath the map on the screen of a unit.

use sim_glass::UnitFrame;
use sim_glass_maps::GlassMaps;
use tracing::warn;
use web_time::Instant;

/// The maps of one unit. They are there only while its screen shows one: each has pictures of its
/// own on the graphics card, and an engine keeps those for some time after they were last asked
/// for.
#[derive(Default)]
pub(super) enum Ground {
    /// The screen shows no map.
    #[default]
    Unused,
    /// It shows one, and there is nothing that could draw it.
    Lacking,
    /// They are drawn, with a clock that runs since they are there.
    Drawn(Box<GlassMaps>, Instant),
}

impl Ground {
    /// Brings the maps up to date that `shown` asks for on a screen so many pixels wide. When it
    /// asks for the first, `engine` is asked for maps.
    pub(super) fn draw(
        &mut self,
        shown: Option<&UnitFrame>,
        wide_px: u32,
        engine: impl FnOnce() -> Option<GlassMaps>,
    ) {
        let Some(frame) = shown.filter(|frame| frame.maps().next().is_some()) else {
            *self = Self::Unused;
            return;
        };
        if matches!(self, Self::Unused) {
            *self = engine().map_or(Self::Lacking, |maps| {
                Self::Drawn(Box::new(maps), Instant::now())
            });
        }
        let was_lost = self.is_lost();
        let Self::Drawn(maps, began) = self else {
            return;
        };
        let [wide, _] = frame.size;
        let scale = f64::from(wide_px) / f64::from(wide);
        if let Err(error) = maps.draw(began.elapsed(), frame, scale)
            && !was_lost
        {
            warn!(%error, "the ground beneath a map beside the display cannot be drawn");
        }
    }

    /// Whether the screen shows a map whose ground cannot be drawn.
    pub(super) fn is_lost(&self) -> bool {
        match self {
            Self::Unused => false,
            Self::Lacking => true,
            Self::Drawn(maps, _) => maps.failed().next().is_some(),
        }
    }

    /// The maps, while there are any.
    pub(super) fn maps(&self) -> Option<&GlassMaps> {
        match self {
            Self::Unused | Self::Lacking => None,
            Self::Drawn(maps, _) => Some(maps),
        }
    }
}
