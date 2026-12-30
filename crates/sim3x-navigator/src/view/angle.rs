//! Angles as the crew wants them counted (190-01004-03 Rev. P, sec. 15.7.2).

use sim3x_lines::Direction;

use crate::navigator::Navigator;
use crate::units::NavAngle;

/// An angle as the crew wants it counted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Angle {
    /// It.
    pub direction: Direction,
    /// What it is counted from.
    pub from: NavAngle,
}

impl Navigator {
    /// The `true_one` as the crew wants its angles counted (NSY-039). None while the variation
    /// is not known.
    pub(crate) fn angle(&self, true_one: Direction) -> Option<Angle> {
        self.angle_from(true_one, self.north_deg()?)
    }

    /// The same at a place where the compass has its north `variation_deg` to the east of the
    /// true one.
    pub(crate) fn angle_there(&self, true_one: Direction, variation_deg: f64) -> Option<Angle> {
        self.angle_from(true_one, self.north_with(Some(variation_deg))?)
    }

    fn angle_from(&self, true_one: Direction, north_deg: f64) -> Option<Angle> {
        Some(Angle {
            direction: turned(true_one, -north_deg)?,
            from: self.memory.settings.units.angle,
        })
    }

    /// The true direction of one that the crew has counted as it wants its angles.
    pub(crate) fn true_one(&self, shown: Direction) -> Option<Direction> {
        turned(shown, self.north_deg()?)
    }

    /// The true direction of the nose. None while the variation is not known.
    pub(crate) fn true_heading(&self) -> Option<Direction> {
        turned(self.inputs.heading?, self.inputs.variation.deg?)
    }

    /// How far to the east of the true north the one lies from which the crew counts, degrees.
    pub(crate) fn north_deg(&self) -> Option<f64> {
        self.north_with(self.inputs.variation.deg)
    }

    /// The same for angles at another place than that of the aircraft. None if it is the north that
    /// the compass has there.
    pub(crate) fn north_elsewhere(&self) -> Option<f64> {
        let units = &self.memory.settings.units;
        match units.angle {
            NavAngle::Magnetic => None,
            NavAngle::True => Some(0.0),
            NavAngle::User => Some(f64::from(units.variation)),
        }
    }

    fn north_with(&self, variation_deg: Option<f64>) -> Option<f64> {
        self.north_elsewhere().or(variation_deg)
    }
}

/// `direction` turned by `by_deg` to the right.
fn turned(direction: Direction, by_deg: f64) -> Option<Direction> {
    let turned = direction.get() + by_deg;
    let turned = match turned {
        _ if turned < 0.0 => turned + 360.0,
        _ if turned >= 360.0 => turned - 360.0,
        _ => turned,
    };
    Direction::new(turned).ok()
}
