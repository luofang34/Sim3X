//! The field over a keypad or a keyboard (190-01004-03 Rev. P).

use sim_glass::{Rect, Theme};
use sim3x_navigator::{
    Amount, HomeKey, KeySet, PageView, PlanPageView, PlanTouch, Screen, SubKey, SystemKey, Touch,
    UtilityKey, UtilityTouch, WaypointKey,
};

use super::bench::Bench;
use super::planning::{planning, press, then};
use super::walk::pages;
use super::{Ink, faces};

/// What is lettered in the field, and for each sign of it whether it is typed (`t`), left dark
/// because the crew did not type it (`d`), or lit (`l`).
pub(super) fn entered(bench: &Bench) -> (String, String) {
    let ink = Ink::as_lettered(&bench.picture(&mut faces()));
    let is_field = |over: &Rect| over.w > 100.0 && over.h >= 30.0;
    let mut fields = ink
        .fills
        .iter()
        .filter(|it| it.colour == Theme::EDGE_WITHIN);
    let field = fields.find(|it| is_field(&it.over)).expect("a field").over;
    let holds = |outer: Rect, inner: Rect| {
        let at = inner.centre();
        (outer.x..outer.right()).contains(&at.x) && (outer.y..outer.bottom()).contains(&at.y)
    };
    let lit = ink.fills.iter().filter(|it| it.colour == Theme::CYAN);
    let grounds: Vec<Rect> = lit
        .map(|it| it.over)
        .filter(|it| holds(field, *it))
        .collect();
    let mut words: Vec<_> = ink
        .words
        .iter()
        .filter(|it| holds(field, it.over))
        .collect();
    words.sort_by(|one, next| one.over.x.total_cmp(&next.over.x));
    let mut marks = String::new();
    for word in &words {
        let is_lit = grounds.iter().any(|it| holds(*it, word.over));
        let mark = match word.colour {
            Theme::CYAN => 't',
            Theme::BENEATH => 'd',
            Theme::BLACK => 'l',
            colour => panic!("{colour:?}"),
        };
        assert_eq!(is_lit, mark == 'l', "{:?}", word.text);
        let inside = field.inset(2.0);
        let over = word.over;
        assert!(
            over.x >= inside.x && over.right() <= inside.right(),
            "{over:?}"
        );
        marks.extend(word.text.chars().map(|_| mark));
    }
    (words.iter().map(|it| it.text.as_str()).collect(), marks)
}

pub(super) fn shows(bench: &Bench, words: &str, marks: &str) {
    assert_eq!(entered(bench), (words.to_owned(), marks.to_owned()));
}

fn typed(bench: &mut Bench, digits: &[u8]) {
    for digit in digits {
        press(bench, Touch::Digit(*digit));
    }
}

fn setup(touches: &[Touch]) -> Bench {
    let system = [
        Touch::Home(HomeKey::System),
        Touch::System(SystemKey::Setup),
    ];
    then(then(Bench::new(), &system), touches)
}

// Fig. 15-27.
#[test]
fn a_length_has_five_places_of_which_the_last_is_lit() {
    let length = Touch::Amount(Amount::RunwayLength);
    let mut bench = setup(&[Touch::Sub(SubKey::NearestAirport), length]);
    shows(&bench, "00000 FT", "ddddlttt");
    typed(&mut bench, &[3]);
    shows(&bench, "00003 FT", "ddddlttt");
    typed(&mut bench, &[0, 0, 0]);
    shows(&bench, "03000 FT", "dtttlttt");
    press(&mut bench, Touch::Erase);
    typed(&mut bench, &[0, 0]);
    press(&mut bench, Touch::Enter);
    press(&mut bench, length);
    shows(&bench, "30000 FT", "llllllll");
    for _ in 0..2 {
        press(&mut bench, Touch::Erase);
    }
    shows(&bench, "00000 FT", "ddddlttt");
    typed(&mut bench, &[0, 3, 0, 0, 0]);
    shows(&bench, "03000 FT", "ttttlttt");
}

// Fig. 15-36.
#[test]
fn a_distance_has_a_figure_after_its_point() {
    let system = [
        Touch::Home(HomeKey::System),
        Touch::System(SystemKey::Alerts),
    ];
    let proximity = Touch::Amount(Amount::Proximity);
    let mut bench = then(then(Bench::new(), &system), &[proximity]);
    typed(&mut bench, &[9]);
    shows(&bench, "09.0 NM", "dlddttt");
    press(&mut bench, Touch::Enter);
    press(&mut bench, proximity);
    shows(&bench, "09.0 NM", "lllllll");
    typed(&mut bench, &[9]);
    press(&mut bench, Touch::Point);
    typed(&mut bench, &[5]);
    shows(&bench, "09.5 NM", "dttlttt");
}

// Fig. 4-16.
#[test]
fn before_the_first_figure_zeros_show_the_places() {
    let along = PlanTouch::Waypoint(WaypointKey::AlongTrack);
    let touches = [PlanTouch::Point(1), along].map(Touch::Plan);
    shows(&then(planning(), &touches), "-000 NM", "tddlttt");
}

// Assumed after fig. 14-18, where a time stands with its colon.
#[test]
fn the_figures_of_a_time_stand_in_pairs() {
    let utilities = Touch::Home(HomeKey::Utilities);
    let timers = Touch::Utility(UtilityTouch::Key(UtilityKey::Timers));
    let preset = Touch::Utility(UtilityTouch::Preset);
    let mut bench = then(Bench::new(), &[utilities, timers, preset]);
    typed(&mut bench, &[1, 3, 0]);
    shows(&bench, "00:01:30", "ddddtttl");
}

// Unlike that of another number: a time of nought is midnight, or no offset from it.
#[test]
fn nought_is_a_time_that_was_there_before() {
    let offset = Touch::Amount(Amount::LocalOffset);
    let mut bench = setup(&[Touch::Sub(SubKey::DateTime), offset]);
    shows(&bench, "+00:00", "llllll");
    typed(&mut bench, &[7]);
    shows(&bench, "+00:07", "tddddl");
}

// Fig. 3-5 and 3-22.
#[test]
fn a_frequency_is_typed_from_its_left_end() {
    let mut bench = then(Bench::new(), &[Touch::StandbyWindow]);
    let (_, marks) = entered(&bench);
    assert!(marks.chars().all(|mark| mark == 'l'), "{marks}");
    for (digit, marks) in [
        (1, "lddddd"),
        (2, "tldddd"),
        (3, "ttlddd"),
        (4, "ttttld"),
        (5, "tttttl"),
    ] {
        typed(&mut bench, &[digit]);
        assert_eq!(entered(&bench).1, marks);
    }
    assert_eq!(entered(&bench).0, "123.45");
    press(&mut bench, Touch::Erase);
    assert_eq!(entered(&bench).1, "ttttld");
}

// Fig. 1-26 to 1-28, 3-21, 7-25 and 14-29.
#[test]
fn a_name_is_followed_by_a_lit_place_and_the_ones_that_are_left() {
    let first = |keys: &KeySet| keys.keys.chars().next().unwrap();
    let mut seen = [0_u32; 2];
    for (name, mut bench) in pages() {
        let Some(Screen::Page(view)) = bench.unit.screen() else {
            continue;
        };
        let (places, sign) = match view.page {
            PageView::OwnName(page) => (8, first(&page.keys)),
            PageView::Planning(PlanPageView::Ident(page)) => (6, first(&page.keys)),
            _ => continue,
        };
        seen[usize::from(places == 8)] += 1;
        let empty = "_".repeat(places);
        for _ in 0..places {
            press(&mut bench, Touch::Erase);
        }
        shows(&bench, &empty, &format!("l{}", "t".repeat(places - 1)));
        press(&mut bench, Touch::Sign(sign));
        let (words, marks) = entered(&bench);
        assert!(
            words.starts_with(sign) && words.len() == places,
            "{name}: {words}"
        );
        assert!(marks.starts_with("tl"), "{name}: {words} {marks}");
        assert_eq!(marks.matches('l').count(), 1, "{name}");
    }
    assert!(seen.iter().all(|count| *count > 0), "{seen:?}");
}

#[test]
fn an_identifier_that_nobody_typed_yet_has_all_of_its_places_lit() {
    let mut bench = planning();
    for _ in 0..7 {
        press(&mut bench, Touch::Down);
    }
    press(&mut bench, Touch::Plan(PlanTouch::Add));
    shows(&bench, "______", "llllll");
}
