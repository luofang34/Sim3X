//! The map while the crew changes the plan on it (sec. 8.3.3; fig. 8-43 to 8-46).

use sim_glass::{Point, TouchPhase, pt};
use sim3x_navigator::{
    EditAsked, EditTouch, EditView, NAMED, OFFERED, Offered, PanTouch, PlanInChange, Screen, Spot,
    Text, Waypoint, WaypointKind,
};

use super::pan::{Hand, is_at, place, shown};
use super::*;

/// How far the crew has come with it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(in super::super) enum Come {
    /// It has just begun, and the finger finds nothing of the plan.
    #[default]
    Begun,
    /// The finger has hold of a leg.
    Holds,
    /// Something is changed.
    Changed,
    /// So many waypoints lie where it has put something.
    Several(usize),
}

/// The waypoints of the changed plan.
const NAMES: [&str; NAMED] = ["KSLE", "KTWF", "KEMM", "KPUC"];
/// Those that lie together.
const TOGETHER: [(&str, WaypointKind); OFFERED] = [
    ("KGFL", WaypointKind::Airport),
    ("GFL", WaypointKind::Vor),
    ("GANSE", WaypointKind::Intersection),
    ("GF", WaypointKind::Ndb),
    ("NEAR", WaypointKind::User),
    ("VPGFL", WaypointKind::Visual),
];

/// The answer to `asked`.
pub(in super::super) fn told(asked: EditAsked, come: Come) -> PlanInChange {
    let is_changed = come == Come::Changed;
    let offered = |count: usize| {
        let there = |nth: usize| {
            let (ident, kind) = TOGETHER[nth];
            Waypoint {
                ident: Text::new(ident).unwrap(),
                kind,
                ..place(HERE.moved(60.0 * nth as f64, 0.4))
            }
        };
        Offered {
            at: spot(HERE),
            waypoints: std::array::from_fn(|nth| (nth < count).then(|| there(nth))),
        }
    };
    PlanInChange {
        asked,
        is_held: asked.finger.is_some() && come == Come::Holds,
        count: NAMES.len() + 1,
        names: NAMES.map(|name| Text::new(name).unwrap()),
        is_changed,
        has_way_back: is_changed,
        offered: match come {
            Come::Several(count) => Some(offered(count)),
            _ => None,
        },
    }
}

fn spot(at: LatLon) -> Spot {
    let there = place(at);
    Spot {
        latitude: there.latitude,
        longitude: there.longitude,
    }
}

/// Where the lines to the finger begin that pulls something: at the ends of the active leg.
pub(in super::super) fn ends(screen: &Screen) -> [Option<LatLon>; 2] {
    let is_pulled =
        shown(screen).is_some_and(|page| page.edit.is_some_and(|it| it.pulled.is_some()));
    let [from, to, _] = WAY.map(|(.., [course_deg, nm])| HERE.moved(course_deg, nm));
    [from, to].map(|end| is_pulled.then_some(end))
}

/// What tells one state of that page from another.
pub(super) fn kind(edit: &EditView) -> &'static str {
    match edit {
        EditView {
            offered: Some(_), ..
        } => "_edited_several",
        EditView {
            pulled: Some(_), ..
        } => "_edited_pulled",
        edit if edit.is_changed => "_edited_changed",
        _ => "_edited",
    }
}

/// A unit whose crew changes the plan on the map round the aircraft, and has `come` so far.
pub(super) fn editing(come: Come) -> Bench {
    let mut bench = near::surrounded(|_| {});
    bench.has_come = come;
    for touch in [PanTouch::Move(spot(HERE)), PanTouch::EditPlan] {
        bench.act(Action::Touch(Touch::Map(MapTouch::Pan(touch))));
        bench.wait(0.25);
    }
    bench
}

/// The finger has pulled the leg to the west.
pub(super) fn pulling() -> Hand {
    let mut hand = Hand::at(editing(Come::Holds));
    let middle = hand.ground();
    let leg = middle.project(HERE.lat_deg, HERE.lon_deg);
    hand.finger(TouchPhase::Down, leg);
    hand.finger(TouchPhase::Move, pt(leg.x - 90.0, leg.y - 20.0));
    hand
}

fn edit(touch: EditTouch) -> Option<Touch> {
    Some(Touch::Map(MapTouch::Edit(touch)))
}

/// The lines to the finger, each with its two ends in one rectangle.
fn cyan(page: &Ink) -> Vec<Rect> {
    let lines = page
        .strokes
        .iter()
        .filter(|line| line.colour == Theme::CYAN);
    lines.map(|line| line.over).collect()
}

/// Fig. 8-43 to 8-45.
#[test]
fn a_bar_over_the_map_has_the_names_of_the_plan() {
    let page = ink(&editing(Come::Begun));
    let map = on_screen(MAP);
    let title = page.word("Flight Plan").over;
    let mut before = title.x - 1.0;
    for word in ["KSLE", "...", "KTWF", "KEMM", "KPUC"] {
        // Some of them stand on the map as well.
        let below = page.words.iter().filter(|found| found.text == word);
        let over = below.map(|found| found.over);
        let over = over.min_by(|one, other| one.y.total_cmp(&other.y)).unwrap();
        assert!(over.y > title.bottom(), "{word}: {over:?} under {title:?}");
        assert!(over.y < title.bottom() + 20.0, "{word}: {over:?}");
        assert!(over.x > before, "{word}: {over:?}");
        before = over.right();
    }
    assert!(before < map.right() && title.y > map.y);
    for word in ["Undo", "Done", "10 NM", "Pan Mode"] {
        assert!(!page.says(word), "{word}");
    }
    assert!(page.says("Cancel"));
}

/// Fig. 8-44.
#[test]
fn two_keys_come_once_something_is_changed() {
    let scale = |come: Come| ink(&editing(come)).word("5 NM").over;
    let page = ink(&editing(Come::Changed));
    let [undo, done] = ["Undo", "Done"].map(|word| page.word(word).over);
    assert!(page.says("Back"));
    let [alone, beside] = [scale(Come::Begun), scale(Come::Changed)];
    assert!(alone.right() > done.x, "in the corner: {alone:?}");
    assert!(beside.right() < done.x, "{beside:?} beside {done:?}");
    let mut hand = Hand::at(editing(Come::Changed));
    assert_eq!(hand.tap(undo.centre()), edit(EditTouch::Undo));
    assert_eq!(hand.tap(done.centre()), edit(EditTouch::Done));
    assert!(ink(&hand.bench).says("10 NM"), "the map with its ring");
}

/// Fig. 8-43: the leg stays where it is, and two lines go with the finger.
#[test]
fn a_leg_that_is_pulled_leads_over_the_finger() {
    let mut hand = pulling();
    let map = hand.ground();
    let screen = hand.bench.unit.screen().unwrap();
    let ends = ends(&screen).map(|end| {
        let end = end.unwrap();
        map.project(end.lat_deg, end.lon_deg)
    });
    let middle = on_screen(MAP).centre();
    let finger = pt(middle.x - 90.0, middle.y - 20.0);
    let page = ink(&hand.bench);
    let lines = cyan(&page);
    for end in ends {
        let is_it = |line: &&Rect| {
            let [low, high] = [
                pt(end.x.min(finger.x), end.y.min(finger.y)),
                pt(end.x.max(finger.x), end.y.max(finger.y)),
            ];
            is_at(pt(line.x, line.y), low) && is_at(pt(line.right(), line.bottom()), high)
        };
        assert!(
            lines.iter().any(|line| is_it(&line)),
            "{lines:?} to {end:?}"
        );
    }
    let legs = |page: &Ink| {
        let lines = page.strokes.iter();
        lines.filter(|line| line.colour == Theme::MAGENTA).count()
    };
    assert_eq!(legs(&page), legs(&ink(&editing(Come::Begun))));
    assert_eq!(hand.finger(TouchPhase::Up, finger), edit(EditTouch::Drop));
    assert_eq!(hand.ground(), map, "the map stays");
    assert!(cyan(&ink(&hand.bench)).len() < lines.len());
}

/// Assumed.
#[test]
fn the_map_goes_with_a_finger_that_has_hold_of_nothing() {
    let mut hand = Hand::at(editing(Come::Begun));
    let from = pt(200.0, 150.0);
    let [lat_deg, lon_deg] = hand.ground().unproject(from);
    let still = cyan(&ink(&hand.bench)).len();
    hand.finger(TouchPhase::Down, from).unwrap();
    for to in [pt(230.0, 120.0), pt(300.0, 160.0)] {
        hand.finger(TouchPhase::Move, to).unwrap();
        assert!(is_at(hand.ground().project(lat_deg, lon_deg), to));
        assert_eq!(cyan(&ink(&hand.bench)).len(), still);
    }
}

/// Sec. 8.3.3.2. The finger that comes down says so first: it may go on.
#[test]
fn a_touch_of_the_map_says_which_place_it_is() {
    let mut hand = Hand::at(editing(Come::Changed));
    let at = pt(300.0, 120.0);
    let map = hand.ground();
    let is_there = |of: Spot| is_at(map.project(of.latitude.get(), of.longitude.get()), at);
    let touch = |touch: Option<Touch>| match touch {
        Some(Touch::Map(MapTouch::Edit(touch))) => touch,
        other => panic!("{other:?}"),
    };
    let down = touch(hand.finger(TouchPhase::Down, at));
    assert!(
        matches!(down, EditTouch::Hold(of) if is_there(of)),
        "{down:?}"
    );
    let up = touch(hand.finger(TouchPhase::Up, at));
    assert!(matches!(up, EditTouch::Enter(of) if is_there(of)), "{up:?}");
    // The bar and the keys lie over it.
    let page = ink(&hand.bench);
    for word in ["Flight Plan", "Undo"] {
        let at = page.word(word).over.centre();
        assert_eq!(hand.finger(TouchPhase::Down, at), None, "{word}");
        assert_eq!(hand.finger(TouchPhase::Move, pt(at.x + 60.0, at.y)), None);
        assert_eq!(hand.finger(TouchPhase::Up, pt(at.x + 60.0, at.y)), None);
    }
}

/// Fig. 8-46. Also at the edge of the map each of the keys is whole and beside the others.
#[test]
fn several_waypoints_have_a_key_each() {
    let map = on_screen(MAP);
    for count in 2..=OFFERED {
        for away in [None, Some(45.0), Some(135.0), Some(225.0), Some(315.0)] {
            let mut bench = editing(Come::Several(count));
            if let Some(course_deg) = away {
                let spot = spot(HERE.moved(course_deg, 20.0));
                bench.act(Action::Touch(edit(EditTouch::Hold(spot)).unwrap()));
                bench.wait(0.25);
                let pull = EditTouch::Pull {
                    to: spot,
                    centre: spot,
                };
                bench.act(Action::Touch(edit(pull).unwrap()));
                bench.wait(0.25);
            }
            let screen = bench.unit.screen().unwrap();
            let places: Vec<Point> = (0..count)
                .map(|nth| {
                    let (ident, _) = TOGETHER[nth];
                    ink(&bench).word(ident).over.centre()
                })
                .collect();
            for (nth, at) in places.iter().enumerate() {
                assert!(map.contains(*at), "{nth} of {count}, {away:?}: {at:?}");
                let touch = crate::navigator::touched(&screen, [at.x, at.y]);
                assert_eq!(touch, edit(EditTouch::Choose(nth)));
            }
        }
    }
}
