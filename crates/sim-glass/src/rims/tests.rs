//! Whether the rims fit the letters they lie beneath.

use indicate_instrument_glyphs::typeface::{Triangle, tessellate_run};
use indicate_instrument_scene::FaceSlot;

use super::{FIRST, LEAN, RIMS, is_rim};
use crate::{FaceId, Faces};

/// The faces that have rims.
const RIMMED: [FaceId; 2] = [FaceId::Bold, FaceId::Condensed];
/// The height the letters are measured at.
const CAP: f32 = 100.0;
/// How far the straight sides of a rim may lie beside the true ones at that height.
const MISSES: f32 = 1.5;

/// Every character of the faces.
fn characters() -> impl Iterator<Item = char> {
    (' '..='~').chain(['°', '±', '²', '×'])
}

/// The triangles `text` is made of, and how far it goes on.
fn cut(faces: &Faces, slot: FaceSlot, text: &str) -> (Vec<Triangle>, f32) {
    let face = faces.table().face(slot.0);
    let mut triangles = Vec::new();
    let on = tessellate_run(&face, CAP, text, 0.5, |triangle| triangles.push(triangle));
    (triangles, on.unwrap())
}

fn away([x, y]: [f32; 2], triangle: &Triangle) -> f32 {
    let ends = triangle.iter().zip(triangle.iter().cycle().skip(1));
    let mut sides = [0.0_f32; 3];
    let mut nearest = f32::INFINITY;
    for (side, (from, to)) in sides.iter_mut().zip(ends) {
        let along = [to[0] - from[0], to[1] - from[1]];
        let off = [x - from[0], y - from[1]];
        *side = along[0] * off[1] - along[1] * off[0];
        let long = along[0].mul_add(along[0], along[1] * along[1]);
        let share = if long > 0.0 {
            ((off[0] * along[0] + off[1] * along[1]) / long).clamp(0.0, 1.0)
        } else {
            0.0
        };
        nearest = nearest.min((off[0] - share * along[0]).hypot(off[1] - share * along[1]));
    }
    let within = sides.iter().all(|side| *side >= 0.0) || sides.iter().all(|side| *side <= 0.0);
    if within { 0.0 } else { nearest }
}

/// How far `point` is from the nearest of `triangles`.
fn from(point: [f32; 2], triangles: &[Triangle]) -> f32 {
    let away = triangles.iter().map(|triangle| away(point, triangle));
    away.fold(f32::INFINITY, f32::min)
}

fn each_rim() -> impl Iterator<Item = (FaceId, f32, FaceSlot)> {
    let faces = RIMMED.into_iter();
    faces.flat_map(|face| RIMS.map(|width| (face, width, face.rim(width).unwrap()[0])))
}

/// The slots of the letters of a face, and of those that stand on its rims.
fn each_letter() -> [[FaceSlot; 2]; 2] {
    RIMMED.map(|face| [face.slot(), face.rim(0.1).unwrap()[1]])
}

#[test]
fn each_rim_has_a_slot_of_its_own_in_the_order_of_their_widths() {
    let slots: Vec<usize> = each_rim().map(|(.., slot)| usize::from(slot.0)).collect();
    let all: Vec<usize> = (FIRST..LEAN).collect();
    assert_eq!(slots, all);
}

#[test]
fn a_slot_tells_the_face_of_its_letters() {
    for [plain, on_a_rim] in each_letter() {
        assert!(FaceId::in_slot(plain).is_some());
        assert_eq!(FaceId::in_slot(plain), FaceId::in_slot(on_a_rim));
        assert!(!is_rim(plain) && !is_rim(on_a_rim));
    }
    for (_, _, rim) in each_rim() {
        assert!(is_rim(rim) && FaceId::in_slot(rim).is_none());
    }
}

#[test]
fn a_rim_goes_on_as_its_letters_do() {
    let faces = Faces::load().unwrap();
    let rims = each_rim().map(|(face, _, rim)| [face.slot(), rim]);
    for [face, rim] in rims.chain(each_letter()) {
        // Every character beside every other: the pairs that are set closer count too.
        for one in characters() {
            let text: String = characters().flat_map(|other| [one, other]).collect();
            let wide = |slot| cut_width(&faces, slot, &text);
            assert_eq!(wide(rim), wide(face), "{rim:?} {one:?}");
        }
    }
}

fn cut_width(faces: &Faces, slot: FaceSlot, text: &str) -> f32 {
    faces.table().face(slot.0).advance_width(CAP, text).unwrap()
}

/// A dark edge all round, as wide as it says, is what lets a letter read on any ground.
#[test]
fn a_rim_lies_all_round_its_letter_as_wide_as_it_says() {
    let faces = Faces::load().unwrap();
    for (face, width, slot) in each_rim() {
        let wide = width * CAP;
        for ch in characters() {
            let one = String::from(ch);
            let (letter, _) = cut(&faces, face.slot(), &one);
            let (rim, _) = cut(&faces, slot, &one);
            let mut corners: Vec<[f32; 2]> = letter.iter().flatten().copied().collect();
            corners.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
            corners.dedup();
            for [x, y] in corners {
                for step in 0_u8..8 {
                    let (sin, cos) = (f32::from(step) * std::f32::consts::FRAC_PI_4).sin_cos();
                    let reach = wide - MISSES;
                    let short = from([x + reach * cos, y + reach * sin], &rim);
                    assert!(short < 0.5, "{slot:?} {ch:?}: {short} short");
                }
            }
            for corner in rim.iter().flatten() {
                let far = from(*corner, &letter);
                assert!(far < wide + MISSES, "{slot:?} {ch:?}: {far} for {wide}");
            }
        }
    }
}

/// Thousands of them stand on a map at once.
#[test]
fn a_letter_and_its_rim_cost_less_than_the_letter_of_the_face() {
    let faces = Faces::load().unwrap();
    let text: String = characters().collect();
    for (face, width, rim) in each_rim() {
        let [_, lean] = face.rim(width).unwrap();
        let slots = [face.slot(), rim, lean];
        let [letters, rim, lean] = slots.map(|slot| cut(&faces, slot, &text).0.len());
        assert!((rim + lean) * 2 < letters, "{rim} and {lean} for {letters}");
    }
}

#[test]
fn whatever_width_is_asked_for_there_is_a_rim_near_it() {
    let mut share = RIMS[0];
    while share < RIMS[RIMS.len() - 1] {
        let [slot, _] = FaceId::Bold.rim(share).unwrap();
        let has = RIMS[usize::from(slot.0) - FIRST];
        assert!((has / share - 1.0).abs() < 0.1, "{has} for {share}");
        share += 0.001;
    }
}
/// The letters on the rims are read, not only seen: they are the face's own.
#[test]
fn the_letters_on_a_rim_have_the_shape_of_the_face() {
    /// Half a percent of a capital, and as much again for the curves of both.
    const NEAR: f32 = 1.2;
    let faces = Faces::load().unwrap();
    for [face, lean] in each_letter() {
        for ch in characters().filter(|ch| *ch != ' ') {
            let one = String::from(ch);
            let [letter, lean] = [face, lean].map(|slot| cut(&faces, slot, &one).0);
            let heads_and_feet = (-30_i16..=130).step_by(6);
            let across = |y: i16| (-4_i16..=110).step_by(5).map(move |x| [x, y]);
            for [x, y] in heads_and_feet.flat_map(across) {
                let at = [f32::from(x) + 0.37, 0.41 - f32::from(y)];
                let [one, other] = [&letter, &lean].map(|triangles| from(at, triangles));
                assert!((one - other).abs() < NEAR, "{ch:?} {at:?}: {one} {other}");
            }
            for corner in letter.iter().flatten() {
                assert!(from(*corner, &lean) < NEAR, "{ch:?} {corner:?}");
            }
        }
    }
}
