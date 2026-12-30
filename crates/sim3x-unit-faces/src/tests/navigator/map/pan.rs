//! The map while the crew moves it (sec. 5.5 and 8.2; fig. 8-38 to 8-41).

use sim_glass::{Point, Rgba8, TouchPhase, pt};
use sim3x_lines::{Latitude, Longitude, Miles};
use sim3x_navigator::{
    Airspace, AirspaceSector, MapPageView, MapThing, PageView, PanKey, PanTouch, PanView, Pointed,
    Pointing, Screen, Spot, Text, Waypoint, WaypointKind,
};

use super::*;
use crate::NavigatorFingers;

/// What is chosen on the map: the line of an airspace, and what lies under a waypoint.
const CHOSEN: Rgba8 = Rgba8::rgb(255, 190, 255);
const UNDER: Rgba8 = Rgba8::rgb(68, 68, 68);
/// The right edge of the keys that lie over the map meanwhile.
pub(super) const KEYS_END: f32 = 189.0;

/// The answer to `asked` where `count` things lie: a waypoint 4 miles to the north-east of the
/// aircraft, an airspace round that, and a hot spot.
pub(in super::super) fn told(asked: Pointing, count: usize) -> Pointed {
    let at = LatLon::new(asked.at.latitude.get(), asked.at.longitude.get());
    let things = [
        MapThing::Waypoint(Waypoint {
            ident: Text::new("KTTD").unwrap(),
            kind: WaypointKind::Airport,
            ..place(HERE.moved(45.0, 4.0))
        }),
        MapThing::Airspace(AirspaceSector {
            name: Text::new("PORTLAND CLASS B").unwrap(),
            sign: Text::new("CL B").unwrap(),
            switch: Some(Airspace::ClassB),
            limits_ft: [4_000.0, 10_000.0],
        }),
        MapThing::HotSpot(Text::new("HS 2").unwrap()),
    ];
    Pointed {
        asked,
        count,
        thing: things.get(asked.nth).copied().filter(|_| count > 0),
        distance: Miles::new(HERE.distance_nm(at)).ok(),
        bearing: Direction::new(HERE.course_deg(at)).ok(),
    }
}

pub(super) fn place(at: LatLon) -> Waypoint {
    Waypoint {
        ident: Text::EMPTY,
        kind: WaypointKind::User,
        latitude: Latitude::new(at.lat_deg).unwrap(),
        longitude: Longitude::new(at.lon_deg).unwrap(),
    }
}

pub(super) fn shown(screen: &Screen) -> Option<&MapPageView> {
    match screen {
        Screen::Page(view) => match &view.page {
            PageView::Map(MapView::Shown(page)) => Some(page),
            _ => None,
        },
        _ => None,
    }
}

/// What the pointer on the `screen` has chosen.
pub(in super::super) fn thing(screen: &Screen) -> Option<MapThing> {
    let pan = shown(screen)?.pan?;
    match pan.key? {
        PanKey::Info(thing) => Some(thing),
        PanKey::Create => None,
    }
}

/// What tells one state of the moved map from another.
pub(super) fn kind(pan: &PanView) -> &'static str {
    match pan.key {
        Some(PanKey::Info(MapThing::Waypoint(_))) => "_moved",
        Some(PanKey::Info(MapThing::Airspace(_))) => "_moved_airspace",
        Some(PanKey::Info(MapThing::HotSpot(_))) => "_moved_hot_spot",
        Some(PanKey::Create) => "_moved_free",
        None => "_moved_unknown",
    }
}

/// A unit whose crew has moved the map to a place where so many things lie, and has chosen the
/// last of them.
pub(super) fn moved_to(count: usize) -> Bench {
    let mut bench = near::surrounded(|_| {});
    bench.things_there = count;
    let at = HERE.moved(45.0, 4.0);
    let spot = place(at);
    let to = Spot {
        latitude: spot.latitude,
        longitude: spot.longitude,
    };
    let touches = [PanTouch::Move(to)].into_iter();
    for touch in touches.chain((1..count).map(|_| PanTouch::Next)) {
        bench.act(Action::Touch(Touch::Map(MapTouch::Pan(touch))));
        bench.wait(0.25);
    }
    bench
}

/// The middle of the four marks of the pointer, if there is one.
fn pointer(page: &Ink) -> Option<Point> {
    // Each mark is a stem and a bar across it; the stems are 11 pixels long.
    let stems = page.strokes.iter().filter(|line| {
        let [long, thin] = [line.over.w.max(line.over.h), line.over.w.min(line.over.h)];
        line.colour == Theme::WHITE && is_near(long.into(), 11.0) && is_near(thin.into(), 0.0)
    });
    let middles: Vec<Point> = stems.map(|stem| stem.over.centre()).collect();
    if middles.is_empty() {
        return None;
    }
    assert_eq!(middles.len(), 4, "{middles:?}");
    let mean = |of: fn(&Point) -> f32| middles.iter().map(of).sum::<f32>() / 4.0;
    Some(pt(mean(|at| at.x), mean(|at| at.y)))
}

/// A finger on the screen of a unit.
pub(super) struct Hand {
    pub(super) bench: Bench,
    fingers: NavigatorFingers,
}

impl Hand {
    pub(super) fn at(bench: Bench) -> Self {
        Self {
            bench,
            fingers: NavigatorFingers::default(),
        }
    }

    /// The finger is at `at` now. What it does there is done.
    pub(super) fn finger(&mut self, phase: TouchPhase, at: Point) -> Option<Touch> {
        let screen = self.bench.unit.screen().unwrap();
        let touch = self.fingers.touch(&screen, 1, phase, [at.x, at.y])?;
        self.bench.act(Action::Touch(touch));
        self.bench.wait(0.25);
        Some(touch)
    }

    pub(super) fn tap(&mut self, at: Point) -> Option<Touch> {
        assert_eq!(self.finger(TouchPhase::Down, at), None);
        self.finger(TouchPhase::Up, at)
    }

    pub(super) fn ground(&self) -> MapProjection {
        ground(&picture(&self.bench)).1
    }
}

pub(super) fn is_at(one: Point, other: Point) -> bool {
    is_near(one.x.into(), other.x.into()) && is_near(one.y.into(), other.y.into())
}

/// Sec. 8.2, step 1.
#[test]
fn a_touch_of_the_map_puts_the_pointer_there() {
    for bench in [mapping(), flying(90.0, 100.0)] {
        let mut hand = Hand::at(bench);
        let before = hand.ground();
        assert_eq!(pointer(&ink(&hand.bench)), None);
        for at in [pt(300.0, 90.0), pt(420.0, 200.0), pt(275.0, 137.0)] {
            hand.tap(at).unwrap();
            let there = pointer(&ink(&hand.bench)).unwrap();
            assert!(is_at(there, at), "{there:?} {at:?}");
            assert_eq!(hand.ground(), before);
        }
    }
}

/// The ground goes with the finger, also under the keys that come to lie over it.
#[test]
fn a_finger_pulls_the_ground_along() {
    for (bench, from) in [
        (mapping(), pt(100.0, 90.0)),
        (flying(200.0, 100.0), pt(330.0, 180.0)),
    ] {
        let mut hand = Hand::at(bench);
        let under = hand.ground().unproject(from);
        assert_eq!(hand.finger(TouchPhase::Down, from), None);
        let ways = [[40.0, 5.0], [75.0, 30.0], [20.0, -31.0]];
        for [across, down] in ways {
            let to = pt(from.x + across, from.y + down);
            hand.finger(TouchPhase::Move, to).unwrap();
            let [lat_deg, lon_deg] = under;
            let now = hand.ground().project(lat_deg, lon_deg);
            assert!(is_at(now, to), "{now:?} {to:?}");
            let middle = on_screen(MAP).centre();
            assert!(is_at(pointer(&ink(&hand.bench)).unwrap(), middle));
        }
        assert_eq!(hand.finger(TouchPhase::Up, from), None);
    }
}

/// The aircraft and its plan stay on the ground, and only the ring is gone (fig. 8-38).
#[test]
fn what_lies_on_the_ground_goes_with_it() {
    let still = ink(&near::surrounded(|_| {}));
    let bench = moved_to(1);
    let map = ground(&picture(&bench)).1;
    let page = ink(&bench);
    let at = map.project(HERE.lat_deg, HERE.lon_deg);
    let nose = |fill: &&Shape| {
        fill.colour == Theme::WHITE
            && is_near(fill.over.centre().x.into(), at.x.into())
            && is_near(fill.over.y.into(), at.y.into())
    };
    assert!(page.fills.iter().any(|fill| nose(&fill)), "{at:?}");
    let (ident, _, [course_deg, nm]) = WAY[2];
    let end = HERE.moved(course_deg, nm);
    let end = map.project(end.lat_deg, end.lon_deg);
    assert!(is_near(
        page.word(ident).over.centre().x.into(),
        end.x.into()
    ));
    assert!(still.says("10 NM") && !page.says("10 NM"));
    let [before, scale] = [&still, &page].map(|page| page.word("5 NM").over);
    assert!(before.right() < scale.x, "in the corner: {scale:?}");
    let words = page.word("TRK UP").over;
    assert!(words.x > KEYS_END, "beside the keys: {words:?}");
}

/// Fig. 8-38 and 8-40. A key over the map takes the finger, and what lies between them nothing.
#[test]
fn the_keys_lie_over_the_left_of_the_map_and_say_what_is_there() {
    let of = |count: usize| ink(&moved_to(count));
    let page = of(1);
    for word in [
        "Pan Mode",
        "Waypoint Info",
        "KTTD",
        "Next",
        "4.0 NM",
        "030\u{b0}",
    ] {
        let over = page.word(word).over;
        assert!(over.right() < KEYS_END, "{word}: {over:?}");
    }
    let [airspace, free] = [of(2), of(0)];
    // A long name has two lines.
    let name = ["Airspace Info", "PORTLAND CLASS", "B"].map(|line| airspace.word(line).over);
    let [title, first, second] = name;
    assert!(title.bottom() < first.y && first.bottom() < second.y);
    assert!(second.bottom() < airspace.word("Next").over.y - 20.0);
    assert!(free.says("Create") && !free.says("Waypoint Info"));
    let mut hand = Hand::at(moved_to(2));
    let next = ink(&hand.bench).word("Next").over.centre();
    let touch = hand.tap(next);
    assert_eq!(touch, Some(Touch::Map(MapTouch::Pan(PanTouch::Next))));
    assert!(ink(&hand.bench).says("Waypoint Info"));
    let between = pt(next.x, on_screen(MAP).y + 1.0);
    assert_eq!(hand.tap(between), None);
    let hold = hand.ground();
    assert_eq!(hand.finger(TouchPhase::Down, next), None);
    assert_eq!(
        hand.finger(TouchPhase::Move, pt(next.x + 60.0, next.y)),
        None
    );
    assert_eq!(hand.ground(), hold);
}

/// Sec. 8.2, step 2: what is chosen is lighter than the rest.
#[test]
fn what_is_chosen_on_the_map_stands_out() {
    let light = |count: usize| {
        let bench = moved_to(count);
        let map = ground(&picture(&bench)).1;
        let page = ink(&bench);
        let lines = page.strokes.iter().filter(|line| line.colour == CHOSEN);
        let discs = page.fills.iter().filter(|fill| fill.colour == UNDER);
        let both = lines.chain(discs);
        (map, both.map(|shape| shape.over).collect::<Vec<_>>())
    };
    assert!(light(0).1.is_empty());
    let (map, disc) = light(1);
    let [disc] = disc[..] else {
        panic!("{disc:?}");
    };
    let airport = HERE.moved(45.0, 4.0);
    let airport = map.project(airport.lat_deg, airport.lon_deg);
    assert!(is_at(disc.centre(), airport), "{disc:?} {airport:?}");
    let (map, space) = light(2);
    let [space] = space[..] else {
        panic!("{space:?}");
    };
    let middle = map.project(HERE.lat_deg, HERE.lon_deg);
    assert!((space.centre().x - middle.x).abs() < 1.0, "{space:?}");
    assert!((space.w - 2.0 * 11.0 / 5.0 * 46.0).abs() < 3.0, "{space:?}");
}

/// The unit says how far its map reaches, and the picture how large it is.
#[test]
fn the_unit_asks_for_no_less_than_the_picture_shows() {
    let mut bench = mapping();
    let closer = Action::Touch(Touch::Map(MapTouch::Zoom(Zoom::In)));
    while bench.unit.act(closer).is_ok() {}
    bench.wait(0.25);
    loop {
        let (rect, map) = ground(&picture(&bench));
        let side_px = f64::from(rect.w.max(rect.h)) / 2.0;
        let side_nm = side_px * map.metres_per_pixel() / METRES_PER_NM;
        let sight = bench.unit.map_sight().unwrap();
        let more = sight.reach_nm / side_nm;
        assert!((1.0..1.02).contains(&more), "{more}");
        let farther = Action::Touch(Touch::Map(MapTouch::Zoom(Zoom::Out)));
        if bench.unit.act(farther).is_err() {
            break;
        }
        bench.wait(0.25);
    }
}
