//! Where on the panel the knobs and keys of the cockpit are.
//!
//! A knob that is turned in the cockpit turns the one on the panel, as the mouse wheel over it
//! would, so nothing can be done from the cockpit that cannot be done on the panel.

use sim_glass::{Knob, KnobRing, Point, pt};
use sim3x::face::{Handle, SCREEN};
use sim3x::unit::Key;
use sim3x_avionics::suite::afcs::AfcsKey;
use sim3x_cockpit::Control;

/// Two corners of the glass on the panel's face, opposite to each other.
pub(super) const fn glass() -> [Point; 2] {
    [
        pt(SCREEN.x, SCREEN.y),
        pt(SCREEN.x + SCREEN.w, SCREEN.y + SCREEN.h),
    ]
}

/// Whether a pixel is on what has these corners, the upper left and the lower right.
pub(super) fn is_between([[left, top], [right, bottom]]: [[f64; 2]; 2], [x, y]: [f64; 2]) -> bool {
    (left..right).contains(&x) && (top..bottom).contains(&y)
}

/// What `control` is on the panel.
const fn handle_of(control: Control) -> Handle {
    match control {
        Control::LeftOuter => Handle::Ring(Knob::Left, KnobRing::Outer),
        Control::LeftInner => Handle::Ring(Knob::Left, KnobRing::Inner),
        Control::RightOuter => Handle::Ring(Knob::Right, KnobRing::Outer),
        Control::RightInner => Handle::Ring(Knob::Right, KnobRing::Inner),
        Control::DirectTo => Handle::Key(Key::DirectTo),
        Control::Menu => Handle::Key(Key::Menu),
        Control::Back => Handle::Key(Key::Back),
        Control::Heading => Handle::Heading,
        Control::Altitude => Handle::Altitude,
        Control::Autopilot => Handle::Mode(AfcsKey::Autopilot),
        Control::Director => Handle::Mode(AfcsKey::Director),
        Control::HeadingMode => Handle::Mode(AfcsKey::Heading),
        Control::NavMode => Handle::Mode(AfcsKey::Navigation),
        Control::ApproachMode => Handle::Mode(AfcsKey::Approach),
        Control::AltitudeMode => Handle::Mode(AfcsKey::Altitude),
        Control::VerticalSpeedMode => Handle::Mode(AfcsKey::VerticalSpeed),
        Control::VerticalNavMode => Handle::Mode(AfcsKey::Descent),
        Control::AirspeedMode => Handle::Mode(AfcsKey::Airspeed),
        Control::Wheel => Handle::Wheel,
    }
}

/// A place on the panel's face where a finger takes hold of `control`.
pub(super) fn place_of(control: Control) -> Option<Point> {
    handle_of(control).place()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use sim_glass::{Faces, TouchPhase, UnitInput};
    use sim3x::face::{Face, Worked};
    use sim3x_avionics::command::Select;

    use super::*;

    fn turned(control: Control) -> Option<Worked> {
        Face::new(Faces::load().unwrap()).scroll(place_of(control).unwrap(), 1)
    }

    fn pressed(control: Control) -> Option<Worked> {
        let mut face = Face::new(Faces::load().unwrap());
        let at = place_of(control).unwrap();
        assert_eq!(face.finger(1, TouchPhase::Down, at, Duration::ZERO), None);
        face.finger(1, TouchPhase::Up, at, Duration::ZERO)
    }

    #[test]
    fn the_knobs_are_where_they_are_on_the_face() {
        let ring = |knob, ring| {
            Some(Worked::Display(UnitInput::Turn {
                knob,
                ring,
                detents: 1,
            }))
        };
        for (control, expected) in [
            (Control::LeftOuter, ring(Knob::Left, KnobRing::Outer)),
            (Control::LeftInner, ring(Knob::Left, KnobRing::Inner)),
            (Control::RightOuter, ring(Knob::Right, KnobRing::Outer)),
            (Control::RightInner, ring(Knob::Right, KnobRing::Inner)),
            (
                Control::Heading,
                Some(Worked::Select(Select::TurnHeading(1))),
            ),
            (
                Control::Altitude,
                Some(Worked::Select(Select::TurnAltitude(1))),
            ),
            (Control::Wheel, Some(Worked::Autopilot(AfcsKey::Wheel(-1)))),
        ] {
            assert_eq!(turned(control), expected, "{control:?}");
        }
    }

    #[test]
    fn the_keys_are_where_they_are_on_the_face() {
        let key = |key| Some(Worked::Display(UnitInput::Key(key)));
        let knob = |knob| Some(Worked::Display(UnitInput::Press(knob)));
        let mode = |key| Some(Worked::Autopilot(key));
        for (control, expected) in [
            (Control::LeftInner, knob(Knob::Left)),
            (Control::RightInner, knob(Knob::Right)),
            (Control::DirectTo, key(Key::DirectTo)),
            (Control::Menu, key(Key::Menu)),
            (Control::Back, key(Key::Back)),
            (
                Control::Heading,
                Some(Worked::Select(Select::HeadingToCurrent)),
            ),
            (Control::Autopilot, mode(AfcsKey::Autopilot)),
            (Control::Director, mode(AfcsKey::Director)),
            (Control::HeadingMode, mode(AfcsKey::Heading)),
            (Control::NavMode, mode(AfcsKey::Navigation)),
            (Control::ApproachMode, mode(AfcsKey::Approach)),
            (Control::AltitudeMode, mode(AfcsKey::Altitude)),
            (Control::VerticalSpeedMode, mode(AfcsKey::VerticalSpeed)),
            (Control::VerticalNavMode, mode(AfcsKey::Descent)),
            (Control::AirspeedMode, mode(AfcsKey::Airspeed)),
        ] {
            assert_eq!(pressed(control), expected, "{control:?}");
        }
    }
}
