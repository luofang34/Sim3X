//! The altitudes that two branches of a procedure give one fix.

#[cfg(test)]
mod tests;

use sim3x_avionics::navdata::AltitudeLimit;

/// The altitudes at a fix that keep both limits which two branches have for it. Where there
/// are none, those of the `later`, on which the flight goes on.
pub(super) fn both(
    earlier: Option<AltitudeLimit>,
    later: Option<AltitudeLimit>,
) -> Option<AltitudeLimit> {
    let (Some(one), Some(other)) = (earlier, later) else {
        return later.or(earlier);
    };
    let ([low, high], [other_low, other_high]) = (range(one), range(other));
    let (low, high) = (low.max(other_low), high.min(other_high));
    if low > high {
        return later;
    }
    Some(if high == f64::INFINITY {
        AltitudeLimit::AtOrAbove(low)
    } else if low == f64::NEG_INFINITY {
        AltitudeLimit::AtOrBelow(high)
    } else if low < high {
        AltitudeLimit::Between(low, high)
    } else {
        AltitudeLimit::At(low)
    })
}

/// The lowest and the highest altitude that a limit allows, feet.
const fn range(limit: AltitudeLimit) -> [f64; 2] {
    match limit {
        AltitudeLimit::At(feet) => [feet, feet],
        AltitudeLimit::AtOrAbove(feet) => [feet, f64::INFINITY],
        AltitudeLimit::AtOrBelow(feet) => [f64::NEG_INFINITY, feet],
        AltitudeLimit::Between(low, high) => [low, high],
    }
}
