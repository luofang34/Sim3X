//! Where the pages of the balance and of the messages have their panels and rows, and the
//! window of the autopilot its buttons.

use sim_glass::{Rect, Rgba8, Theme};

use sim3x_avionics::command::Command;
use sim3x_avionics::suite::afcs::AfcsKey;
use sim3x_avionics::suite::load::LoadCommand;

use super::super::crew::Crew;
use super::super::ink::Ink;
use super::super::painted::{Mark, Shape};
use super::{assert_near, button, from, placed, window};
use crate::unit::act::{Act, Entry, NumberFor, Popup, Tool};

const PAGE: Rect = Rect::new(720.0, 60.0, 560.0, 686.0);

/// The rectangle round the corners of `mark`.
fn round(mark: &Mark) -> Rect {
    let span = |along: fn(&sim_glass::Point) -> f32| {
        let places = mark.at.iter().map(along);
        let least = places.clone().fold(f32::MAX, f32::min);
        (least, places.fold(f32::MIN, f32::max) - least)
    };
    let ((x, w), (y, h)) = (span(|at| at.x), span(|at| at.y));
    Rect::new(x, y, w, h)
}

/// The frames on the page as wide as `wide`, the highest on the page first.
fn frames(crew: &Crew, wide: f32) -> Vec<[f32; 4]> {
    let painted = crew.painted();
    let outlines = painted.iter().filter(|mark| mark.shape == Shape::Outline);
    let rects = outlines
        .map(round)
        .filter(|rect| PAGE.contains(rect.centre()));
    let mut frames: Vec<[f32; 4]> = rects
        .filter(|rect| (rect.w - wide).abs() < 1.5)
        .map(|rect| from(PAGE, rect))
        .collect();
    frames.sort_by(|a, b| a[1].total_cmp(&b[1]));
    frames.dedup();
    frames
}

/// Page 368.
#[test]
fn the_stations_are_in_rows_beneath_the_graph() {
    let mut crew = Crew::aboard();
    crew.open(Popup::Tool(Tool::WeightBalance));
    let panels = frames(&crew, 550.0);
    let [graph, stations] = panels.as_slice() else {
        panic!("{panels:?}");
    };
    assert_near("graph", *graph, [9.0, 50.0, 550.0, 309.0]);
    assert_near("stations", *stations, [9.0, 365.0, 550.0, 309.0]);
    let rows = frames(&crew, 528.0);
    assert_near("empty aircraft", rows[0], [20.0, 402.5, 528.0, 83.0]);
    assert_near("station", rows[1], [20.0, 493.5, 528.0, 83.0]);
    let entry = Act::Enter(Entry::Number(NumberFor::Station(0)));
    let button = placed(&crew, PAGE, |act| *act == entry);
    assert_near("load", button, [403.5, 494.5, 140.0, 81.0]);
}

/// Page 368: the grid is open at its right side and at its foot, where no figure stands, and
/// the category is named about one place however long its name is.
#[test]
fn the_graph_of_the_balance_is_open_at_its_right_side_and_foot() {
    let mut crew = Crew::aboard();
    crew.open(Popup::Tool(Tool::WeightBalance));
    let named = |crew: &Crew, name: &str| {
        let at = crew.words(name)[0].middle();
        [at.x - PAGE.x, at.y - PAGE.y, 0.0, 0.0]
    };
    let category = named(&crew, "Normal Category");
    assert_near("category", category, [433.0, 115.5, 0.0, 0.0]);
    let grid = |crew: &Crew| {
        let marks = crew.painted().into_iter().filter(|mark| {
            mark.shape == Shape::Stroke && mark.colour == Theme::RULE && mark.at.len() == 2
        });
        let within = marks.filter(|mark| {
            let graph = Rect::new(PAGE.x, PAGE.y + 140.0, PAGE.w, 200.0);
            graph.contains(mark.at[0])
        });
        within
            .map(|mark| from(PAGE, round(&mark)))
            .collect::<Vec<_>>()
    };
    let lines = grid(&crew);
    let (mut up, across): (Vec<_>, Vec<_>) = lines.into_iter().partition(|line| line[2] < 0.1);
    up.sort_by(|a, b| a[0].total_cmp(&b[0]));
    assert_near("first line up", up[0], [78.0, 155.0, 0.0, 178.0]);
    for line in &across {
        assert_near("line across", *line, [68.5, line[1], 468.0, 0.0]);
    }
    assert!(
        across.iter().all(|line| line[1] < 333.0 - 12.0),
        "{across:?}"
    );
    assert!(up.iter().all(|line| line[0] < 536.0 - 12.0), "{up:?}");
    crew.flier
        .send(Command::Load(LoadCommand::Station(1, 900.0)));
    crew.flier
        .send(Command::Load(LoadCommand::Station(0, 340.0)));
    crew.look();
    let out = named(&crew, "Out Of Range");
    assert_near("out of range", out, [433.0, 115.5, 0.0, 0.0]);
}

/// Page 337.
#[test]
fn a_message_is_in_a_row_beneath_the_line_of_the_title() {
    let mut crew = Crew::aboard();
    crew.flier.fault = |sensed| {
        sensed.demonstration = true;
        sensed.gps = None;
    };
    crew.pass(2.0);
    crew.open(Popup::Messages);
    let panels = frames(&crew, 550.0);
    assert_near("panel", panels[0], [5.0, 134.0, 550.0, 418.0]);
    let rows = frames(&crew, 529.0);
    assert!(rows.len() > 1, "{rows:?}");
    for (index, row) in rows.iter().enumerate() {
        let y = 134.0 + 40.0 + index as f32 * 54.0;
        assert_near("message", *row, [15.0, y, 529.0, 46.0]);
    }
    let first = crew.flier.suite.alerts.messages[0].text.clone();
    let words = Ink::of(crew.frame()).words;
    let word = words.iter().find(|word| word.text == first).unwrap();
    assert_eq!(word.colour, Theme::WHITE);
    let at = [word.at.x - PAGE.x, word.at.y - PAGE.y, 0.0, 0.0];
    assert_near("words", at, [21.0, 196.0, 0.0, 0.0]);
}

/// Page 298. The figure begins 4.5 pixels beneath the top of the window and 3 right of its
/// left side, and does not show its foot: the window is as high as that of a radio (page 99).
/// This aircraft has no yaw damper, so the first row stands over the others.
#[test]
fn the_buttons_of_the_autopilot_are_spread_as_in_the_figure() {
    let mut crew = Crew::aboard();
    crew.open(Popup::ModeController);
    let around = window(&crew);
    assert_near(
        "window",
        [0.0, 0.0, around.w, around.h],
        [0.0, 0.0, 514.0, 637.0],
    );
    let rows = [
        [
            AfcsKey::Autopilot,
            AfcsKey::Director,
            AfcsKey::Protection(false),
            AfcsKey::Level,
        ],
        [
            AfcsKey::Heading,
            AfcsKey::Track,
            AfcsKey::Navigation,
            AfcsKey::Approach,
        ],
        [
            AfcsKey::Airspeed,
            AfcsKey::Altitude,
            AfcsKey::VerticalSpeed,
            AfcsKey::Descent,
        ],
    ];
    let mut dim = Vec::new();
    for (row, top) in rows.into_iter().zip([70.0, 228.0, 386.0]) {
        for (key, left) in row.into_iter().zip([40.0, 156.0, 272.0, 388.0]) {
            let does = Act::Send(Command::Afcs(key));
            // One that would do nothing now is dim and takes no finger.
            if !crew.unit.hits.iter().any(|hit| hit.action == does) {
                dim.push(key);
                continue;
            }
            let place = button(&crew, |act| *act == does);
            assert_near("mode", place, [left + 3.0, top + 4.5, 80.0, 80.0]);
        }
    }
    assert_eq!(dim, [AfcsKey::Descent], "there is no profile to follow");
    let ink = Ink::of(crew.frame());
    for (name, x, y) in [
        ("AP", 80.0, 105.0),
        ("VNAV", 428.0, 421.0),
        ("Nose", 80.0, 533.0),
    ] {
        let word = ink.words_in(around).find(|word| word.text == name).unwrap();
        let place = [word.at.x - around.x - 3.0, word.at.y - around.y - 4.5];
        let near = (place[0] - x).abs() < 1.5 && (place[1] - y).abs() < 1.5;
        assert!(near, "{name}: {place:?}");
    }
    let rules = crew.painted_in(around, Rgba8::rgb(171, 171, 171));
    let lines: Vec<f32> = rules
        .iter()
        .map(|mark| mark.at[0].y - around.y - 4.5)
        .collect();
    assert_eq!(lines, [189.5, 347.5]);
}
