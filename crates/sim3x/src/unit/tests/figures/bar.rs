//! How the bar beneath a page names the pages.

use sim_glass::{Rect, Rgba8, Theme};

use super::super::album::show_page;
use super::super::crew::Crew;
use super::super::ink::Ink;
use super::super::painted::Shape;
use crate::unit::act::Page;

const BAR: Rect = Rect::new(720.0, 712.0, 560.0, 34.0);
/// The ground of the present name at its upper edge.
const LIT: Rgba8 = Rgba8::rgb(2, 196, 253);

/// Where the line round the names begins and ends, the arrows in it, and the names whose
/// middle is in it.
fn list(crew: &Crew) -> ([f32; 2], usize, Vec<String>) {
    let marks = crew.painted_in(BAR, Theme::FOCUS);
    let line = marks
        .iter()
        .find(|mark| mark.shape == Shape::Outline)
        .unwrap();
    let least = line.at.iter().fold(f32::MAX, |least, at| least.min(at.x));
    let most = line.at.iter().fold(f32::MIN, |most, at| most.max(at.x));
    let frame = Rect::new(least, BAR.y, most - least, BAR.h);
    let ink = Ink::of(crew.frame());
    let arrows = ink
        .fills
        .iter()
        .filter(|fill| fill.corners == 3 && frame.contains(fill.at));
    let names = ink.words_in(frame).map(|word| word.text.clone()).collect();
    ([least - BAR.x, most - BAR.x], arrows.count(), names)
}

/// Pages 153, 218, 222, 230 and 274: the names take 375 pixels at the most, with the line round
/// them. Where there are more they move beneath an arrow at each end, so that the present one
/// ends 114 pixels before the end while the list goes on that far.
#[test]
fn the_names_of_the_pages_move_in_the_room_of_the_figures() {
    let mut crew = Crew::aboard();
    use super::super::checklists::{file, insert, ours};
    insert(&mut crew, file(&ours()));
    for (page, arrows, last) in [
        (Page::Map, 1, "Info"),
        (Page::Waypoint, 1, "Info"),
        (Page::Traffic, 2, "Eng"),
        (Page::Engine, 1, "Chk"),
        (Page::Checklists, 1, "Chk"),
    ] {
        show_page(&mut crew, page);
        let ([from, to], found, names) = list(&crew);
        assert!(
            (from - 184.0).abs() < 1.5 && (to - 559.0).abs() < 1.5,
            "{page:?}: {from} {to}"
        );
        assert_eq!(found, arrows, "{page:?}: {names:?}");
        assert!(names.iter().any(|name| name == last), "{page:?}: {names:?}");
        if arrows == 2 {
            let ink = Ink::of(crew.frame());
            let lit = ink.fills.iter().find(|fill| fill.colour == LIT);
            let right = lit.unwrap().over.right() - BAR.x;
            assert!((to - right - 114.0).abs() < 1.5, "{page:?}: {right}");
        }
    }
}
