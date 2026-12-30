//! What stands in the corners of the map (sec. 8.1.3, fig. 8-1 and 8-35).

use sim3x_navigator::{
    FieldData, FieldFunction, FieldTab, MapPageView, MapView, PageView, Setting,
};

use super::super::super::ink::{Word, common};
use super::super::planning::press;
use super::menu::behind;
use super::*;
use crate::navigator::touched;

const NAMES: [&str; 4] = ["GSL", "TRK", "GS", "DIS"];

pub(super) fn chosen() -> Bench {
    behind(&[MapTouch::Menu, MapTouch::Configure])
}

/// Whether a finger finds a key in corner `nth`.
fn is_key(bench: &Bench, nth: usize) -> bool {
    let touch = Touch::Map(MapTouch::Corner(nth));
    touches(bench).iter().any(|(found, _)| *found == touch)
}

/// The word nearest under the middle of `name`.
fn under<'a>(page: &'a Ink, name: &Word) -> &'a Word {
    let at = name.over.centre();
    let below = page.words.iter().filter(|word| {
        let middle = word.over.centre();
        (middle.x - at.x).abs() < 14.0 && middle.y > at.y + 6.0
    });
    let nearest = below.min_by(|one, other| one.over.y.total_cmp(&other.over.y));
    nearest.unwrap()
}

#[test]
fn each_corner_has_a_value_under_its_name() {
    let page = ink(&flying(90.0, 100.0));
    let middle = on_screen(MAP).centre();
    let names = NAMES.map(|name| page.word(name));
    let sides = names.map(|name| {
        let at = name.over.centre();
        [at.x > middle.x, at.y > middle.y]
    });
    let corners = [[false, false], [true, false], [false, true], [true, true]];
    assert_eq!(sides, corners);
    let values = names.map(|name| under(&page, name));
    let [_, track, speed, _] = values.map(|value| value.text.as_str());
    // The compass there shows 15 degrees less than the true course.
    assert_eq!([track, speed], ["075\u{b0}", "100 KT"]);
    for (name, value) in names.into_iter().zip(values) {
        assert_eq!([name.colour, value.colour], [Theme::WHITE; 2]);
        assert!(value.over.h > 1.5 * name.over.h, "{value:?}");
    }
    // Whatever stands over the arrow and the scale would hide them.
    for word in ["TRK UP", "5 NM"] {
        let place = page.word(word).over;
        for value in values {
            assert_eq!(common(place, value.over), None);
        }
    }
}

/// The map goes on behind them, darker.
#[test]
fn a_corner_is_a_key_while_the_crew_chooses_what_stands_in_it() {
    let bench = chosen();
    let frame = picture(&bench);
    ground(&frame);
    let page = Ink::of(&frame).with_units();
    let words = page.word(MapPageView::CONFIGURE);
    let map = on_screen(MAP);
    let middle = map.centre();
    assert!(is_near(words.over.centre().x.into(), middle.x.into()));
    let is_shade = |fill: &&Shape| fill.colour.a < 200 && lies_in(map, fill.over);
    let shade = page.fills.iter().find(is_shade).unwrap();
    assert!(page.word("TRK UP").nth < shade.nth && shade.nth < words.nth);
    for (nth, name) in NAMES.into_iter().enumerate() {
        let shown: Vec<&Word> = page.words.iter().filter(|word| word.text == name).collect();
        let name = shown.last().unwrap();
        assert_eq!(name.colour, Theme::CYAN);
        assert!(shade.nth < name.nth);
        let at = name.over.centre();
        let touch = touched(&bench.unit.screen().unwrap(), [at.x, at.y]);
        assert_eq!(touch, Some(Touch::Map(MapTouch::Corner(nth))));
    }
    let zoom = Touch::Map(MapTouch::Zoom(Zoom::In));
    assert!(touches(&bench).iter().all(|(touch, _)| *touch != zoom));
}

/// The map with something else in corner `nth`, which the crew has found by `touches`.
fn holding(nth: usize, touches: &[Touch]) -> Bench {
    let mut bench = chosen();
    press(&mut bench, Touch::Map(MapTouch::Corner(nth)));
    for touch in touches {
        press(&mut bench, *touch);
    }
    press(&mut bench, Touch::Back);
    bench
}

/// Only the last corner takes something else than a value, and is a key on the map then.
#[test]
fn a_corner_with_a_function_is_a_key_on_the_map() {
    let plain = mapping();
    assert_eq!([0, 1, 2, 3].map(|nth| is_key(&plain, nth)), [false; 4]);
    let function = FieldFunction::Suspend;
    let place = FieldFunction::ALL.iter().position(|it| *it == function);
    let list = [
        Touch::Tab(FieldTab::Function),
        Touch::Choice(place.unwrap()),
    ];
    let mut leads = holding(3, &list);
    assert!(is_key(&leads, 3) && !ink(&leads).says("DIS"));
    let off = FieldData::ALL.iter().position(|it| *it == FieldData::Off);
    let mut empty = holding(0, &[Touch::Choice(off.unwrap())]);
    assert!(!is_key(&empty, 0) && !ink(&empty).says("GSL"));
    let words = [function.as_str(), FieldData::Off.as_str()];
    for (bench, words) in [&mut leads, &mut empty].into_iter().zip(words) {
        for touch in [MapTouch::Menu, MapTouch::Configure] {
            press(bench, Touch::Map(touch));
        }
        assert!(ink(bench).says(words), "{words}");
    }
}

#[test]
fn the_list_for_a_corner_has_no_tab_that_leads_nowhere() {
    let tabs = |nth: usize| {
        let mut bench = chosen();
        press(&mut bench, Touch::Map(MapTouch::Corner(nth)));
        let PageView::Choice(page) = bench.page() else {
            panic!("{:?}", bench.page());
        };
        assert!(matches!(page.setting, Setting::Field(_, FieldTab::Data)));
        let touches = touches(&bench);
        let is_tab = |touch: &Touch| matches!(touch, Touch::Tab(_));
        touches.iter().filter(|(touch, _)| is_tab(touch)).count()
    };
    assert_eq!([0, 1, 2, 3].map(tabs), [1, 1, 1, 3]);
}

/// Fig. 8-35.
#[test]
fn a_range_that_the_map_has_chosen_itself_says_so() {
    assert!(!ink(&mapping()).says(MapPageView::AUTO));
    let mut bench = Bench::new();
    press(&mut bench, Touch::Home(HomeKey::Map));
    let page = ink(&bench);
    let word = page.word(MapPageView::AUTO).over;
    let PageView::Map(MapView::Shown(shown)) = bench.page() else {
        panic!("{:?}", bench.page());
    };
    let range = page.word(shown.range.as_str()).over;
    assert!(is_near(word.centre().x.into(), range.centre().x.into()));
    assert!(word.bottom() <= range.y + 0.5, "{word:?} {range:?}");
}
