//! The look of the face.

use std::f32::consts::TAU;

use sim_glass::{Canvas, FaceId, Knob, LayerId, Point, Rect, Rgba8, Text, polar, pt};

use crate::unit::Key;
use crate::unit::style::flash;
use sim3x_avionics::suite::afcs::{Afcs, AfcsKey, Lateral, Vertical};

use super::layout::{
    CARD, CONTROLLER, CREDITS, DISCONNECT, DISPLAY, GLIDE, Grip, HANDS, INNER_RADIUS, KEYS,
    MODE_KEYS, NAME, OUTER_RADIUS, PARTED_AT, SCREEN, SELECTOR_RADIUS, SELECTORS, TRIM, WHEEL,
    key_rect, knob_centre, mode_key_rect,
};
use super::{DETENTS, Face};

const CASE: Rgba8 = Rgba8::rgb(37, 39, 42);
const CASE_DARK: Rgba8 = Rgba8::rgb(26, 27, 30);
const CASE_EDGE: Rgba8 = Rgba8::rgb(66, 69, 73);
const GROOVE: Rgba8 = Rgba8::rgb(8, 9, 10);
const CAP: Rgba8 = Rgba8::rgb(52, 55, 59);
const CAP_PRESSED: Rgba8 = Rgba8::rgb(30, 32, 35);
const CAP_EDGE: Rgba8 = Rgba8::rgb(92, 96, 101);
const LETTERS: Rgba8 = Rgba8::rgb(226, 229, 232);
const DIM: Rgba8 = Rgba8::rgb(74, 78, 82);
const CREDIT: Rgba8 = Rgba8::rgb(150, 154, 158);
const RIDGE: Rgba8 = Rgba8::rgb(88, 92, 97);
const LIGHT: Rgba8 = Rgba8::rgb(246, 250, 246);
/// The ring of the key that levels the aircraft, to be found at a glance.
const RING: Rgba8 = Rgba8::rgb(0, 160, 223);
const RED: Rgba8 = Rgba8::rgb(176, 28, 24);
const RED_PRESSED: Rgba8 = Rgba8::rgb(110, 16, 14);
const RED_EDGE: Rgba8 = Rgba8::rgb(222, 92, 82);

/// Everything the picture of the face depends on.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Look {
    lit: [bool; MODE_KEYS.len()],
    pressed: Vec<Grip>,
    turned: [[i32; 2]; 2],
    selected: [i32; 2],
    credit: String,
    glide_switch: bool,
    controller: bool,
}

impl Look {
    pub(super) fn of(face: &Face, afcs: &Afcs) -> Self {
        Self {
            lit: MODE_KEYS.map(|(key, _, _)| lit(key, afcs)),
            pressed: face
                .fingers
                .iter()
                .map(|finger| finger.grip)
                .filter(|grip| !matches!(grip, Grip::Screen | Grip::Case))
                .collect(),
            turned: face.turned,
            selected: face.selected,
            credit: face.credit.clone(),
            glide_switch: face.glide_switch,
            controller: face.controller,
        }
    }

    /// Whether the light beside the controller's button `index` is on.
    #[cfg(test)]
    pub(super) fn lit(&self, index: usize) -> bool {
        self.lit[index]
    }

    fn pressed(&self, grip: Grip) -> bool {
        self.pressed.contains(&grip)
    }
}

/// Whether the light beside a button of the controller is on: its mode flies or is armed.
/// A mode that lost its source flashes.
fn lit(key: AfcsKey, afcs: &Afcs) -> bool {
    lost_for_s(key, afcs).map_or_else(|| works(key, afcs), flash)
}

/// How long the mode of a button still flashes because it lost its source, seconds.
fn lost_for_s(key: AfcsKey, afcs: &Afcs) -> Option<f64> {
    let flashing = &afcs.flashing;
    let lateral = flashing
        .lost_lateral
        .map(|(mode, left_s)| (mode.key(), left_s));
    let vertical = flashing
        .lost_vertical
        .map(|(mode, left_s)| (mode.key(), left_s));
    let of_key = [lateral, vertical]
        .into_iter()
        .flatten()
        .find(|(lost, _)| *lost == Some(key));
    of_key.map(|(_, left_s)| left_s)
}

fn works(key: AfcsKey, afcs: &Afcs) -> bool {
    let lateral = |modes: &[Lateral]| {
        afcs.director
            && (modes.contains(&afcs.lateral)
                || afcs
                    .lateral_armed
                    .is_some_and(|armed| modes.contains(&armed)))
    };
    let vertical = |modes: &[Vertical]| {
        afcs.director
            && (modes.contains(&afcs.vertical)
                || afcs.vertical_armed().any(|armed| modes.contains(&armed)))
    };
    let on_glidepath = || vertical(&[Vertical::Glidepath, Vertical::Glideslope]);
    match key {
        AfcsKey::Autopilot => afcs.engaged,
        AfcsKey::Director => afcs.director,
        AfcsKey::Level => afcs.director && afcs.lateral == Lateral::Level,
        AfcsKey::Heading => afcs.director && afcs.lateral == Lateral::Heading,
        AfcsKey::Track => afcs.director && afcs.lateral == Lateral::Track,
        AfcsKey::Nav => {
            let courses = [
                Lateral::Gps,
                Lateral::Vor,
                Lateral::Localizer,
                Lateral::BackCourse,
            ];
            !on_glidepath() && lateral(&courses)
        }
        AfcsKey::Approach => on_glidepath(),
        AfcsKey::Altitude => afcs.director && afcs.vertical == Vertical::Altitude,
        AfcsKey::VerticalSpeed => afcs.director && afcs.vertical == Vertical::VerticalSpeed,
        AfcsKey::Airspeed => {
            afcs.director && matches!(afcs.vertical, Vertical::Airspeed | Vertical::Glide)
        }
        AfcsKey::VerticalNav => vertical(&[Vertical::Profile]),
        AfcsKey::TakeoffGoAround => {
            afcs.director && matches!(afcs.lateral, Lateral::Takeoff | Lateral::GoAround)
        }
        _ => false,
    }
}

pub(super) fn face(canvas: &mut Canvas<'_>, look: &Look) {
    canvas.layer(LayerId::Annunciation);
    if look.controller {
        controller(canvas, look);
    } else if look.glide_switch {
        case(canvas, HANDS);
        glide_switch(canvas, look);
    }
    case(canvas, DISPLAY);
    canvas.rounded(
        SCREEN.inset(-7.0),
        8.0,
        Some(GROOVE),
        Some((1.5, CASE_EDGE)),
    );
    canvas.fill(SCREEN, Rgba8::rgb(0, 0, 0));
    for (key, name, middle) in KEYS {
        let place = key_rect(middle);
        let pressed = look.pressed(Grip::Key(key));
        cap(canvas, place, pressed);
        if key == Key::DirectTo {
            direct_to(canvas, place.centre());
        } else {
            canvas.text(place.centre(), lettering(25.0), name);
        }
    }
    canvas.rounded(
        CARD.inset(-5.0),
        6.0,
        Some(CASE_DARK),
        Some((1.0, CASE_EDGE)),
    );
    canvas.rounded(CARD, 4.0, Some(GROOVE), None);
    canvas.text(NAME, lettering(20.0).coloured(DIM), "SIM3X");
    let credit = Text::new(FaceId::Condensed, 12.0, CREDIT);
    canvas.text(CREDITS, credit, &look.credit);
    knob(canvas, look, Knob::Left);
    knob(canvas, look, Knob::Right);
}

const fn lettering(size: f32) -> Text {
    Text::new(FaceId::Bold, size, LETTERS)
}

/// A case with a rounded edge that catches the light from above.
fn case(canvas: &mut Canvas<'_>, r: Rect) {
    canvas.rounded(r, 22.0, Some(CASE), Some((2.0, CASE_EDGE)));
    canvas.rounded(r.inset(9.0), 16.0, None, Some((1.5, CASE_DARK)));
}

fn cap(canvas: &mut Canvas<'_>, r: Rect, pressed: bool) {
    canvas.rounded(r.inset(-4.0), 13.0, Some(GROOVE), None);
    let fill = if pressed { CAP_PRESSED } else { CAP };
    canvas.rounded(r, 10.0, Some(fill), Some((1.5, CAP_EDGE)));
}

fn controller(canvas: &mut Canvas<'_>, look: &Look) {
    case(canvas, CONTROLLER);
    case(canvas, HANDS);
    for x in PARTED_AT {
        let ends = [CONTROLLER.y + 14.0, CONTROLLER.bottom() - 14.0];
        let [from, to] = ends.map(|y| pt(x, y));
        canvas.line(from, to, 2.0, LETTERS);
    }
    for ((key, name, middle), lit) in MODE_KEYS.iter().zip(look.lit) {
        let place = mode_key_rect(*middle);
        cap(canvas, place, look.pressed(Grip::Mode(*key)));
        match key {
            AfcsKey::Autopilot => {
                canvas.rounded(place.inset(5.0), 4.0, None, Some((2.0, LETTERS)));
            }
            AfcsKey::Level => canvas.rounded(place, 10.0, None, Some((7.0, RING))),
            _ => {}
        }
        canvas.text(*middle, lettering(21.0), name);
        // The light points at its key.
        let (x, y) = (place.x - 7.0, middle.y);
        let light = if lit { LIGHT } else { CASE_DARK };
        canvas.polygon(
            &[pt(x - 9.0, y - 8.0), pt(x, y), pt(x - 9.0, y + 8.0)],
            light,
        );
    }
    for ((_, name, centre), detents) in SELECTORS.iter().zip(look.selected) {
        canvas.text(pt(centre.x, 16.0), lettering(13.0), name);
        canvas.disc(*centre, SELECTOR_RADIUS + 4.0, GROOVE);
        canvas.disc(*centre, SELECTOR_RADIUS, CAP);
        canvas.ring(*centre, SELECTOR_RADIUS, 1.5, CAP_EDGE);
        let grip = [SELECTOR_RADIUS - 9.0, SELECTOR_RADIUS - 2.0];
        ridges(canvas, *centre, grip, 18, detents as f32 / DETENTS * TAU);
        canvas.disc(*centre, SELECTOR_RADIUS - 12.0, CASE);
        canvas.text(pt(centre.x, 106.0), lettering(11.0), "PUSH SYNC");
    }
    wheel(canvas, look.pressed(Grip::Wheel));
    hands(canvas, look);
}

/// The disconnect button and the trim switch of the yoke, and the switch of the glide.
fn hands(canvas: &mut Canvas<'_>, look: &Look) {
    let pressed = look.pressed(Grip::Disconnect);
    canvas.rounded(DISCONNECT.inset(-4.0), 15.0, Some(GROOVE), None);
    let fill = if pressed { RED_PRESSED } else { RED };
    canvas.rounded(DISCONNECT, 12.0, Some(fill), Some((1.5, RED_EDGE)));
    let middle = DISCONNECT.centre();
    canvas.text(middle, lettering(17.0), "AP DISC");
    canvas.text(pt(middle.x, 94.0), lettering(12.0), "TRIM");
    for (toward, name, half) in TRIM {
        cap(canvas, half, look.pressed(Grip::Trim(toward)));
        canvas.text(half.centre(), lettering(16.0), name);
    }
    if look.glide_switch {
        glide_switch(canvas, look);
    }
}

fn glide_switch(canvas: &mut Canvas<'_>, look: &Look) {
    cap(canvas, GLIDE, look.pressed(Grip::Glide));
    canvas.text(GLIDE.centre(), lettering(17.0), "GLIDE");
}

/// The wheel, seen on its edge, with where it takes the nose as it is rolled.
fn wheel(canvas: &mut Canvas<'_>, pressed: bool) {
    canvas.rounded(WHEEL.inset(-4.0), 8.0, Some(GROOVE), None);
    canvas.rounded(WHEEL, 6.0, Some(CASE_DARK), Some((1.0, CAP_EDGE)));
    let ridge = if pressed { CAP_EDGE } else { RIDGE };
    for step in 1..10_u8 {
        // The ridges close up toward the edges, where the wheel curves away.
        let turned = (f32::from(step) / 10.0) * std::f32::consts::PI;
        let y = WHEEL.centre().y - turned.cos() * (WHEEL.h / 2.0 - 4.0);
        canvas.line(pt(WHEEL.x + 6.0, y), pt(WHEEL.right() - 6.0, y), 2.0, ridge);
    }
    let x = WHEEL.x - 28.0;
    let [upper, lower] = [WHEEL.y + 6.0, WHEEL.bottom() - 6.0];
    canvas.text(pt(x, upper), lettering(15.0), "DN");
    canvas.text(pt(x, lower), lettering(15.0), "UP");
    let [from, to] = [upper + 12.0, lower - 12.0];
    canvas.line(pt(x, from + 6.0), pt(x, to - 6.0), 2.0, LETTERS);
    for (tip, back) in [(from, 9.0), (to, -9.0)] {
        let barbs = [-5.0, 5.0].map(|aside| pt(x + aside, tip + back));
        canvas.polygon(&[pt(x, tip), barbs[0], barbs[1]], LETTERS);
    }
}

fn knob(canvas: &mut Canvas<'_>, look: &Look, knob: Knob) {
    let centre = knob_centre(knob);
    let rings = look.turned.get(knob as usize).copied().unwrap_or_default();
    let [outer, inner] = rings.map(|detents| detents as f32 / DETENTS * TAU);
    canvas.disc(centre, OUTER_RADIUS + 5.0, GROOVE);
    canvas.disc(centre, OUTER_RADIUS, CAP);
    canvas.ring(centre, OUTER_RADIUS, 1.5, CAP_EDGE);
    ridges(
        canvas,
        centre,
        [INNER_RADIUS + 11.0, OUTER_RADIUS - 3.0],
        24,
        outer,
    );
    canvas.disc(centre, INNER_RADIUS + 3.0, GROOVE);
    canvas.disc(centre, INNER_RADIUS, CAP);
    canvas.ring(centre, INNER_RADIUS, 1.5, CAP_EDGE);
    ridges(
        canvas,
        centre,
        [INNER_RADIUS - 11.0, INNER_RADIUS - 3.0],
        16,
        inner,
    );
    canvas.disc(centre, INNER_RADIUS - 14.0, CASE);
}

/// The grip of a ring, turned with it.
fn ridges(canvas: &mut Canvas<'_>, centre: Point, [from, to]: [f32; 2], count: u8, turned: f32) {
    for ridge in 0..count {
        let angle = turned + f32::from(ridge) / f32::from(count) * TAU;
        let (inside, outside) = (polar(centre, from, angle), polar(centre, to, angle));
        canvas.line(inside, outside, 3.0, RIDGE);
    }
}

/// The arrow through a D that stands for direct-to.
fn direct_to(canvas: &mut Canvas<'_>, at: Point) {
    canvas.text(at, lettering(32.0), "D");
    canvas.line(pt(at.x - 28.0, at.y), pt(at.x + 20.0, at.y), 3.0, LETTERS);
    let tip = at.x + 32.0;
    canvas.polygon(
        &[
            pt(tip, at.y),
            pt(tip - 13.0, at.y - 7.0),
            pt(tip - 13.0, at.y + 7.0),
        ],
        LETTERS,
    );
}
