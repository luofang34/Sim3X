//! A part of the screen that cannot be drawn, and the rest that can.

use sim_glass::{HitRegion, Point, Rect, Theme, UnitFrame, UnitInput, pt};

use super::crew::Crew;
use super::ink::Ink;
use crate::unit::act::{Act, MapAct, Page, Popup};
use crate::unit::painter::SCREEN;
use crate::unit::screen::panes;
use crate::unit::{Key, page};

/// The next picture, which may have crossed out parts.
fn next(crew: &mut Crew) -> UnitFrame {
    let Crew {
        unit, flier, now, ..
    } = crew;
    unit.draw(&flier.suite, &flier.world, *now).unwrap()
}

/// Whether a red cross goes from corner to corner of `pane`.
pub(super) fn crossed(frame: &UnitFrame, pane: Rect) -> bool {
    cross(&Ink::of(frame), pane).is_some()
}

/// Between which corners the cross over the map at `rect` goes. On a page they are where the
/// guide's picture has them, which shows a map 290 of its pixels wide.
pub(super) fn ends(rect: Rect) -> Rect {
    if rect.w < 400.0 {
        return rect.inset(6.0);
    }
    let pixel = rect.w / 290.0;
    let [beside, above, foot] = [8.1, 8.8, 18.3].map(|pixels| pixels * pixel);
    let high = rect.h - above - foot;
    Rect::new(rect.x + beside, rect.y + above, rect.w - 2.0 * beside, high)
}

/// The two lines of the red cross from corner to corner of `pane`, by their places among the
/// lines of `ink`.
pub(super) fn cross(ink: &Ink, pane: Rect) -> Option<[usize; 2]> {
    let near = |a: Point, b: Point| (a.x - b.x).abs() < 12.0 && (a.y - b.y).abs() < 12.0;
    let between = |from: Point, to: Point| {
        ink.lines.iter().position(|line| {
            let ends = line.points.first().zip(line.points.last());
            let goes = ends.is_some_and(|(first, last)| near(*first, from) && near(*last, to));
            goes && line.colour == Theme::RED
        })
    };
    let (left, right) = (pane.x, pane.right());
    Some([
        between(pt(left, pane.y), pt(right, pane.bottom()))?,
        between(pt(right, pane.y), pt(left, pane.bottom()))?,
    ])
}

/// Whether the keys that zoom the map of a page lie over `lines` of the frame `crew` last saw.
pub(super) fn keys_lie_over(crew: &Crew, lines: [usize; 2]) -> bool {
    let ink = Ink::of(crew.frame());
    [1, -1].into_iter().all(|steps| {
        let key = crew.place(|act| *act == Act::Map(MapAct::Zoom(steps)));
        let key = key.unwrap();
        let mut discs = ink.fills.iter().filter(|fill| {
            let off = (fill.at.x - key.x).hypot(fill.at.y - key.y);
            fill.corners == 0 && off < 1.0
        });
        let first = discs.next().unwrap();
        lines.iter().all(|line| *line < first.lines_before)
    })
}

#[test]
fn a_page_that_cannot_be_drawn_is_crossed_out_and_the_rest_goes_on() {
    let mut crew = Crew::aboard();
    let area = panes(&crew.flier.suite, true).page.unwrap();
    let body = area.split_bottom(page::BAR_H).0;
    let mut endless = crew.flier.world.more.first().unwrap().clone();
    endless.ident = "X".repeat(400_000);
    crew.unit.state.looked_up = Some(endless);
    crew.unit.state.page = Page::Waypoint;
    let frame = next(&mut crew);
    let refused = crew.unit.refused().unwrap();
    assert!(crossed(&frame, body.inset(12.6)), "{refused}");
    let ink = Ink::of(&frame);
    assert!(!ink.words.is_empty(), "the instruments go on");
    assert!(!crossed(&frame, SCREEN.inset(12.6)));
    let in_page = |hit: &HitRegion<Act>| body.contains(hit.rect.centre());
    let pressed = crew.unit.hits.iter().any(in_page);
    assert!(!pressed, "nothing unseen can be pressed");
    assert!(crew.offers(|act| *act == Act::Open(Popup::SelectPage)));
}

#[test]
fn a_display_that_is_out_of_order_takes_only_its_keys() {
    let mut crew = Crew::aboard();
    let frame = crew.unit.out_of_order().unwrap();
    assert!(crossed(&frame, SCREEN.inset(12.6)));
    let Crew {
        unit, flier, now, ..
    } = &mut crew;
    let turn = UnitInput::Turn {
        knob: sim_glass::Knob::Left,
        ring: sim_glass::KnobRing::Outer,
        detents: 3,
    };
    assert!(
        unit.handle(&turn, &flier.suite, &flier.world, *now)
            .is_empty()
    );
    let nearest = UnitInput::Key(Key::Nearest);
    unit.handle(&nearest, &flier.suite, &flier.world, *now);
    assert!(matches!(unit.state.page, Page::Nearest(_)), "a way out");
    let frame = next(&mut crew);
    assert!(!crossed(&frame, SCREEN.inset(12.6)));
    let Crew {
        unit, flier, now, ..
    } = &mut crew;
    assert!(
        !unit
            .handle(&turn, &flier.suite, &flier.world, *now)
            .is_empty()
    );
}
