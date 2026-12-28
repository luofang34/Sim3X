//! A crew that sees what is drawn and touches it.

use std::time::Duration;

use indicate_instrument_scene::{Cmd, SceneCmds};
use sim_glass::{Faces, Knob, KnobRing, Point, TouchPhase, UnitFrame, UnitInput, pt};

use super::ink::Ink;
use super::painted::follows;
use crate::unit::act::{Act, KeyCap, PlanWindow, Popup};
use crate::unit::data_bar::HEIGHT;
use crate::unit::{DisplayUnit, HostTerrain, Key};
use sim3x_avionics::command::Command;
use sim3x_avionics::demo::Flier;
use sim3x_avionics::suite::fms::{PlanCommand, PlanSource};

/// The crew, its display and the aircraft it flies in.
pub(super) struct Crew {
    pub(super) unit: DisplayUnit,
    pub(super) flier: Flier,
    pub(super) now: Duration,
    frame: UnitFrame,
}

impl Crew {
    /// As power comes on.
    pub(super) fn at_startup() -> Self {
        Self::at_startup_of(Flier::touring())
    }

    /// As power comes on in the aircraft of `flier`.
    pub(super) fn at_startup_of(flier: Flier) -> Self {
        let mut crew = Self {
            unit: DisplayUnit::new(Faces::load().unwrap()),
            flier,
            now: Duration::from_secs(5),
            frame: UnitFrame::default(),
        };
        crew.look();
        crew
    }

    /// With the instruments up, beside the map.
    pub(super) fn aboard() -> Self {
        let mut crew = Self::at_startup();
        crew.unit.pass_startup();
        crew.look();
        crew
    }

    /// Navigates by the display's own plan, which is the one that is changed on its pages.
    pub(super) fn on_own_plan(&mut self) {
        let own = PlanCommand::Source(PlanSource::Internal);
        self.flier.send(Command::Plan(own));
        self.look();
    }

    /// Opens the external navigator from the main menu.
    pub(super) fn at_navigator(&mut self) {
        self.unit.state.popups.clear();
        self.key(Key::Menu);
        self.key(Key::Menu);
        self.tap(&Act::Instead(Popup::Plan(PlanWindow::Navigator)));
    }

    /// Has its host draw all the ground ahead from now on.
    pub(super) fn over_ground(mut self) -> Self {
        self.unit.set_terrain(HostTerrain::Whole);
        self.look();
        self
    }

    /// Draws the display.
    pub(super) fn look(&mut self) {
        let Self { unit, flier, .. } = self;
        self.frame = unit.draw(&flier.suite, &flier.world, self.now).unwrap();
        assert_eq!(unit.refused(), None);
        assert_eq!(unit.buffers.rimless(), None);
    }

    /// Flies on for `seconds` and looks again.
    pub(super) fn pass(&mut self, seconds: f64) {
        self.flier.fly(seconds);
        self.now += Duration::from_secs_f64(seconds);
        self.look();
    }

    pub(super) fn frame(&self) -> &UnitFrame {
        &self.frame
    }

    pub(super) fn scene_bytes(&self) -> usize {
        let scenes = self.frame.sheets.iter().flat_map(|sheet| &sheet.scenes);
        scenes.map(|slot| slot.scene.len()).sum()
    }

    /// How often `text` is lettered on the whole display.
    pub(super) fn lettered(&self, text: &str) -> usize {
        let mut words: Vec<(String, Point)> = Vec::new();
        for word in Ink::of(self.frame()).words {
            match words.last_mut() {
                Some((unit, from)) if follows((unit, *from), (&word.text, word.at)) => {
                    unit.push_str(&word.text);
                }
                _ => words.push((word.text, word.at)),
            }
        }
        words
            .iter()
            .map(|(word, _)| word.matches(text).count())
            .sum()
    }

    /// How often `text` alone is lettered on the bar along the top.
    pub(super) fn marked(&self, text: &str) -> usize {
        let scenes = self.frame().sheets.iter().flat_map(|sheet| &sheet.scenes);
        let drawn = scenes.flat_map(|slot| SceneCmds::new(&slot.scene).unwrap());
        drawn
            .filter(|command| {
                matches!(command, Ok(Cmd::Text { y, text: lettered, .. })
                    if *y < HEIGHT && *lettered == text)
            })
            .count()
    }

    pub(super) fn top(&self) -> Option<&Popup> {
        self.unit.state.popups.last()
    }

    pub(super) fn input(&mut self, input: UnitInput<Key>) {
        let Self { unit, flier, .. } = self;
        let commands = unit.handle(&input, &flier.suite, &flier.world, self.now);
        for command in commands {
            self.flier.send(command);
        }
        self.now += Duration::from_millis(40);
    }

    /// Gives the avionics time to do what was asked and looks again.
    fn settle(&mut self) {
        self.pass(0.1);
    }

    /// Moves a finger through `places`, lifting it at the last.
    pub(super) fn finger(&mut self, places: &[Point]) {
        for (index, at) in places.iter().enumerate() {
            let phase = if index == 0 {
                TouchPhase::Down
            } else {
                TouchPhase::Move
            };
            self.touch(0, phase, *at);
        }
        if let Some(at) = places.last() {
            self.touch(0, TouchPhase::Up, *at);
        }
        self.settle();
    }

    pub(super) fn touch(&mut self, finger: u32, phase: TouchPhase, at: Point) {
        self.input(UnitInput::Touch { finger, phase, at });
    }

    /// The place that reaches the topmost region `wanted` accepts, if one can be reached.
    pub(super) fn place(&self, wanted: impl Fn(&Act) -> bool) -> Option<Point> {
        let hits = &self.unit.hits;
        let screen = crate::unit::painter::SCREEN;
        hits.iter().enumerate().rev().find_map(|(index, hit)| {
            if !wanted(&hit.action) {
                return None;
            }
            let above = |at: Point| {
                let mut later = hits.iter().skip(index + 1);
                later.any(|other| other.rect.contains(at))
            };
            // The middle first, then a grid of other places a finger may try.
            let places = [5_u8, 2, 8, 1, 9, 3, 7];
            let share = |tenths: u8| f32::from(tenths) / 10.0;
            places
                .iter()
                .flat_map(|y| places.iter().map(move |x| (*x, *y)))
                .map(|(x, y)| {
                    pt(
                        hit.rect.x + hit.rect.w * share(x),
                        hit.rect.y + hit.rect.h * share(y),
                    )
                })
                .find(|at| screen.contains(*at) && !above(*at))
        })
    }

    pub(super) fn offers(&self, wanted: impl Fn(&Act) -> bool) -> bool {
        self.place(wanted).is_some()
    }

    /// Whether what `wanted` accepts has every word of `text` lettered on it.
    pub(super) fn is_called(&self, wanted: impl Fn(&Act) -> bool, text: &str) -> bool {
        let at = self.place(&wanted).unwrap();
        let mut hits = self.unit.hits.iter().rev();
        let button = hits.find(|hit| wanted(&hit.action) && hit.rect.contains(at));
        let button = button.unwrap().rect;
        let on_it = Ink::of(self.frame());
        let on_it: Vec<_> = on_it.words_in(button).collect();
        let mut words = text.split_whitespace();
        words.all(|word| {
            let mut lines = on_it.iter();
            lines.any(|line| line.text.split_whitespace().any(|part| part == word))
        })
    }

    /// Whether `name` is lettered to the left of what `wanted` accepts, in the same row.
    pub(super) fn is_row_of(&self, wanted: impl Fn(&Act) -> bool, name: &str) -> bool {
        let field = self.place(wanted).unwrap();
        let names = self.words(name);
        let mut names = names.iter().map(super::painted::Mark::middle);
        names.any(|at| at.x < field.x && (at.y - field.y).abs() < 2.0)
    }

    /// Touches what `wanted` accepts.
    pub(super) fn tap_on(&mut self, wanted: impl Fn(&Act) -> bool) {
        let at = self.place(wanted);
        assert!(at.is_some(), "nothing like that to touch");
        self.finger(&[at.unwrap()]);
    }

    /// Touches what does `act`. The main menu is drawn up to it when it is below its foot.
    pub(super) fn tap(&mut self, act: &Act) {
        if self.top() == Some(&Popup::MainMenu) && !self.offers(|other| other == act) {
            let ways = [600.0, 500.0, 400.0].map(|y| pt(1000.0, y));
            self.finger(&ways);
        }
        assert!(self.offers(|other| other == act), "no {act:?} to touch");
        self.tap_on(|other| other == act);
    }

    /// Opens a window.
    pub(super) fn open(&mut self, popup: Popup) {
        self.unit.state.open(popup);
        self.look();
    }

    /// Types on the open keypad and enters.
    pub(super) fn enter(&mut self, typed: &str) {
        for letter in typed.chars() {
            self.tap(&Act::Key(KeyCap::Type(letter)));
        }
        self.tap(&Act::Key(KeyCap::Enter));
    }

    pub(super) fn key(&mut self, key: Key) {
        self.input(UnitInput::Key(key));
        self.settle();
    }

    pub(super) fn hold(&mut self, key: Key) {
        self.input(UnitInput::HoldKey(key));
        self.settle();
    }

    pub(super) fn turn(&mut self, knob: Knob, inner: bool, detents: i32) {
        let ring = if inner {
            KnobRing::Inner
        } else {
            KnobRing::Outer
        };
        self.input(UnitInput::Turn {
            knob,
            ring,
            detents,
        });
        self.settle();
    }

    pub(super) fn page_knob(&mut self, pages: i32) {
        self.turn(Knob::Right, false, pages);
    }

    pub(super) fn press(&mut self, knob: Knob) {
        self.input(UnitInput::Press(knob));
        self.settle();
    }
}
