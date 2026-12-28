//! Where the parts of the strip stand on it.

use sim_glass::Rect;

use sim3x_avionics::aircraft::{EngineStrip, StripPart};

/// What stands where across a strip, from its left edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Across {
    /// Its width.
    pub(super) width: f32,
    /// The middles of the dials.
    pub(super) dial: f32,
    /// Where the scale of a bar begins and ends.
    pub(super) ends: [f32; 2],
    /// How far within these ends the name begins and the figure ends.
    pub(super) within: [f32; 2],
}

/// The strip as it is, and the one of an aircraft whose tanks have a scale each.
const NARROW: Across = Across {
    width: 158.0,
    dial: 81.0,
    ends: [12.0, 153.0],
    within: [0.0, 1.0],
};
const WIDE: Across = Across {
    width: 214.0,
    dial: 106.0,
    ends: [15.0, 197.0],
    within: [2.0, 2.0],
};

impl Across {
    pub(super) fn of(strip: &EngineStrip) -> Self {
        if strip.is_wide() { WIDE } else { NARROW }
    }
}

/// How high each part is. A scale that values point at from both sides takes more room.
const DIAL_H: f32 = 151.5;
const BAR_H: f32 = 52.0;
const TOGETHER_H: f32 = 57.0;
const TEXT_H: f32 = 30.0;
const CYLINDERS_H: f32 = 138.0;
/// How much lower and higher a part with a scale gets, so that the parts fill the strip.
const GIVES: [f32; 2] = [-8.0, 11.0];
/// What stays free beneath the last part.
const FOOT_H: f32 = 14.0;

const fn height(part: StripPart) -> f32 {
    match part {
        StripPart::Dial(_) => DIAL_H,
        StripPart::Bar(_) | StripPart::TanksApart => BAR_H,
        StripPart::TanksTogether => TOGETHER_H,
        StripPart::Text(_) => TEXT_H,
        StripPart::Cylinders => CYLINDERS_H,
    }
}

const fn has_scale(part: StripPart) -> bool {
    matches!(
        part,
        StripPart::Bar(_) | StripPart::TanksApart | StripPart::TanksTogether
    )
}

/// The parts of `strip` from the top of `area` down, each with its place.
pub(super) fn places(strip: &EngineStrip, area: Rect) -> impl Iterator<Item = (StripPart, Rect)> {
    let parts = strip.0.iter().copied();
    let taken: f32 = parts.clone().map(height).sum();
    let scales = parts.clone().filter(|part| has_scale(*part)).count();
    let spare = area.h - FOOT_H - taken;
    let [least, most] = GIVES;
    let more = (spare / scales.max(1) as f32).clamp(least, most);
    let mut top = area.y;
    parts.map(move |part| {
        let more = if has_scale(part) { more } else { 0.0 };
        let place = Rect::new(area.x, top, area.w, height(part) + more);
        top = place.bottom();
        (part, place)
    })
}
