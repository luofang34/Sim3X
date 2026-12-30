//! The pages of the system against the figures of the guide, 190-01004-03 Rev. P.

use sim_glass::{Point, Rect, Theme};
use sim3x_navigator::{
    Action, FieldData, HomeKey, InfoView, PageView, Provider, Screen, Setting, SubKey, Switch,
    SystemKey, Touch,
};

use super::super::ink::{Shape, lies_in};
use super::bench::Bench;
use super::planning::press;
use super::route::leg;
use super::walk::pages;
use super::{Ink, PLACE, ink, touched};

/// A unit on the page behind `key`.
fn on(key: SystemKey) -> Bench {
    let mut bench = Bench::new();
    press(&mut bench, Touch::Home(HomeKey::System));
    press(&mut bench, Touch::System(key));
    bench
}

fn middle(page: &Ink, word: &str) -> Point {
    page.word(word).over.centre()
}

/// `words` stand under each other, each as far below the one before.
fn stand_in_a_column(page: &Ink, words: &[&str]) {
    let at: Vec<Point> = words.iter().map(|word| middle(page, word)).collect();
    let pitch = at[1].y - at[0].y;
    assert!(pitch > 0.0, "{words:?}");
    for (one, next) in at.iter().zip(&at[1..]) {
        assert!((next.x - one.x).abs() < 0.6, "{words:?}: {at:?}");
        assert!((next.y - one.y - pitch).abs() < 0.6, "{words:?}: {at:?}");
    }
}

/// One frame stands around all of `words` and leaves room beside them.
fn stand_in_a_frame(page: &Ink, words: &[&str]) {
    let grounds = page.fills.iter().filter(|it| it.colour == Theme::BLACK);
    let mut frames = grounds.map(|it| it.over).filter(|over| over.w < 330.0);
    let has = |over: Rect| words.iter().all(|word| lies_in(page.word(word).over, over));
    assert!(frames.any(has), "{words:?}");
}

// Fig. 15-41 and 15-44.
#[test]
fn the_units_are_a_list_of_wide_keys_of_which_three_are_in_view() {
    let mut bench = on(SystemKey::Units);
    let names = [
        "Altitude/Vertical Speed",
        "Distance/Speed",
        "Fuel",
        "Magnetic Variation",
        "NAV Angle",
        "Position Format",
        "Pressure",
        "Temperature",
    ];
    for (first, in_view) in names.windows(3).enumerate() {
        let page = ink(&bench);
        assert!(page.says("System - Units"));
        stand_in_a_column(&page, in_view);
        stand_in_a_frame(&page, in_view);
        for (nth, name) in names.iter().enumerate() {
            let is_in_view = (first..first + 3).contains(&nth);
            assert_eq!(page.says(name), is_in_view, "{name} from {first}");
        }
        if first < 5 {
            press(&mut bench, Touch::Down);
        }
    }
    let at = middle(&ink(&bench), "Temperature");
    let screen = bench.unit.screen().unwrap();
    let key = Touch::Setting(Setting::Temperature);
    for x in [at.x - 120.0, at.x + 120.0] {
        assert_eq!(touched(&screen, [x, at.y]), Some(key), "it is wide");
    }
}

// Fig. 15-6.
#[test]
fn the_phase_of_flight_stands_in_green_under_the_figures_of_the_position() {
    let mut bench = on(SystemKey::GpsStatus);
    bench.inputs.leg = None;
    bench.wait(0.25);
    let dashes = ink(&bench);
    assert!(dashes.says("Phase of Flight") && !dashes.says("TERM"));
    bench.inputs.leg = Some(leg());
    bench.wait(0.25);
    let page = ink(&bench);
    let [figure, name] = ["VFOM", "Phase of Flight"].map(|word| page.word(word).over);
    let phases = page.words.iter().filter(|word| word.text == "TERM");
    let mut inside = phases.filter(|word| word.over.y > name.y && word.over.y < 160.0);
    let phase = inside.next().unwrap();
    assert_eq!(phase.colour, Theme::GREEN);
    assert!(figure.bottom() < name.y && name.bottom() < phase.over.y);
    let lefts = [figure.x, name.x, phase.over.x];
    assert!(
        lefts.iter().all(|x| (x - figure.x).abs() < 1.5),
        "{lefts:?}"
    );
    let place = page.word("Position").over;
    let mut upright = page.fills.iter().filter(|it| it.over.w < 2.0);
    let line = upright.find(|it| it.over.h > 100.0).unwrap().over;
    assert!((place.right()..figure.x).contains(&line.x));
    assert!(line.y < figure.y && line.bottom() > phase.over.bottom());
}

// Fig. 15-6.
#[test]
fn three_lines_stand_behind_the_bars_and_a_full_one_reaches_over_them() {
    let mut bench = on(SystemKey::GpsStatus);
    let full = bench.inputs.satellites.seen[0].as_mut().unwrap();
    full.strength = 1.0;
    bench.wait(0.25);
    let page = ink(&bench);
    let greens = page.fills.iter().filter(|it| it.colour == Theme::GREEN);
    let bar = greens.map(|it| it.over).find(|over| over.h > 40.0).unwrap();
    let lines: Vec<f32> = page
        .fills
        .iter()
        .map(|it| it.over)
        .filter(|over| over.w > 300.0 && over.h < 1.0)
        .map(|over| (bar.bottom() - over.y) / bar.h)
        .collect();
    let expected = [0.75, 0.5, 0.25];
    assert_eq!(lines.len(), expected.len());
    for (line, wanted) in lines.into_iter().zip(expected) {
        assert!((line - wanted).abs() < 0.01, "{line} for {wanted}");
    }
}

// Fig. 15-6.
#[test]
fn an_arrow_stands_over_the_letter_for_the_north_of_the_sky() {
    let page = ink(&on(SystemKey::GpsStatus));
    let letter = page.word("N").over;
    let is_over = |over: Rect| {
        let aside = (over.centre().x - letter.centre().x).abs();
        aside < 0.5 && over.bottom() < letter.y && letter.y - over.bottom() < 12.0
    };
    let whites = |shapes: &[Shape]| {
        let shapes = shapes.iter();
        let whites = shapes.filter(|it| it.colour == Theme::WHITE && is_over(it.over));
        whites.count()
    };
    assert_eq!([whites(&page.fills), whites(&page.strokes)], [1, 1]);
}

// Fig. 15-7.
#[test]
fn the_providers_are_a_list_in_one_column() {
    let mut bench = on(SystemKey::GpsStatus);
    press(&mut bench, Touch::Sub(SubKey::Providers));
    let page = ink(&bench);
    assert!(page.says("SBAS Providers"));
    let in_view = ["WAAS", "EGNOS", "MSAS"];
    stand_in_a_column(&page, &in_view);
    stand_in_a_frame(&page, &in_view);
    assert!(!page.says("GAGAN"));
    press(&mut bench, Touch::Down);
    press(&mut bench, Touch::Switch(Switch::Provider(Provider::Gagan)));
    stand_in_a_column(&ink(&bench), &["EGNOS", "MSAS", "GAGAN"]);
}

// After fig. 15-20, whose keys have room for a short word.
#[test]
fn a_long_name_on_a_key_of_the_setup_stands_in_two_lines() {
    let page = ink(&on(SystemKey::Setup));
    for [above, below] in [["Nearest", "Airport"], ["External FPL", "XFILL"]] {
        let [above, below] = [above, below].map(|word| middle(&page, word));
        assert!((above.x - below.x).abs() < 0.6 && above.y < below.y);
    }
    let [plain, long] = ["CDI", "XFILL"].map(|word| page.word(word).over.h);
    assert!((plain - long).abs() < 0.1, "in letters as large");
}

// Fig. 15-9.
#[test]
fn each_connected_unit_has_a_row_with_its_state_behind_a_line() {
    let page = ink(&on(SystemKey::ExternalUnits));
    assert!(!page.says("System - External LRUs"));
    let (title, heading) = (middle(&page, "External LRUs"), middle(&page, "Status"));
    assert!((title.y - heading.y).abs() < 0.6 && title.x < heading.x);
    let rows = ["Display", "Second radio"].map(|name| page.word(name).over);
    let marks = [Theme::GREEN, Theme::RED];
    for (row, colour) in rows.into_iter().zip(marks) {
        let beside = |over: &Rect| (over.centre().y - row.centre().y).abs() < 12.0;
        let mut signs = page.strokes.iter().filter(|it| it.colour == colour);
        let sign = signs.find(|it| beside(&it.over)).unwrap();
        assert!((sign.over.centre().x - heading.x).abs() < 4.0);
        let is_line = |over: &Rect| over.w < 3.0 && over.h > 40.0 && beside(over);
        let mut lines = page.strokes.iter().filter(|it| is_line(&it.over));
        assert!(lines.any(|it| (row.right()..sign.over.x).contains(&it.over.x)));
    }
}

// Fig. 15-35.
#[test]
fn the_alert_for_the_arrival_has_a_part_of_its_page() {
    let page = ink(&on(SystemKey::Alerts));
    let [arrival, proximity] = ["Arrival", "Proximity"].map(|word| middle(&page, word));
    let distance = middle(&page, "0.0 NM");
    let (name, options) = (middle(&page, "Arrival Alert"), middle(&page, "Options"));
    assert!(arrival.x < proximity.x && (proximity.x - distance.x).abs() < 0.6);
    assert!(name.y < proximity.y && proximity.y < arrival.y && arrival.y < distance.y);
    assert!(options.y > distance.y + 40.0);
    let between = (arrival.x + proximity.x) / 2.0;
    assert!((options.x - between).abs() < 0.6);
}

// Fig. 15-5.
#[test]
fn the_numbers_of_the_unit_stand_over_the_versions_of_its_software() {
    let mut bench = on(SystemKey::SystemStatus);
    press(&mut bench, Touch::Sub(SubKey::SystemInfo));
    let page = ink(&bench);
    let lines = [
        ("Serial Number:", "12345"),
        ("System ID:", "ABCDE"),
        ("Main Software Version:", "6.73"),
        ("GPS / WAAS Software Version:", "5.2"),
        ("COM Software Version:", "2.1"),
        ("NAV Software Version:", "6.0"),
    ];
    let at = lines.map(|(name, value)| {
        let [name, value] = [name, value].map(|word| page.word(word).over);
        assert!((name.centre().y - value.centre().y).abs() < 0.6 && name.right() < value.x);
        name
    });
    let gaps: Vec<f32> = at.windows(2).map(|two| two[1].y - two[0].y).collect();
    for (nth, gap) in gaps.iter().enumerate() {
        let is_between_the_parts = nth == 1;
        assert_eq!(*gap > 1.2 * gaps[0], is_between_the_parts, "{gaps:?}");
        assert!((at[nth].x - at[nth + 1].x).abs() < 0.1);
    }
}

// Fig. 15-52.
#[test]
fn the_volume_of_the_click_is_a_wedge_between_its_arrows() {
    let mut bench = on(SystemKey::Audio);
    let wide = |bench: &Bench, colour| {
        let fills = ink(bench).fills;
        let mut wedge = fills
            .into_iter()
            .filter(|it| it.colour == colour && it.over.w > 40.0);
        let found = wedge.next().map_or(0.0, |it| it.over.w);
        assert!(wedge.next().is_none());
        found
    };
    for percent in [50, 60] {
        let page = ink(&bench);
        assert_eq!(page.word(&format!("{percent}%")).colour, Theme::CYAN);
        assert!(middle(&page, "Click Volume").y < middle(&page, &format!("{percent}%")).y);
        let [lit, dark] = [Theme::FOCUS, Theme::DISABLED_BUTTON].map(|ink| wide(&bench, ink));
        let part = 100.0 * lit / (lit + dark);
        assert!((part - percent as f32).abs() < 0.5, "{part}");
        for _ in 0..2 {
            press(&mut bench, Touch::Arrow { is_up: true });
        }
    }
    for is_up in [true, false] {
        let arrow = Action::Touch(Touch::Arrow { is_up });
        while bench.unit.act(arrow).is_ok() {}
        bench.wait(0.25);
        assert!(ink(&bench).says(if is_up { "100%" } else { "0%" }));
    }
}

// Fig. 15-54.
#[test]
fn the_offset_of_the_light_stands_between_its_arrows_under_the_level() {
    let mut bench = on(SystemKey::Backlight);
    let page = ink(&bench);
    let [level, name, offset] = ["Level", "Manual Offset", "0.0%"].map(|it| middle(&page, it));
    assert!(level.y < name.y && name.y < offset.y);
    assert!((level.x - name.x).abs() < 0.6 && (name.x - offset.x).abs() < 0.6);
    assert_eq!(page.word("0.0%").colour, Theme::CYAN);
    let screen = bench.unit.screen().unwrap();
    for (x, is_up) in [(name.x - 100.0, false), (name.x + 100.0, true)] {
        let touch = touched(&screen, [x, (name.y + offset.y) / 2.0]);
        assert_eq!(touch, Some(Touch::Arrow { is_up }));
    }
    press(&mut bench, Touch::Arrow { is_up: false });
    assert_eq!(ink(&bench).word("-5.0%").colour, Theme::CYAN);
}

// Fig. 15-39.
#[test]
fn the_field_at_the_right_is_chosen_where_it_stands() {
    let mut bench = on(SystemKey::UserFields);
    let page = ink(&bench);
    let lines = ["Touch the field at the right", "to choose what it shows"];
    stand_in_a_column(&page, &[lines[0], lines[1]]);
    assert!(middle(&page, lines[1]).y < middle(&page, "Restore").y);
    let field = middle(&page, "ETE");
    let screen = |bench: &Bench| bench.unit.screen().unwrap();
    let touched_there = |bench: &Bench| touched(&screen(bench), [field.x, field.y + 10.0]);
    assert_eq!(touched_there(&bench), Some(Touch::Field));
    let nth = FieldData::ALL.iter().position(|it| *it == FieldData::Off);
    press(&mut bench, Touch::Field);
    press(&mut bench, Touch::Choice(nth.unwrap()));
    assert!(ink(&bench).says("OFF"), "it tells where the empty field is");
    assert_eq!(touched_there(&bench), Some(Touch::Field));
    press(&mut bench, Touch::Switch(Switch::UsualField));
    assert!(ink(&bench).says("ETE"));
    for touch in [Touch::Field, Touch::Choice(nth.unwrap()), Touch::Back] {
        press(&mut bench, touch);
    }
    assert!(!ink(&bench).says("OFF"), "on any other page it is empty");
}

/// Those that open over a page: fig. 3-7, 3-10, 3-13, 3-20, 3-24, 7-11 and 15-42. The others:
/// fig. 3-8, 3-9, 3-14 and 16-1.
#[test]
fn a_list_that_opens_over_a_page_has_its_title_in_the_middle() {
    let mut seen = [0_u32; 2];
    for (name, bench) in pages() {
        let Some(Screen::Page(view)) = bench.unit.screen() else {
            continue;
        };
        let is_over = match view.page {
            PageView::Choice(_)
            | PageView::Find(_)
            | PageView::Station(_)
            | PageView::Details(_)
            | PageView::Info(InfoView::Services(_))
            | PageView::Own(_) => true,
            PageView::Recent(_)
            | PageView::NearestFrequencies(_)
            | PageView::Plan(_)
            | PageView::Messages(_) => false,
            _ => continue,
        };
        let words = ink(&bench).words.into_iter().map(|word| word.over);
        let title = words.filter(|over| {
            let is_in_line = (over.centre().y - PLACE.y - 14.0).abs() < 4.0;
            is_in_line && (78.0..470.0).contains(&(over.x - PLACE.x))
        });
        let ends = title.fold([f32::MAX, f32::MIN], |[left, right], over| {
            [left.min(over.x), right.max(over.right())]
        });
        let [left, right] = ends.map(|end| end - PLACE.x);
        let off = if is_over {
            (left + right) / 2.0 - 274.0
        } else {
            left - 84.0
        };
        assert!(off.abs() < 2.0, "{name}: {left} to {right}");
        seen[usize::from(is_over)] += 1;
    }
    assert!(seen[0] >= 4 && seen[1] > 15, "{seen:?}");
}

// 190-01004-03 Rev. P, sec. 15.4.4.3
#[test]
fn the_radios_page_draws_sidetone_controls_when_enabled() {
    use sim3x_navigator::{Navigator, Setup};
    let mut bench = Bench::new();
    let setup = Setup {
        sidetone: Some(50),
        ..Setup::default()
    };
    let kept = bench.unit.memory();
    *bench.unit = Navigator::remembered(kept, setup);
    bench.start_again();
    for touch in [
        Touch::Anywhere,
        Touch::Continue,
        Touch::Continue,
        Touch::Home(HomeKey::System),
        Touch::System(SystemKey::Setup),
        Touch::Sub(SubKey::Radios),
    ] {
        press(&mut bench, touch);
    }
    let page = ink(&bench);
    for text in [
        "COM Channel Spacing",
        "Reverse Frequency Lookup",
        "Link to COM VOL",
        "Sidetone Offset",
        "0.0%",
    ] {
        assert!(page.says(text), "{text}");
    }
    let spacing = page.word("COM Channel Spacing").over;
    let lookup = page.word("Reverse Frequency Lookup").over;
    assert!(spacing.right() < lookup.x);
    let link = page.word("Link to COM VOL").over;
    let offset = page.word("Sidetone Offset").over;
    assert!(spacing.bottom() < link.y && lookup.bottom() < link.y && link.bottom() < offset.y);
    let screen = bench.unit.screen().unwrap();
    let mid = offset.centre();
    assert_eq!(
        touched(&screen, [mid.x + 100.0, mid.y]),
        Some(Touch::Arrow { is_up: true })
    );
}
