//! What stands at the foot of a map: the scale and the ages of the weather keep clear of
//! the strips that come up there, and names keep clear of the ages.

use sim_glass::{MapContent, MapProjection, Point, Rect, Theme, pt};

use super::super::album::{map_setup, set_map, show_page};
use super::super::crew::Crew;
use super::super::drawn::{on_ground, on_screen, projection};
use super::super::ink::{Ink, Word};
use crate::unit::Key;
use crate::unit::act::{Act, DraftAct, MapAct, Page, PointFor};
use sim3x_avionics::command::Command;
use sim3x_avionics::demo::FIELD;
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::suite::fms::{PlanCommand, PlanEdit};

/// Where the strips that cover the foot of the map begin; its foot where there are none.
fn covered(crew: &Crew) -> f32 {
    let map = projection(crew).rect;
    let strips = crew.unit.hits.iter().filter(|hit| {
        hit.action == Act::Nothing
            && (hit.rect.w - map.w).abs() < 1.0
            && (hit.rect.bottom() - map.bottom()).abs() < 1.0
    });
    let tops = strips.map(|hit| hit.rect.y);
    tops.fold(map.bottom(), f32::min)
}

/// The foot of the scale bar, whose number stands on it.
fn scale(crew: &Crew) -> f32 {
    let map = projection(crew);
    let ink = Ink::of(crew.frame());
    let bar = ink.lines_of(Theme::WHITE).find(|line| {
        let ends = line.points.len() == 4 && line.points[1].y == line.points[2].y;
        ends && (line.points[3].x - (map.rect.right() - 9.0)).abs() < 0.1
    });
    let bar = bar.expect("a scale bar at the right");
    let [left, right] = [bar.points[0].x, bar.points[3].x];
    let foot = bar.points[1].y;
    let over = Rect::new(left - 12.0, foot - 24.0, right - left + 12.0, 20.0);
    let number = |text: &str| text.parse::<f64>().is_ok();
    let numbers = ink.words_in(over).filter(|word| number(&word.text));
    assert!(numbers.count() > 0, "no number over the bar");
    foot
}

fn point(crew: &mut Crew) {
    crew.tap(&Act::Map(MapAct::Look));
}

fn measure(crew: &mut Crew) {
    crew.unit.state.map.act(MapAct::Measure);
    crew.look();
}

fn pick(crew: &mut Crew) {
    let suite = crew.flier.suite.clone();
    crew.unit.state.pick(PointFor::Location, &suite);
    crew.look();
}

#[test]
fn the_scale_stands_on_the_strip_while_something_is_looked_at() {
    let pages = [
        Page::Map,
        Page::Charts,
        Page::Waypoint,
        Page::Plan,
        Page::Weather,
        Page::Terrain,
    ];
    let begun = |begin: fn(&mut Crew)| pages.map(|page| (page, begin));
    let mut states = vec![(Page::Map, pick as fn(&mut Crew))];
    states.extend(begun(point));
    states.extend(begun(measure));
    for (page, begin) in states {
        let mut crew = Crew::aboard();
        show_page(&mut crew, page);
        let map = projection(&crew).rect;
        assert!((covered(&crew) - map.bottom()).abs() < 1.0, "{page:?}");
        assert!(scale(&crew) > map.bottom() - 12.0, "{page:?}");
        begin(&mut crew);
        let strip = covered(&crew);
        assert!(strip < projection(&crew).rect.bottom() - 60.0, "{page:?}");
        let foot = scale(&crew);
        assert!(
            foot < strip && foot > strip - 12.0,
            "{page:?}: {foot} on {strip}"
        );
    }
}

#[test]
fn the_scale_stands_on_the_map_a_plan_is_changed_on() {
    let mut crew = Crew::aboard();
    crew.on_own_plan();
    show_page(&mut crew, Page::Plan);
    crew.key(Key::Menu);
    crew.tap(&Act::Draft(DraftAct::Begin));
    assert!(crew.offers(|act| *act == Act::Draft(DraftAct::Touch)));
    assert!(scale(&crew) > projection(&crew).rect.bottom() - 12.0);
}

#[test]
fn the_ages_of_the_weather_leave_the_button_of_the_reference_free() {
    for page in [Page::Map, Page::Weather] {
        let mut crew = Crew::aboard();
        show_page(&mut crew, page);
        measure(&mut crew);
        let mut hits = crew.unit.hits.iter();
        let button = hits
            .find(|hit| matches!(hit.action, Act::Map(MapAct::Reference(_))))
            .map(|hit| hit.rect)
            .expect("a button that sets the reference");
        let ink = Ink::of(crew.frame());
        let ages = ink
            .words
            .iter()
            .filter(|word| word.text.starts_with("FIS-B"));
        let below: Vec<f32> = ages.map(|word| word.at.y).collect();
        assert!(!below.is_empty(), "{page:?}: no ages");
        let last = ink.words.iter().filter(|word| word.text.ends_with(" min"));
        let lowest = last.fold(0.0_f32, |low, word| low.max(word.at.y));
        assert!(lowest < button.y, "{page:?}: {lowest} over {}", button.y);
    }
}

/// The map from above that is drawn last, and what the ages of the weather cover of it.
fn beneath_ages(crew: &Crew, ink: &Ink) -> (MapProjection, Rect) {
    let maps = crew.frame().maps();
    let from_above = maps.filter_map(|map| match &map.content {
        MapContent::TopDown(look) => Some(look.projection),
        _ => None,
    });
    let map = from_above.last().expect("a map");
    let mut words = ink.words_in(map.rect);
    let first = words.find(|word| word.text.starts_with("FIS-B"));
    let first = first.expect("the ages of the weather").at;
    let plate = |over: &Rect| over.contains(first) && (over.x - map.rect.x - 2.0).abs() < 0.1;
    let mut fills = ink.fills.iter().map(|fill| fill.over);
    (map, fills.find(plate).expect("a plate beneath the ages"))
}

/// What `word`, anchored at its middle, covers at least.
fn covers(word: &Word) -> Rect {
    let wide = word.text.len() as f32 * word.size * 0.42;
    Rect::centred(word.at, wide, word.size * 0.8)
}

/// Whether `word` is the identifier of a place on the map, or a line of its name.
fn names_a_place(crew: &Crew, word: &Word) -> bool {
    let planned = crew.flier.suite.fms.plan.points();
    let around = &crew.unit.cache.around;
    let airports = around.marks.iter().map(|mark| &mark.point);
    let navaids = around.navaids.iter().map(|mark| &mark.point);
    let shown = airports.chain(navaids).chain(&around.fixes);
    let mut places = shown.chain(planned);
    places.any(|place| {
        let line_of = word.text.len() > 2 && place.name.to_uppercase().contains(&word.text);
        place.ident == word.text || line_of
    })
}

/// A page with the ages of the weather on it, by the name it has in a message.
type Opened = (&'static str, fn(&mut Crew));

/// The maps with the ages in the corner where they stand and higher up, over a box there.
const HIGH_AND_LOW: [Opened; 4] = [
    ("map", |crew| show_page(crew, Page::Map)),
    ("map over the plan's box", |crew| {
        set_map(crew, |map| map.plan_info = true);
        show_page(crew, Page::Map);
    }),
    ("weather", |crew| show_page(crew, Page::Weather)),
    ("setup", |crew| {
        show_page(crew, Page::Map);
        map_setup(crew, 0);
    }),
];

#[test]
fn no_name_of_a_place_lies_beneath_the_ages_of_the_weather() {
    for (page, open) in HIGH_AND_LOW {
        // Whether the place stood above its symbol, to its right, or was not lettered.
        let mut stood = [0; 3];
        for ident in ["KELM", "FOXEY", "VPBRG"] {
            let mut crew = Crew::aboard();
            open(&mut crew);
            let place = crew.flier.world.named(ident, FIELD).remove(0).at;
            for [x, y] in [0.05, 0.5, 0.9, 1.06, 1.3]
                .into_iter()
                .flat_map(|x| [-0.1, 0.3, 0.7, 1.05].map(|y| [x, y]))
            {
                let (map, plate) = beneath_ages(&crew, &Ink::of(crew.frame()));
                let wanted = pt(plate.x + plate.w * x, plate.y + plate.h * y);
                let (at, middle) = (on_screen(&map, place), map.rect.centre());
                let there = pt(middle.x + at.x - wanted.x, middle.y + at.y - wanted.y);
                crew.unit.state.map.act(MapAct::Go(on_ground(&map, there)));
                crew.pass(0.5);
                let ink = Ink::of(crew.frame());
                let (map, plate) = beneath_ages(&crew, &ink);
                let at = on_screen(&map, place);
                let words = ink.words_in(map.rect);
                for word in words.filter(|word| names_a_place(&crew, word)) {
                    let over = covers(word);
                    let apart = over.x > plate.right()
                        || over.y > plate.bottom()
                        || over.bottom() < plate.y;
                    assert!(apart, "{page}: {word:?} under {plate:?}");
                }
                let near = |word: &&Word| {
                    let Point { x, y } = word.at;
                    word.text == ident && (x - at.x).abs() < 40.0 && (y - at.y).abs() < 60.0
                };
                let side = ink.words_in(map.rect).find(near);
                let side = side.map_or(2, |word| usize::from((word.at.y - at.y).abs() < 1.0));
                stood[side] += 1;
            }
        }
        assert!(stood.iter().all(|times| *times > 0), "{page}: {stood:?}");
    }
}

/// How high the middle of a name of the plan stands over the middle of its symbol, pixels: half
/// the symbol, the gap and half the plate.
const OVER: f32 = 10.5 + 3.0 + 10.0;

/// The plates with the name `ident` of a point of the plan on `map`.
fn plan_plates(ink: &Ink, map: &MapProjection, ident: &str) -> Vec<Rect> {
    let words = ink.words_in(map.rect).filter(|word| word.text == ident);
    let plates = words.filter_map(|word| {
        let round = |over: &Rect| {
            let at = over.centre();
            let is_middle = (at.x - word.at.x).hypot(at.y - word.at.y) < 0.1;
            is_middle && over.w > 24.0 && over.w < 90.0 && over.h > 14.0
        };
        ink.fills.iter().map(|fill| fill.over).find(round)
    });
    plates.collect()
}

fn overlap(a: Rect, b: Rect) -> bool {
    a.right() > b.x && b.right() > a.x && a.bottom() > b.y && b.bottom() > a.y
}

/// Has the map moved so that `place` is seen at `part` of the plate with the ages.
fn put_beneath(crew: &mut Crew, place: LatLon, part: [f32; 2]) -> (MapProjection, Rect) {
    // The ages may rise over what comes up beneath them while the map is moved.
    for _ in 0..3 {
        let (map, plate) = beneath_ages(crew, &Ink::of(crew.frame()));
        let wanted = pt(plate.x + plate.w * part[0], plate.y + plate.h * part[1]);
        let (at, middle) = (on_screen(&map, place), map.rect.centre());
        let there = pt(middle.x + at.x - wanted.x, middle.y + at.y - wanted.y);
        crew.unit.state.map.act(MapAct::Go(on_ground(&map, there)));
        crew.pass(0.5);
    }
    beneath_ages(crew, &Ink::of(crew.frame()))
}

/// Where the name `ident` of a point of the plan at `at` stands, clear of the `ages`.
fn named(crew: &Crew, (map, ages): (MapProjection, Rect), ident: &str, at: Point) -> Rect {
    assert!(map.rect.inset(4.0).contains(at), "{ident} at {at:?}");
    let near = |name: &Rect| {
        let name = name.centre();
        (name.x - at.x).abs() < 160.0 && (name.y - at.y).abs() < 160.0
    };
    let mut names = plan_plates(&Ink::of(crew.frame()), &map, ident).into_iter();
    let name = names.find(near);
    let name = name.unwrap_or_else(|| panic!("{ident} at {at:?} has no name"));
    assert!(!overlap(name, ages), "{ident} {name:?} beneath {ages:?}");
    assert!(map.rect.contains(name.centre()), "{ident} {name:?}");
    if (at.y - name.centre().y - OVER).abs() > 0.1 {
        // Over its symbol the edge of the map may cut it, as any name; moved, nothing does.
        let corners = [pt(name.x, name.y), pt(name.right(), name.bottom())];
        let whole = corners.iter().all(|corner| map.rect.contains(*corner));
        assert!(whole, "{ident} {name:?}");
        // Strips, buttons and scales come up beneath the ages.
        assert!(name.bottom() < ages.bottom() + 0.1, "{ident} {name:?}");
    }
    name
}

#[test]
fn a_point_of_the_plan_beneath_the_ages_of_the_weather_keeps_its_name() {
    for (page, open) in HIGH_AND_LOW {
        let mut crew = Crew::aboard();
        open(&mut crew);
        // Over the symbol, beside it, and beside the ages.
        let mut stood = [0; 3];
        let plan = crew.flier.suite.fms.plan.clone();
        for place in plan.points() {
            for part in [0.05, 0.25, 0.45, 0.65, 0.95, 1.1]
                .into_iter()
                .flat_map(|x| [-0.05, 0.1, 0.5, 0.9, 1.05].map(|y| [x, y]))
            {
                let seen = put_beneath(&mut crew, place.at, part);
                let at = on_screen(&seen.0, place.at);
                // The map can end right beneath the ages.
                if !seen.0.rect.inset(4.0).contains(at) {
                    continue;
                }
                let name = named(&crew, seen, &place.ident, at);
                let off = pt(name.centre().x - at.x, name.centre().y - at.y);
                let over = off.y < -name.h && off.x.abs() < 8.0;
                let beside = off.y.abs() < 1.0 && off.x.abs() < name.w / 2.0 + 16.0;
                stood[if over { 0 } else { usize::from(!beside) + 1 }] += 1;
            }
        }
        assert!(stood.iter().all(|times| *times > 0), "{page}: {stood:?}");
    }
}

#[test]
fn many_points_of_the_plan_beneath_the_ages_have_names_clear_of_each_other() {
    for (page, open) in HIGH_AND_LOW {
        let mut crew = Crew::aboard();
        open(&mut crew);
        let first = crew.flier.suite.fms.plan.points().next().unwrap().clone();
        crew.on_own_plan();
        let (map, ages) = put_beneath(&mut crew, first.at, [0.2, 0.2]);
        for index in 0..6_u8 {
            let mut point = first.clone();
            let [right, down] = [index % 2, index].map(f32::from);
            let part = [0.3 + right * 0.2, 0.1 + down * 0.16];
            let at = pt(ages.x + ages.w * part[0], ages.y + ages.h * part[1]);
            point.ident = format!("LOW{index}");
            point.at = on_ground(&map, at);
            let insert = PlanEdit::Insert(usize::from(index), Box::new(point));
            crew.flier.send(Command::Plan(PlanCommand::Edit(insert)));
        }
        crew.look();
        let seen = beneath_ages(&crew, &Ink::of(crew.frame()));
        let points = crew.flier.suite.fms.plan.points();
        let points = points.filter(|point| point.ident.starts_with("LOW"));
        let names = points.map(|point| {
            let at = on_screen(&seen.0, point.at);
            (at, named(&crew, seen, &point.ident, at))
        });
        let names: Vec<(Point, Rect)> = names.collect();
        assert_eq!(names.len(), 6);
        let mut moved = 0;
        for (index, (at, name)) in names.iter().enumerate() {
            // Two that stand over their symbols may touch, as anywhere on a map.
            let is_moved = |at: &Point, name: &Rect| (at.y - name.centre().y - OVER).abs() > 0.1;
            let mut others = names
                .iter()
                .enumerate()
                .filter(|(other, _)| *other != index);
            let touches = others.any(|(_, (_, other))| overlap(*name, *other));
            assert!(
                !(is_moved(at, name) && touches),
                "{page} {index}: {names:?}"
            );
            moved += usize::from(is_moved(at, name));
        }
        assert!(moved > 1, "{page}: {names:?}");
    }
}

/// Where the floors at the surface stand on `map`, each the foot of the limits of an airspace.
fn floors(crew: &Crew, map: &MapProjection) -> Vec<Point> {
    let ink = Ink::of(crew.frame());
    let words = ink.words_in(map.rect).filter(|word| word.text == "SFC");
    words.map(|word| word.at).collect()
}

#[test]
fn the_limits_of_an_airspace_make_way_for_a_name_of_the_plan() {
    let covers = |floor: Point| Rect::centred(pt(floor.x, floor.y - 12.0), 24.0, 36.0);
    let mut met = 0;
    for (page, open) in HIGH_AND_LOW {
        let mut crew = Crew::aboard();
        open(&mut crew);
        crew.on_own_plan();
        let (map, _) = beneath_ages(&crew, &Ink::of(crew.frame()));
        // Not every page letters limits.
        let Some(floor) = floors(&crew, &map).first().copied() else {
            continue;
        };
        met += 1;
        // They stand right beside the ages.
        let (map, ages) = put_beneath(&mut crew, on_ground(&map, floor), [1.25, 0.5]);
        let beside = Rect::new(ages.right(), ages.y, 60.0, ages.h);
        let mut stood = floors(&crew, &map).into_iter();
        let stood = stood.find(|floor| beside.contains(*floor));
        let stood = stood.expect("limits beside the ages");
        // The name of a point beneath the ages has its first place there too.
        let mut point = crew.flier.suite.fms.plan.points().next().unwrap().clone();
        point.ident = "LIMIT".to_owned();
        point.at = on_ground(&map, pt(ages.right() - 12.0, stood.y - 12.0));
        let insert = PlanEdit::Insert(0, Box::new(point.clone()));
        crew.flier.send(Command::Plan(PlanCommand::Edit(insert)));
        crew.look();
        let seen = beneath_ages(&crew, &Ink::of(crew.frame()));
        let name = named(&crew, seen, &point.ident, on_screen(&seen.0, point.at));
        assert!(overlap(name, covers(stood)), "{page}: {name:?} {stood:?}");
        let clear = |floor: &Point| !overlap(name, covers(*floor));
        let floors = floors(&crew, &seen.0);
        assert!(floors.iter().all(clear), "{page}: {name:?} {floors:?}");
    }
    assert!(met > 1, "{met}");
}
