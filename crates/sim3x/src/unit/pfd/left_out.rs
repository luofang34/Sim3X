//! The sign that the split view leaves out a warning or a caution, which the whole screen
//! has room for.

use sim_glass::{LayerId, Point, Rgba8, Theme, Ui, pt};

use sim3x_avionics::suite::alerts::AlertLevel;

use super::super::act::Act;
use super::hsi::RADIUS;

/// What had no room where it belongs. Whoever lays out annunciations returns it, so that
/// none is left out in silence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[must_use = "what is left out has to be told"]
pub(super) struct LeftOut(Option<AlertLevel>);

impl LeftOut {
    /// The most serious of `levels` stands for all of them.
    pub(super) fn of(levels: impl Iterator<Item = AlertLevel>) -> Self {
        Self(levels.max())
    }

    const fn colour(self) -> Option<Rgba8> {
        match self.0 {
            Some(AlertLevel::Warning) => Some(Theme::RED),
            Some(AlertLevel::Caution) => Some(Theme::YELLOW),
            Some(AlertLevel::Advisory | AlertLevel::Safe) | None => None,
        }
    }

    /// The sign above the selected heading of the compass round `compass`.
    pub(super) fn draw(self, ui: &mut Ui<'_, '_, Act>, compass: Point) {
        let Some(colour) = self.colour() else { return };
        ui.canvas.layer(LayerId::Annunciation);
        let foot = pt(compass.x - 123.0, compass.y - RADIUS - 32.0);
        let sides = [
            pt(foot.x, foot.y - 32.0),
            pt(foot.x + 16.5, foot.y),
            pt(foot.x - 16.5, foot.y),
        ];
        ui.canvas.edged_polygon(&sides, colour, 1.5, Theme::BLACK);
        // The mark is thinner at its foot.
        let mark = [
            pt(foot.x - 2.6, foot.y - 21.5),
            pt(foot.x + 2.6, foot.y - 21.5),
            pt(foot.x + 1.6, foot.y - 9.5),
            pt(foot.x - 1.6, foot.y - 9.5),
        ];
        ui.canvas.polygon(&mark, Theme::BLACK);
        ui.canvas.disc(pt(foot.x, foot.y - 21.5), 2.6, Theme::BLACK);
        ui.canvas.disc(pt(foot.x, foot.y - 9.5), 1.6, Theme::BLACK);
        ui.canvas.disc(pt(foot.x, foot.y - 4.5), 2.3, Theme::BLACK);
    }
}
