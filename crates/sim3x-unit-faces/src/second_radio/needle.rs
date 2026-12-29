//! The needle of the course.

use sim_glass::{Canvas, PageCaps, Point, Rect, Theme, pt};
use sim3x_second_radio::{Beyond, CourseView, Ink, Look, Pointer, SCALE_DEG};

use super::{FRAME, RULE, colour};
use crate::faces::bold;

/// The strip with the scale, at the top of the window.
const SCALE: f32 = 20.0;
/// How far from the bar the circles stand, degrees, and how large they are.
const CIRCLES: [f32; 2] = [5.0, 10.0];
const CIRCLE: f32 = 4.0;
/// Half the size of the pointer.
const POINTER: [f32; 2] = [6.0, 8.5];
/// The field of the course.
const FIELD: [f32; 2] = [52.0, 18.0];

/// The needle in its window: the scale, and below it what is received and the course.
pub(super) fn draw(canvas: &mut Canvas<'_>, place: Rect, view: &CourseView) {
    if let Some(pointer) = view.pointer {
        let strip = Rect::new(place.x, place.y, place.w, SCALE);
        scale(canvas, strip, pointer);
    }
    let field = Rect::new(
        place.right() - FIELD[0] - 2.0,
        place.bottom() - FIELD[1] - 1.0,
        FIELD[0],
        FIELD[1],
    );
    if view.look == Look::Framed {
        canvas.rounded(field, 3.0, None, Some((FRAME, Theme::CYAN)));
    }
    let y = field.centre().y;
    let style = bold(PageCaps::LABEL, colour(view.kind.ink)).left();
    canvas.text(pt(place.x + 6.0, y), style, view.kind.value);
    let style = bold(PageCaps::UNIT, colour(Ink::Grey)).right();
    canvas.text(pt(field.x - 4.0, y + 1.0), style, "OBS");
    let ink = colour(view.course.ink);
    let right = field.right() - 6.0;
    canvas.ring(pt(right - 2.0, y - 4.5), 2.0, 1.2, ink);
    let degrees = format!("{:03}", view.course.value.get());
    let style = bold(PageCaps::ROW, ink).right();
    canvas.text_fitted(pt(right - 6.0, y), style, FIELD[0] - 16.0, &degrees);
}

/// The bar of the course with its circles, and the pointer of the aircraft. The ends of the
/// scale are the edges of `place`, so that half of a pointer that is parked there is seen.
pub(super) fn scale(canvas: &mut Canvas<'_>, place: Rect, pointer: Pointer) {
    let middle = place.centre();
    let at = |right: f32| {
        pt(
            middle.x + right * place.w / 2.0 / SCALE_DEG as f32,
            middle.y,
        )
    };
    let side = if pointer.right < 0.0 { -1.0 } else { 1.0 };
    let beyond = pointer.beyond.map(|beyond| (side, beyond));
    for side in [-1.0, 1.0] {
        for (nth, degrees) in CIRCLES.into_iter().enumerate() {
            // What is said of a pointer beyond the scale stands where the inner circle was.
            if nth > 0 || beyond.is_none_or(|(to, _)| to != side) {
                canvas.ring(at(side * degrees), CIRCLE, RULE, Theme::WHITE);
            }
        }
    }
    let bar = Rect::centred(middle, 3.0, 15.0);
    canvas.fill(bar, Theme::WHITE);
    let tip = at(pointer.right as f32);
    let up = if pointer.is_to { -1.0 } else { 1.0 };
    let [wide, tall] = POINTER;
    let shape = [
        pt(tip.x, tip.y + up * tall),
        pt(tip.x + wide, tip.y - up * tall),
        pt(tip.x - wide, tip.y - up * tall),
    ];
    canvas.clipped(place, |canvas| canvas.polygon(&shape, Theme::GREEN));
    if let Some((side, beyond)) = beyond {
        self::beyond(canvas, at(side * CIRCLES[0]), side, beyond);
    }
}

/// An arrow to the side where the aircraft is, and how far away.
fn beyond(canvas: &mut Canvas<'_>, at: Point, side: f32, beyond: Beyond) {
    let green = Theme::GREEN;
    let tip = at.x + side * 20.0;
    let shape = [
        pt(tip, at.y),
        pt(tip - side * 7.0, at.y - 5.0),
        pt(tip - side * 7.0, at.y + 5.0),
    ];
    canvas.polygon(&shape, green);
    canvas.line(
        pt(tip - side * 6.0, at.y),
        pt(tip - side * 12.0, at.y),
        2.0,
        green,
    );
    if let Some(degrees) = beyond.degrees {
        // The number has the room between the arrow and the bar, or beyond the bar and the
        // arrow, whichever side it is.
        let from = tip - side * 14.0;
        let words = format!("{degrees}");
        let style = bold(PageCaps::SMALL, green);
        let wide = canvas.width(style, &words);
        let left = if side < 0.0 { from } else { from - wide - 5.0 };
        canvas.text(pt(left, at.y), style.left(), &words);
        canvas.ring(pt(left + wide + 3.0, at.y - 4.0), 1.8, 1.0, green);
    }
}
