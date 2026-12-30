//! Where the page with the position has what stands on it.

use sim_glass::{Rect, Theme};

use sim3x_avionics::sensed::Reception;

use super::super::album::show_page;
use super::super::crew::Crew;
use super::super::painted::Shape;
use super::{assert_near, placed};
use crate::unit::act::{Act, Page, Popup, Tabs};

const PAGE: Rect = Rect::new(720.0, 60.0, 560.0, 652.0);

/// Page 30, whose figure has the width of ours at 1.39 times its size and ends higher: the
/// head of the page is as it is there.
#[test]
fn the_head_of_the_information_page_is_as_in_the_figure() {
    let mut crew = Crew::aboard();
    show_page(&mut crew, Page::Info);
    let marks = placed(&crew, PAGE, |act| {
        matches!(act, Act::Open(Popup::Confirm { .. }))
    });
    assert_near("position", marks, [9.0, 30.2, 141.0, 42.7]);
    for (index, x) in [(0, 50.4), (1, 321.0)] {
        let tab = placed(&crew, PAGE, |act| *act == Act::Tab(Tabs::Info, index));
        assert_near("tab", tab, [x, 145.0, 188.0, 35.6]);
    }
    let place = |word: &str| {
        let word = crew.words(word).remove(0).at[0];
        [word.x - PAGE.x, word.y - PAGE.y, 0.0, 0.0]
    };
    assert_near("title", place("Current Position"), [280.0, 14.8, 0.0, 0.0]);
    assert_near("accuracy", place("Accuracy"), [495.0, 40.9, 0.0, 0.0]);
    // What lies lower is as much lower as the panel is higher than in the figure.
    let longer = (652.0 - 182.5) / 379.5;
    let down = |y: f32| 180.5 + (y - 180.5) * longer;
    assert_near("date", place("Date"), [369.0, down(260.2) - 19.5, 0.0, 0.0]);
    let north = crew.words("N");
    let north = north
        .iter()
        .find(|word| PAGE.contains(word.at[0]) && word.at[0].y > PAGE.y + 181.0);
    let north = north.unwrap().at[0];
    let found = [north.x - PAGE.x, north.y - PAGE.y, 0.0, 0.0];
    assert_near("north", found, [144.5, down(249.0 - 53.2), 0.0, 0.0]);
}

/// Pages 30 and 32: a place for each of twelve satellites, with a bar for those heard.
#[test]
fn a_bar_for_each_satellite_stands_over_its_number() {
    let mut crew = Crew::aboard();
    show_page(&mut crew, Page::Info);
    let satellites = crew.flier.suite.sensed.satellites.clone();
    let base = PAGE.y + 180.5 + 349.2 * (652.0 - 182.5) / 379.5;
    let painted = crew.painted();
    for (index, satellite) in satellites.iter().take(12).enumerate() {
        let at = PAGE.x + 11.5 + index as f32 * 45.3;
        let numbers = crew.words(&format!("{:02}", satellite.prn));
        let numbers: Vec<_> = numbers.iter().map(|word| word.at[0]).collect();
        let beneath = numbers.iter().find(|at| PAGE.contains(**at) && at.y > base);
        assert!((beneath.unwrap().x - at - 20.0).abs() < 2.0, "{index}");
        let lit = painted.iter().filter(|mark| {
            let ends = mark.at.iter().any(|corner| (corner.y - base).abs() < 1.0);
            let there = mark.middle().x > at && mark.middle().x < at + 40.0;
            mark.shape == Shape::Filled && ends && there && mark.colour != Theme::WINDOW
        });
        let is_usable = satellite.reception > Reception::Collecting;
        assert_eq!(lit.count() > 0, is_usable, "{index}");
    }
}

/// 190-02472-00 Rev. G, "Viewing GPS receiver status information": the ground under the number is
/// that of the bar, and there is none before the data are collected.
#[test]
fn a_satellite_has_the_colour_of_how_far_the_receiver_is_with_it() {
    let mut crew = Crew::aboard();
    show_page(&mut crew, Page::Info);
    crew.flier.fault = |sensed| {
        for (satellite, reception) in sensed.satellites.iter_mut().zip([
            Reception::Sought,
            Reception::Collecting,
            Reception::Excluded,
            Reception::Ready,
        ]) {
            satellite.reception = reception;
        }
    };
    crew.pass(0.2);
    let satellites = crew.flier.suite.sensed.satellites.clone();
    let grounds = [
        Theme::BLACK,
        Theme::BLACK,
        Theme::DISABLED,
        Theme::DISABLED,
        Theme::GREEN,
    ];
    let painted = crew.painted();
    for (satellite, ground) in satellites.iter().zip(grounds) {
        let words = crew.words(&format!("{:02}", satellite.prn));
        let on_a_square = words.iter().any(|word| {
            painted.iter().any(|mark| {
                let off = [
                    mark.middle().x - word.at[0].x,
                    mark.middle().y - word.at[0].y,
                ];
                mark.shape == Shape::Filled
                    && mark.colour == ground
                    && off.into_iter().all(|off| off.abs() < 1.0)
            })
        });
        assert!(on_a_square, "{satellite:?}");
    }
}
