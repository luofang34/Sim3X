//! The page with the guidance (190-01004-03 Rev. P, sec. 1.11, 8.4 and 8.5).

use sim_glass::{Rect, Rgba8, Theme};
use sim3x_lines::Direction;
use sim3x_navigator::{
    ApproachFix, CourseBy, CourseSource, FieldTab, GuidanceTouch, GuidanceView, HomeKey, Leg,
    LegBegin, LegCourse, LegPoint, Sequence, Stop, ToFrom, Touch,
};

use super::super::ink::{Ink, Shape};
use super::bench::Bench;
use super::entered::shows;
use super::planning::press;
use super::route::{leg, text};
use super::{PageView, Shots, ink, touched};

/// The bench on `leg` with the page on its screen.
fn guided(leg: Leg) -> Bench {
    let mut bench = Bench::new();
    bench.inputs.leg = Some(leg);
    bench.wait(0.25);
    press(&mut bench, Touch::Home(HomeKey::DefaultNavigation));
    bench
}

/// To the final approach fix, as in fig. 8-48.
fn on_approach() -> Leg {
    let point = |ident, fix| LegPoint {
        ident: text(ident),
        fix: Some(fix),
        course: None,
    };
    Leg {
        to: point("KEYCY", ApproachFix::Final),
        next: Some(point("RW27", ApproachFix::MissedPoint)),
        ..leg()
    }
}

/// On a heading until the aircraft is so high.
fn on_heading() -> Leg {
    let course = LegCourse {
        by: CourseBy::Heading,
        direction: Direction::new(271.0).unwrap(),
        is_all: false,
    };
    let to = LegPoint {
        ident: text("4551FT"),
        fix: None,
        course: Some(course),
    };
    Leg { to, ..leg() }
}

fn with(sequence: Sequence) -> Leg {
    Leg { sequence, ..leg() }
}

/// What the walk over the pages does not come to.
pub(super) fn shots() -> Shots {
    let held = Direction::new(263.0).unwrap();
    let mut without = guided(leg());
    without.inputs.satellites.report = None;
    without.inputs.course_source = Some(CourseSource::Receiver);
    without.wait(0.25);
    let mut empty = guided(leg());
    empty.inputs.leg = None;
    empty.inputs.course_source = None;
    empty.wait(0.25);
    let shots = [
        ("held", guided(with(Sequence::Held(held)))),
        ("waits", guided(with(Sequence::Waits))),
        ("approach", guided(on_approach())),
        ("heading", guided(on_heading())),
        (
            "direct",
            guided(Leg {
                begin: LegBegin::Direct,
                ..leg()
            }),
        ),
        ("holding", holding_shot()),
        ("without_position", without),
        ("without_plan", empty),
    ];
    let shots = shots.into_iter();
    shots
        .map(|(name, bench)| (format!("guidance_{name}"), bench))
        .collect()
}

fn holding_shot() -> Bench {
    use sim3x_navigator::{HoldLeg, HoldProgress};
    let mut bench = guided(Leg {
        hold: Some(HoldProgress {
            is_outbound: true,
            leg: HoldLeg::Time(sim3x_lines::Seconds::new(60.0).unwrap()),
        }),
        ..leg()
    });
    bench.wait(42.0);
    bench
}

// Sec. 6.7
#[test]
fn holding_pattern_displays_outbound_timer_on_default_nav() {
    let page = ink(&holding_shot());
    assert_eq!(page.word("HLD 0:42").colour, Theme::MAGENTA);
}

/// Touches the word and sees that it is the key for `touch`.
fn press_word(bench: &mut Bench, word: &str, touch: GuidanceTouch) {
    let at = ink(bench).word(word).over.centre();
    let screen = bench.unit.screen().unwrap();
    let touch = Touch::Guidance(touch);
    assert_eq!(touched(&screen, [at.x, at.y]), Some(touch), "{word}");
    press(bench, touch);
}

// Fig. 1-22.
#[test]
fn the_leg_and_its_figures_stand_over_the_course_indicator() {
    let page = ink(&guided(leg()));
    assert_eq!(page.word("KSLE").colour, Theme::WHITE);
    assert_eq!(page.word("KTTD").colour, Theme::MAGENTA);
    assert_eq!(page.word("NOONS").colour, Theme::WHITE);
    // 74 and 76 degrees true, where the variation is 15 to the east.
    for word in ["6.8 NM", "059\u{b0}", "061\u{b0}", "118 KT", "345\u{b0}"] {
        assert_eq!(page.word(word).colour, Theme::WHITE, "{word}");
    }
    assert_eq!(page.word("TERM").colour, Theme::GREEN);
    assert_eq!(page.word("GPS").colour, Theme::MAGENTA);
    let middle = |word: &str| page.word(word).over.centre();
    assert!((middle("GPS").x - 273.0).abs() < 1.0);
    assert!(middle("KSLE").y > middle("118 KT").y);
}

#[test]
fn what_is_flown_stands_before_what_ends_a_leg_without_a_waypoint() {
    let page = ink(&guided(on_heading()));
    let [heading, end] = ["HDG 256\u{b0}", "4551FT"].map(|word| page.word(word));
    assert_eq!([heading.colour, end.colour], [Theme::MAGENTA; 2]);
    assert!(heading.over.right() < end.over.x);
    assert!(!page.says("KSLE"));
}

/// What a point of an approach is for stands on a disc of its colour behind it.
#[test]
fn a_disc_tells_what_a_point_of_the_approach_is_for() {
    let page = ink(&guided(on_approach()));
    for (ident, letter, colour) in [("KEYCY", "f", Theme::MAGENTA), ("RW27", "m", Theme::WHITE)] {
        let [ident, letter] = [ident, letter].map(|word| page.word(word));
        assert_eq!([ident.colour, letter.colour], [colour, Theme::BLACK]);
        let discs = page.fills.iter().filter(|fill| fill.colour == colour);
        let mut discs = discs.filter(|disc| disc.over.contains(letter.over.centre()));
        let disc = discs.next().unwrap().over;
        assert!(disc.x >= ident.over.right(), "{disc:?}");
        assert!(disc.x < ident.over.right() + 3.0, "{disc:?}");
    }
    // A point that is for nothing there has none.
    assert!(!ink(&guided(leg())).says("f"));
}

/// Under an hour they are minutes and seconds, as in fig. 8-48, and then hours and minutes, as in
/// fig. 1-22.
#[test]
fn a_time_is_written_as_long_as_it_is() {
    let of = |seconds: f64| {
        let mut leg = leg();
        let guidance = leg.guidance.as_mut().unwrap();
        guidance.enroute = sim3x_lines::Seconds::new(seconds).ok();
        ink(&guided(leg))
    };
    let count = |ink: &Ink, words: &str| ink.words.iter().filter(|w| w.text == words).count();
    // It stands in the field at the right as well.
    assert_eq!(count(&of(242.0), "04:02"), 2);
    assert_eq!(count(&of(3_599.0), "59:59"), 2);
    assert_eq!(count(&of(4_800.0), "01:20"), 2);
}

/// The strokes and the fills of `colour` on the scale.
fn on_scale(ink: &Ink, colour: Rgba8) -> [Vec<Shape>; 2] {
    let scale = Rect::new(156.0, 204.0, 230.0, 32.0);
    [&ink.strokes, &ink.fills].map(|shapes| {
        let shown = shapes.iter().filter(|shape| shape.colour == colour);
        let there = shown.filter(|shape| scale.contains(shape.over.centre()));
        there.cloned().collect()
    })
}

#[test]
fn the_needle_stands_between_the_dots_and_no_further_out_than_the_last() {
    let of = |needle: Option<f64>| {
        let mut leg = leg();
        leg.guidance.as_mut().unwrap().needle = needle;
        let [needles, _] = on_scale(&ink(&guided(leg)), Theme::MAGENTA);
        needles
            .iter()
            .map(|needle| needle.over.centre().x)
            .collect::<Vec<_>>()
    };
    assert_eq!(of(Some(0.0)), [271.0]);
    assert_eq!(of(Some(0.5)), [323.5]);
    assert_eq!(of(Some(-1.0)), [166.0]);
    assert_eq!(of(Some(-7.0)), [166.0]);
    assert_eq!(of(None), Vec::<f32>::new());
}

/// Sec. 6: the flag points up to the waypoint and down from it.
#[test]
fn the_flag_points_the_way() {
    // How far under its middle the mean of its corners lies: a tip has one of them.
    let of = |to_from| {
        let mut leg = leg();
        leg.guidance.as_mut().unwrap().to_from = to_from;
        let [_, flags] = on_scale(&ink(&guided(leg)), Theme::WHITE);
        let below = |flag: &Shape| flag.mean[1] - flag.over.centre().y;
        flags.iter().map(below).collect::<Vec<_>>()
    };
    let [up, down] = [ToFrom::To, ToFrom::From].map(|way| of(Some(way)));
    assert!(up.len() == 1 && up[0] > 2.0, "{up:?}");
    assert!(down.len() == 1 && down[0] < -2.0, "{down:?}");
    assert_eq!(of(None), []);
}

// Fig. 8-48.
#[test]
fn a_course_that_is_held_stands_before_the_point() {
    let mut bench = guided(leg());
    press_word(&mut bench, "OBS", GuidanceTouch::Hold);
    assert!(ink(&bench).says(GuidanceView::COURSE));
    for digit in [2, 7, 4] {
        press(&mut bench, Touch::Digit(digit));
    }
    shows(&bench, "274\u{b0}", "ttlt");
    press(&mut bench, Touch::Enter);
    let held = Direction::new(289.0).unwrap();
    bench.inputs.leg = Some(with(Sequence::Held(held)));
    bench.wait(0.25);
    let page = ink(&bench);
    assert_eq!(page.word("obs 274\u{b0}").colour, Theme::MAGENTA);
    assert!(!page.says("KSLE"));
    let signs = page.words.iter().filter(|word| word.text == "OBS");
    let colours: Vec<_> = signs.map(|word| word.colour).collect();
    assert!(colours.contains(&Theme::GREEN) && colours.contains(&Theme::WHITE));
}

#[test]
fn the_keys_beside_the_indicator_are_grey_while_they_do_nothing() {
    let mut bench = guided(with(Sequence::Runs(None)));
    bench.inputs.course_source = None;
    bench.wait(0.25);
    let page = ink(&bench);
    for word in ["CDI", "OBS"] {
        let shown = page.word(word);
        assert_eq!(shown.colour, Theme::DISABLED, "{word}");
        let at = shown.over.centre();
        let screen = bench.unit.screen().unwrap();
        assert_eq!(touched(&screen, [at.x, at.y]), None, "{word}");
    }
    let mut bench = guided(with(Sequence::Runs(Some(Stop::Waiting))));
    press_word(&mut bench, "CDI", GuidanceTouch::Source);
    press_word(&mut bench, "SUSP", GuidanceTouch::Hold);
}

// Fig. 1-23 and 1-24.
#[test]
fn the_figures_on_it_are_chosen_with_the_finger() {
    let mut bench = guided(leg());
    let menu = Touch::Guidance(GuidanceTouch::Menu);
    let at = ink(&bench).word("Menu").over.centre();
    let screen = bench.unit.screen().unwrap();
    assert_eq!(touched(&screen, [at.x, at.y]), Some(menu));
    press(&mut bench, menu);
    press_word(&mut bench, "Configure User", GuidanceTouch::Configure);
    press_word(&mut bench, "BRG", GuidanceTouch::Field(2));
    press(&mut bench, Touch::Tab(FieldTab::Function));
    let at = ink(&bench).word("CDI").over.centre();
    let screen = bench.unit.screen().unwrap();
    let touch = touched(&screen, [at.x, at.y]).unwrap();
    press(&mut bench, touch);
    press(&mut bench, Touch::Back);
    let PageView::Guidance(GuidanceView::Shown(_)) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    // Now two keys say so, and the one in the row of the figures is that of the field.
    let page = ink(&bench);
    let mut keys: Vec<_> = page.words.iter().filter(|w| w.text == "CDI").collect();
    keys.sort_by(|a, b| a.over.y.total_cmp(&b.over.y));
    let at = keys[0].over.centre();
    let screen = bench.unit.screen().unwrap();
    let field = Touch::Guidance(GuidanceTouch::Field(2));
    assert_eq!(touched(&screen, [at.x, at.y]), Some(field));
}

// Fig. 1-24, whose aircraft knows neither its way nor where it is.
#[test]
fn what_is_not_known_has_dashes_with_its_unit() {
    let mut bench = guided(leg());
    bench.inputs.satellites.report = None;
    bench.wait(0.25);
    let page = ink(&bench);
    let count = |words: &str| page.words.iter().filter(|w| w.text == words).count();
    assert_eq!(count("____ NM"), 1);
    assert_eq!(count("___\u{b0}"), 3);
    assert_eq!(count("__:__"), 2);
    assert_eq!(on_scale(&page, Theme::MAGENTA)[0].len(), 0);
}
