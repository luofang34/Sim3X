//! The display, worked from outside as its host does it, and what it draws read back.

use std::collections::BTreeMap;
use std::time::Duration;

use sim_glass::{Faces, Knob, KnobRing, Point, Rect, Rgba8, Theme, TouchPhase, UnitInput, pt};
use sim3x::unit::DisplayUnit;
use sim3x_avionics::Suite;
use sim3x_avionics::command::Command;
use sim3x_avionics::navdata::NavDb;

// The display's own tests read more of a frame than those of an adapter.
#[allow(dead_code)]
#[path = "../../../../../crates/sim3x/src/unit/tests/ink.rs"]
mod ink;

use ink::Ink;

/// The pages, by the turns of the knob from the map to each.
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)] // No adapter feeds all of them.
pub(crate) enum Page {
    Map = 0,
    Waypoint = 2,
    Weather = 4,
    Traffic = 6,
}

/// What the display draws from: the avionics and the database.
pub(crate) type Aboard<'a> = (&'a Suite, &'a dyn NavDb);

/// The display and its last picture.
pub(crate) struct Screen {
    unit: DisplayUnit,
    now: Duration,
    ink: Ink,
}

#[allow(dead_code)] // Not every adapter works all of it.
impl Screen {
    /// The display as it is switched on, which tells of its databases.
    pub(crate) fn at_startup(aboard: Aboard<'_>) -> Self {
        let mut screen = Self {
            unit: DisplayUnit::new(Faces::load().unwrap()),
            now: Duration::from_secs(5),
            ink: Ink::default(),
        };
        screen.look(aboard);
        screen
    }

    /// The display on `page`, after its start.
    pub(crate) fn on(page: Page, aboard: Aboard<'_>) -> Self {
        let mut screen = Self::at_startup(aboard);
        screen.unit.pass_startup();
        screen.look(aboard);
        screen.turn(KnobRing::Outer, page as i32, aboard);
        screen
    }

    /// Draws for long enough that everything looked up is there.
    pub(crate) fn look(&mut self, (suite, db): Aboard<'_>) {
        for _ in 0..4 {
            self.now += Duration::from_millis(600);
            self.ink = Ink::of(&self.unit.draw(suite, db, self.now).unwrap());
            assert_eq!(self.unit.refused(), None);
        }
    }

    /// Works the display, which asks nothing of the avionics for it.
    fn work(&mut self, input: &UnitInput<sim3x::unit::Key>, aboard: Aboard<'_>) {
        let asked = self.asked(input, aboard);
        assert!(asked.is_empty(), "{asked:?}");
    }

    fn asked(
        &mut self,
        input: &UnitInput<sim3x::unit::Key>,
        (suite, db): Aboard<'_>,
    ) -> Vec<Command> {
        self.now += Duration::from_millis(40);
        self.unit.handle(input, suite, db, self.now)
    }

    /// Turns the knob of the pages, or zooms with its inner ring.
    pub(crate) fn turn(&mut self, ring: KnobRing, detents: i32, aboard: Aboard<'_>) {
        let knob = Knob::Right;
        let turn = UnitInput::Turn {
            knob,
            ring,
            detents,
        };
        self.work(&turn, aboard);
        self.look(aboard);
    }

    /// Moves a finger along `way`.
    pub(crate) fn finger(&mut self, way: [Point; 2], aboard: Aboard<'_>) {
        let steps = [
            (TouchPhase::Down, way[0]),
            (TouchPhase::Move, way[1]),
            (TouchPhase::Up, way[1]),
        ];
        for (phase, at) in steps {
            let finger = 0;
            self.work(&UnitInput::Touch { finger, phase, at }, aboard);
            self.look(aboard);
        }
    }

    /// Where the word `text` stands, which is once in `place`.
    pub(crate) fn place_of(&self, text: &str, place: Rect) -> Point {
        let words = self.ink.words_in(place).filter(|word| word.text == text);
        let [at] = words.map(|word| word.at).collect::<Vec<_>>()[..] else {
            panic!("{text} does not stand there once: {:?}", self.words(place));
        };
        at
    }

    /// Touches the display at `at`.
    pub(crate) fn tap(&mut self, at: Point, aboard: Aboard<'_>) {
        self.finger([at, at], aboard);
    }

    /// Touches the button named `name`, which is once on the display. Returns what the display
    /// asks of the avionics.
    pub(crate) fn press(&mut self, name: &str, aboard: Aboard<'_>) -> Vec<Command> {
        let (at, finger) = (self.place_of(name, ALL), 0);
        let touches = [TouchPhase::Down, TouchPhase::Up];
        let touches = touches.map(|phase| UnitInput::Touch { finger, phase, at });
        let asked = touches.iter().flat_map(|touch| self.asked(touch, aboard));
        asked.collect()
    }

    /// Touches a tab of the page, whose name begins with `name`. A tab further down is drawn
    /// up first, by as many strokes as a crew needs for it.
    pub(crate) fn tab(&mut self, name: &str, aboard: Aboard<'_>) {
        for _ in 0..3 {
            if self.words(TABS).contains(&name) {
                break;
            }
            self.finger([pt(1_240.0, 680.0), pt(1_240.0, 80.0)], aboard);
        }
        self.tap(self.place_of(name, TABS), aboard);
    }

    /// The two ends of the line of the horizon, the left one first: the longest white line
    /// there is.
    pub(crate) fn horizon(&self) -> [Point; 2] {
        let lines = self.ink.lines_of(Theme::WHITE);
        let ends = lines.filter_map(|line| <[Point; 2]>::try_from(line.points.as_slice()).ok());
        let long = |[a, b]: &[Point; 2]| (a.x - b.x).hypot(a.y - b.y);
        let mut ends = ends.max_by(|a, b| long(a).total_cmp(&long(b))).unwrap();
        ends.sort_by(|a, b| a.x.total_cmp(&b.x));
        ends
    }

    /// Where the deviation bar of `colour` stands on the compass, from the middle to the right
    /// as a part of the way to the outer dot.
    pub(crate) fn deviation(&self, colour: Rgba8) -> f32 {
        let rings = self.ink.rings.iter();
        let dots = rings.filter(|ring| ring.colour == Theme::WHITE && ring.radius == 4.2);
        let dots: Vec<Point> = dots.map(|dot| dot.at).collect();
        assert_eq!(dots.len(), 4, "the course and its scale");
        let of = |part: fn(&Point) -> f32| dots.iter().map(part).sum::<f32>() / 4.0;
        let middle = pt(of(|dot| dot.x), of(|dot| dot.y));
        let away = |at: &Point| (at.x - middle.x).hypot(at.y - middle.y);
        let outer = dots.iter().map(away).fold(0.0, f32::max);
        let fills = self.ink.fills.iter();
        let bars = fills.filter(|fill| {
            let long = fill.over.w.hypot(fill.over.h);
            let bar = fill.corners == 4 && (135.0..150.0).contains(&long);
            bar && fill.colour == colour && away(&fill.at) < 1.2 * outer
        });
        let bars: Vec<Point> = bars.map(|bar| bar.at).collect();
        let [bar] = bars[..] else {
            panic!("one bar of {colour:?} and not {bars:?}");
        };
        // The course is to lie up the display, or right and left mean nothing.
        assert!((bar.y - middle.y).abs() < 0.2 * outer, "{bar:?}");
        (bar.x - middle.x) / outer
    }

    /// Which way the arrows of `colour` in `place` point, from the left one on: to the right
    /// and down.
    pub(crate) fn arrows(&self, place: Rect, colour: Rgba8) -> Vec<[i32; 2]> {
        let heads = self.ink.fills.iter();
        let heads = heads
            .filter(|fill| fill.colour == colour && fill.corners == 3 && place.contains(fill.at));
        let mut found: Vec<(f32, [i32; 2])> = heads
            .map(|head| {
                let far = |line: &&ink::Line| {
                    let [a, b] = [line.points[0], line.points[1]];
                    let middle = pt((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
                    (middle.x - head.at.x).hypot(middle.y - head.at.y)
                };
                let shafts = self.ink.lines_of(colour);
                let shaft = shafts.min_by(|a, b| far(a).total_cmp(&far(b))).unwrap();
                let [a, b] = [shaft.points[0], shaft.points[1]];
                let from = pt((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
                let [right, down] = [head.at.x - from.x, head.at.y - from.y];
                let way = [right, down].map(|part| {
                    if part.abs() < 0.5 {
                        0
                    } else {
                        part.signum() as i32
                    }
                });
                (from.x, way)
            })
            .collect();
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found.into_iter().map(|(_, way)| way).collect()
    }

    /// The words in `place`.
    pub(crate) fn words(&self, place: Rect) -> Vec<&str> {
        let words = self.ink.words_in(place);
        words.map(|word| word.text.as_str()).collect()
    }

    /// The paint of every line in `place`: its colour, and its width in tenths of a pixel.
    pub(crate) fn paints(&self, place: Rect) -> BTreeMap<([u8; 4], u32), usize> {
        let mut paints = BTreeMap::new();
        let begins = |line: &&ink::Line| line.points.first().is_some_and(|at| place.contains(*at));
        for line in self.ink.lines.iter().filter(begins) {
            let of = line.colour;
            let paint = ([of.r, of.g, of.b, of.a], (line.width * 10.0) as u32);
            *paints.entry(paint).or_default() += line.points.len();
        }
        paints
    }

    /// How many lines and fills of `colour` are in `place`.
    pub(crate) fn marks(&self, place: Rect, colour: Rgba8) -> usize {
        let begins = |line: &&ink::Line| line.points.first().is_some_and(|at| place.contains(*at));
        let fills = self.ink.fills.iter();
        let fills = fills.filter(|fill| fill.colour == colour && place.contains(fill.at));
        let lines = self.ink.lines_of(colour).filter(begins);
        lines.count() + fills.count()
    }
}

/// The whole display.
#[allow(dead_code)]
pub(crate) const ALL: Rect = Rect::new(0.0, 0.0, 1_280.0, 768.0);
/// The page, right of the flight display, without the bars above and beneath it.
#[allow(dead_code)]
pub(crate) const PAGE: Rect = Rect::new(720.0, 60.0, 560.0, 650.0);
/// Strokes of a finger that bring the last of the tabs in sight.
#[allow(dead_code)] // Not every adapter turns to a tab.
const TAB_STROKES: usize = 5;
/// The column of tabs at the right of a page.
pub(crate) const TABS: Rect = Rect::new(1_200.0, 60.0, 80.0, 650.0);
