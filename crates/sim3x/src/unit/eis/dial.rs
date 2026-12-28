//! A round gauge of the strip.

use sim_glass::{Canvas, GroupId, Lost, PageCaps, Point, Rect, Theme, polar, pt};

use super::super::style::bold;
use super::scale;
use super::shown::Shown;

/// Its radius, and how far down its part of the strip its middle is.
const RADIUS: f32 = 69.5;
const DOWN: f32 = 79.5;
/// Where its scale begins, clockwise from up, and how far it reaches.
const START: f32 = -145.0;
const SWEEP: f32 = 243.0;
/// How far the plate beneath its letters reaches past them: to their left, up from the middle
/// of the name, to their right, and down from the middle of the figure.
const PLATE: [f32; 4] = [3.0, 9.0, 2.0, 11.5];

/// A ring with the bands of `shown` inside, a needle, the name and the figure. The middle is
/// `across` its part of the strip, `place`.
pub(super) fn draw(c: &mut Canvas<'_>, place: Rect, across: f32, shown: &Shown<'_>, now_s: f64) {
    let centre = pt(place.x + across, place.y + DOWN);
    let gauge = shown.gauge;
    let angle = |v: f64| (START + SWEEP * gauge.fraction(v) as f32).to_radians();
    scale::dial(c, centre, RADIUS, gauge, angle);
    let corner = pt(centre.x + RADIUS, centre.y + 21.0);
    let named = bold(PageCaps::LABEL, Theme::WHITE).right();
    let (Some(value), Some(figure)) = (shown.value, shown.figure()) else {
        let side = RADIUS * 2.0 + 2.0;
        c.lost(Rect::centred(centre, side, side), Lost::GAUGE, |c| {
            scale::dial(c, centre, RADIUS, gauge, angle);
        });
        c.text(pt(corner.x - 3.0, corner.y), named, shown.name);
        return;
    };
    let letters = shown.letters(now_s);
    let valued = bold(PageCaps::VALUE, letters.ink).right();
    let below = pt(corner.x + 0.5, centre.y + 42.0);
    if let Some(colour) = letters.plate {
        let wide = c.width(named, shown.name).max(c.width(valued, &figure));
        let [left, up, right, down] = PLATE;
        let top = corner.y - up;
        let plate = Rect::new(
            corner.x - wide - left,
            top,
            wide + left + right,
            below.y + down - top,
        );
        c.fill(plate, colour);
    }
    c.text(corner, named.coloured(letters.ink), shown.name);
    needle(c, centre, angle(value));
    c.text(below, valued.of(GroupId::Engine), &figure);
}

fn needle(c: &mut Canvas<'_>, centre: Point, to: f32) {
    let end = polar(centre, RADIUS - 6.5, to);
    let beside = |from: Point, far: f32| polar(from, far, to + std::f32::consts::FRAC_PI_2);
    let corners = [
        beside(end, 0.6),
        beside(centre, 4.2),
        beside(centre, -4.2),
        beside(end, -0.6),
    ];
    c.polygon(&corners, Theme::WHITE);
    c.disc(centre, 4.2, Theme::WHITE);
}
