//! Where everything on the face is.

use sim_glass::{Knob, KnobRing, Point, Rect, pt};

use crate::unit::Key;
use sim3x_avionics::suite::afcs::AfcsKey;

/// Width and height of the face, pixels of the display.
pub const FACE_PX: [u32; 2] = [1_360, 1_132];
/// The upper edge of the display, below the mode controller.
const DISPLAY_Y: f32 = 182.0;
/// The display's screen on the face.
pub const SCREEN: Rect = Rect::new(40.0, DISPLAY_Y + 30.0, 1_280.0, 768.0);

pub(super) const WHOLE: Rect = Rect::new(0.0, 0.0, 1_360.0, DISPLAY_Y + 950.0);
pub(super) const CONTROLLER: Rect = Rect::new(0.0, 0.0, 1_120.0, 176.0);
/// The case of what sits on the throttle, the yoke and the instrument panel, not on the
/// controller.
pub(super) const HANDS: Rect = Rect::new(1_126.0, 0.0, 234.0, 176.0);
pub(super) const DISPLAY: Rect = Rect::new(0.0, DISPLAY_Y, 1_360.0, 950.0);
/// The slot for the data card.
pub(super) const CARD: Rect = Rect::new(600.0, DISPLAY_Y + 866.0, 160.0, 16.0);
/// The name of the unit and the credits of its maps, middle of each line.
pub(super) const NAME: Point = pt(680.0, DISPLAY_Y + 908.0);
pub(super) const CREDITS: Point = pt(680.0, DISPLAY_Y + 930.0);
/// The nose up and down wheel.
pub(super) const WHEEL: Rect = Rect::new(695.0, 38.0, 46.0, 100.0);
/// The lines between the controller's lateral modes, the autopilot and its vertical modes.
pub(super) const PARTED_AT: [f32; 2] = [350.0, 626.0];
pub(super) const DISCONNECT: Rect = Rect::new(1_256.0, 22.0, 88.0, 50.0);
/// The halves of the electric trim switch, with where each runs the trim.
pub(super) const TRIM: [(i8, &str, Rect); 2] = [
    (-1, "DN", Rect::new(1_256.0, 110.0, 42.0, 44.0)),
    (1, "UP", Rect::new(1_302.0, 110.0, 42.0, 44.0)),
];
/// The switch that begins an emergency glide, in an aircraft that has one.
pub(super) const GLIDE: Rect = Rect::new(1_152.0, 125.0, 88.0, 42.0);
/// The knobs of the mode controller, with their lettering.
pub(super) const SELECTORS: [(Selector, &str, Point); 2] = [
    (Selector::Heading, "HDG / TRK", pt(148.0, 62.0)),
    (Selector::Altitude, "ALT SEL", pt(970.0, 62.0)),
];
pub(super) const SELECTOR_RADIUS: f32 = 32.0;

pub(super) const OUTER_RADIUS: f32 = 62.0;
pub(super) const INNER_RADIUS: f32 = 37.0;
/// How far beside a ring a finger still takes hold of it.
const AROUND: f32 = 10.0;
const KNOBS_Y: f32 = DISPLAY_Y + 874.0;

const KEY: [f32; 2] = [112.0, 58.0];
const MODE_KEY: [f32; 2] = [88.0, 42.0];

/// The keys below the screen, with their lettering and their middles.
pub(super) const KEYS: [(Key, &str, f32); 4] = [
    (Key::Nearest, "NRST", 290.0),
    (Key::DirectTo, "", 430.0),
    (Key::Menu, "MENU", 930.0),
    (Key::Back, "BACK", 1_070.0),
];

/// The buttons of the mode controller and of the throttle, with their lettering and their
/// middles.
pub(super) const MODE_KEYS: [(AfcsKey, &str, Point); 12] = [
    (AfcsKey::TakeoffGoAround, "GA", pt(1_196.0, 88.0)),
    (AfcsKey::Heading, "HDG", pt(148.0, 139.0)),
    (AfcsKey::Approach, "APR", pt(288.0, 37.0)),
    (AfcsKey::Navigation, "NAV", pt(288.0, 88.0)),
    (AfcsKey::Track, "TRK", pt(288.0, 139.0)),
    (AfcsKey::Autopilot, "AP", pt(424.0, 62.0)),
    (AfcsKey::Director, "FD", pt(424.0, 114.0)),
    (AfcsKey::Level, "LVL", pt(562.0, 62.0)),
    (AfcsKey::Airspeed, "IAS", pt(829.0, 37.0)),
    (AfcsKey::Descent, "VNAV", pt(829.0, 88.0)),
    (AfcsKey::VerticalSpeed, "VS", pt(829.0, 139.0)),
    (AfcsKey::Altitude, "ALT", pt(970.0, 139.0)),
];

/// A knob of the mode controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Selector {
    Heading,
    Altitude,
}

/// What a finger has hold of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Grip {
    Screen,
    Knob(Knob, KnobRing),
    Key(Key),
    Mode(AfcsKey),
    Wheel,
    Disconnect,
    Trim(i8),
    Glide,
    Selector(Selector),
    /// Nothing that moves.
    Case,
}

impl Grip {
    /// It belongs to the controller of the display's autopilot, or to that on the yoke.
    pub(super) const fn works_autopilot(self) -> bool {
        matches!(
            self,
            Self::Mode(_) | Self::Wheel | Self::Disconnect | Self::Trim(_) | Self::Selector(_)
        )
    }
}

pub(crate) const fn knob_centre(knob: Knob) -> Point {
    match knob {
        Knob::Left => pt(112.0, KNOBS_Y),
        Knob::Right => pt(1_248.0, KNOBS_Y),
    }
}

pub(super) fn key_rect(middle: f32) -> Rect {
    let [width, height] = KEY;
    Rect::centred(pt(middle, KNOBS_Y), width, height)
}

pub(super) fn mode_key_rect(middle: Point) -> Rect {
    let [width, height] = MODE_KEY;
    Rect::centred(middle, width, height)
}

fn within(at: Point, centre: Point, radius: f32) -> bool {
    (at.x - centre.x).hypot(at.y - centre.y) <= radius
}

pub(super) const fn selector_centre(selector: Selector) -> Point {
    let [(_, _, heading), (_, _, altitude)] = SELECTORS;
    match selector {
        Selector::Heading => heading,
        Selector::Altitude => altitude,
    }
}

/// What a finger at `at` takes hold of; `None` beside the face.
pub(super) fn grip_at(at: Point) -> Option<Grip> {
    if SCREEN.contains(at) {
        return Some(Grip::Screen);
    }
    for knob in [Knob::Left, Knob::Right] {
        let centre = knob_centre(knob);
        if within(at, centre, INNER_RADIUS) {
            return Some(Grip::Knob(knob, KnobRing::Inner));
        }
        if within(at, centre, OUTER_RADIUS + AROUND) {
            return Some(Grip::Knob(knob, KnobRing::Outer));
        }
    }
    if let Some((key, _, _)) = KEYS.iter().find(|(_, _, x)| key_rect(*x).contains(at)) {
        return Some(Grip::Key(*key));
    }
    let mode = MODE_KEYS
        .iter()
        .find(|(_, _, middle)| mode_key_rect(*middle).contains(at));
    if let Some((key, _, _)) = mode {
        return Some(Grip::Mode(*key));
    }
    if let Some((selector, _, _)) = SELECTORS
        .iter()
        .find(|(_, _, centre)| within(at, *centre, SELECTOR_RADIUS + 4.0))
    {
        return Some(Grip::Selector(*selector));
    }
    if WHEEL.contains(at) {
        return Some(Grip::Wheel);
    }
    if DISCONNECT.contains(at) {
        return Some(Grip::Disconnect);
    }
    if GLIDE.contains(at) {
        return Some(Grip::Glide);
    }
    if let Some((toward, _, _)) = TRIM.iter().find(|(_, _, half)| half.contains(at)) {
        return Some(Grip::Trim(*toward));
    }
    WHOLE.contains(at).then_some(Grip::Case)
}
