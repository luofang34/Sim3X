//! No value of the flight display runs into its neighbour, or is cut, in either view.

use sim_glass::{FaceId, Faces, Rect, pt};

use sim3x_avionics::Command;
use sim3x_avionics::aircraft::n642sp;
use sim3x_avionics::command::{NavCommand, Setting};
use sim3x_avionics::demo::Flier;
use sim3x_avionics::navdata::AltitudeLimit;
use sim3x_avionics::suite::fms::{PlanCommand, PlanEdit};
use sim3x_avionics::suite::nav::BearingSource;
use sim3x_avionics::suite::settings::{Inset, PressureUnit, Side, WindView};

use super::super::album::instruments::cautions;
use super::super::crew::Crew;
use super::super::ink::{Fill, Ink};
use super::super::instruments::{STRIP, WIDE_STRIP};
use super::{Lettered, Painted, painted, shared};
use crate::unit::act::{Act, Page, PlanWindow, Popup};
use crate::unit::painter::SCREEN;
use crate::unit::pfd::HPA_PER_INHG;
use crate::unit::{Key, data_bar};

/// The room a letter of the flight face keeps free at each side, of its height.
const BEARING: f32 = 0.076;
/// How far two words may reach into each other, or one past its plate: less than shows.
const TOUCH_PX: f32 = 0.5;
/// A surface wider than this is the ground of a whole pane and not the plate of a word.
const PANE_PX: f32 = 300.0;

/// A view of the flight display.
#[derive(Debug, Clone, Copy)]
struct View {
    /// The strip is the wide one, which leaves less room.
    wide_strip: bool,
    whole: bool,
    /// The side of the engine strip.
    side: Side,
    synthetic: bool,
    pressure: PressureUnit,
    round: bool,
    /// Alerts and what the standby cannot be compared with stand beside the compass.
    alerts: bool,
}

/// A crew with `view` set, both pointers at something, and a wind of three figures.
fn crew(view: View) -> Crew {
    let mut crew = Crew::aboard();
    if view.wide_strip {
        crew.flier = Flier::touring_in(n642sp());
        crew.look();
    }
    let mut crew = crew.over_ground();
    if view.whole {
        crew.hold(Key::Back);
    }
    let mut settings = crew.flier.suite.settings.clone();
    settings.display.engine_side = view.side;
    settings.pfd.synthetic_vision = view.synthetic;
    settings.pfd.round_gauges = view.round;
    settings.units.pressure = view.pressure;
    for setting in [
        Setting::Display(settings.display),
        Setting::Pfd(settings.pfd),
        Setting::Units(settings.units),
    ] {
        crew.flier.send(Command::Set(setting));
    }
    for (pointer, source) in [(0, BearingSource::Gps), (1, BearingSource::NearestAirport)] {
        let bearing = NavCommand::Bearing(pointer, source);
        crew.flier.send(Command::Nav(bearing));
    }
    crew.flier.wind = [80.0, -88.0];
    if view.alerts {
        crew.flier.fault = cautions;
    }
    crew.pass(40.0);
    crew
}

/// The part of the screen the flight instruments have.
fn pane(view: View) -> Rect {
    let (_, rest) = SCREEN.split_top(data_bar::HEIGHT);
    let (middle, _) = rest.split_bottom(data_bar::STATUS_H);
    let strip = if view.wide_strip { WIDE_STRIP } else { STRIP };
    let pane = match view.side {
        Side::Left => middle.split_left(strip).1,
        Side::Right => middle.split_left(middle.w - strip).0,
    };
    if view.whole {
        pane
    } else {
        pane.split_left(pane.w / 2.0).0
    }
}

const ALTITUDES_FT: [f64; 17] = [
    -1_005.0, -995.0, -95.0, -10.0, -3.0, 0.0, 7.0, 95.0, 995.0, 1_000.0, 2_345.0, 9_990.0,
    9_996.0, 10_000.0, 12_880.0, 19_995.0, 45_000.0,
];
const SELECTED_FT: [Option<f64>; 7] = [
    None,
    Some(-1_000.0),
    Some(0.0),
    Some(900.0),
    Some(4_400.0),
    Some(10_000.0),
    Some(44_800.0),
];
const SPEEDS_KT: [f64; 11] = [
    0.0, 9.0, 24.0, 88.0, 98.6, 99.5, 100.0, 144.4, 199.5, 248.8, 400.0,
];
const SETTINGS_INHG: [f64; 6] = [
    27.5,
    28.88,
    999.0 / HPA_PER_INHG,
    1_000.0 / HPA_PER_INHG,
    29.92,
    31.5,
];
const RATES_FPM: [f64; 9] = [
    -9_950.0, -2_300.0, -850.0, -50.0, 0.0, 100.0, 1_000.0, 2_250.0, 12_000.0,
];
const MINIMUMS_FT: [Option<f64>; 5] = [None, Some(0.0), Some(840.0), Some(2_880.0), Some(14_440.0)];
const DEGREES: [f64; 8] = [360.0, 1.0, 44.0, 88.0, 100.0, 188.0, 244.0, 344.0];

/// The `step`th value of `list`, which begins again at its end.
fn pick<T: Copy>(list: &[T], step: usize) -> T {
    list[step % list.len()]
}

/// Gives the display the `step`th value of everything. No two lists are as long as each
/// other, so that each value meets most of the others.
fn show(crew: &mut Crew, step: usize) {
    let suite = &mut crew.flier.suite;
    let air = suite.sensed.air.as_mut().unwrap();
    air.ias_kt = pick(&SPEEDS_KT, step);
    air.vs_fpm = pick(&RATES_FPM, step);
    let gps = suite.sensed.gps.as_mut().unwrap();
    gps.ground_speed_kt = pick(&SPEEDS_KT, step + 4);
    let attitude = suite.sensed.attitude.as_mut().unwrap();
    attitude.heading_deg = Some(pick(&DEGREES, step));
    suite.flight.tas_kt = Some(pick(&SPEEDS_KT, step + 7));
    suite.flight.altitude_ft = Some(pick(&ALTITUDES_FT, step));
    suite.selections.altitude_ft = pick(&SELECTED_FT, step);
    suite.selections.baro_inhg = pick(&SETTINGS_INHG, step);
    suite.selections.minimums_ft = pick(&MINIMUMS_FT, step);
    suite.selections.heading_deg = pick(&DEGREES, step + 3);
    suite.settings.pfd.wind = pick(&[WindView::Components, WindView::SpeedAndDirection], step);
    for (pointer, bearing) in suite.nav.bearings.iter_mut().enumerate() {
        bearing.distance_nm = Some(pick(&[0.4, 18.8, 188.0, 1_888.0], step + pointer));
    }
    crew.look();
}

/// What the letters of `word` cover, if it is level, one of an instrument, and more than the
/// edge of another. The sign of an airport belongs to the ground, and passes beneath the
/// instruments with it.
fn ink(word: &Lettered) -> Option<Rect> {
    let named = word.text.starts_with(char::is_alphabetic);
    let sign = word.outside && word.face == FaceId::FlightBold && named;
    if sign || word.face == FaceId::FlightEdge {
        return None;
    }
    let bearing = match word.face {
        FaceId::Flight | FaceId::FlightBold => word.height * BEARING,
        _ => 0.0,
    };
    let over = word.over?;
    Some(Rect::new(
        over.x + bearing,
        over.y,
        over.w - 2.0 * bearing,
        over.h,
    ))
}

/// Words of `pane` that run into each other, reach past their plate or are cut at a side.
pub(super) fn crowded(items: &[Painted], pane: Rect) -> Vec<String> {
    let mut found = Vec::new();
    for (place, item) in items.iter().enumerate() {
        let Painted::Word(word) = item else { continue };
        let Some(over) = ink(word).filter(|over| pane.contains(over.centre())) else {
            continue;
        };
        let cut = |side: Rect| over.x < side.x - TOUCH_PX || over.right() > side.right() + TOUCH_PX;
        if cut(shared(word.window, pane)) {
            found.push(format!(
                "{:?} is cut: {over:?} by {:?}",
                word.text, word.window
            ));
        }
        let beneath = items[..place].iter().rev();
        let plate = beneath.into_iter().find_map(|item| match item {
            Painted::Surface(at) | Painted::Frame(at) if at.contains(over.centre()) => Some(*at),
            _ => None,
        });
        if plate.is_some_and(|plate| plate.w < PANE_PX && cut(plate)) {
            found.push(format!(
                "{:?} reaches past its plate {plate:?}: {over:?}",
                word.text
            ));
        }
        let after = &items[place + 1..];
        found.extend(
            run_into(word, over, after)
                .map(|other| format!("{:?} at {over:?} and {other:?}", word.text)),
        );
    }
    found
}

/// The words of `after` that stand on `word`, which nothing between them hides.
fn run_into<'a>(
    word: &'a Lettered,
    over: Rect,
    after: &'a [Painted],
) -> impl Iterator<Item = &'a str> {
    let mut seen = shared(over, word.window);
    after.iter().filter_map(move |item| match item {
        Painted::Surface(at) | Painted::Outside(at) => {
            // What is hidden from above or below still shows its other end.
            if at.x <= seen.x && at.right() >= seen.right() {
                if at.y <= seen.y {
                    let hidden = (at.bottom() - seen.y).clamp(0.0, seen.h);
                    seen = Rect::new(seen.x, seen.y + hidden, seen.w, seen.h - hidden);
                } else if at.bottom() >= seen.bottom() {
                    seen.h = (at.y - seen.y).clamp(0.0, seen.h);
                }
            }
            None
        }
        Painted::Frame(_) => None,
        Painted::Word(other) => {
            let both = shared(shared(ink(other)?, other.window), seen);
            (both.w > TOUCH_PX && both.h > TOUCH_PX).then_some(other.text.as_str())
        }
    })
}

#[test]
fn no_value_runs_into_another_or_is_cut_in_either_view() {
    let faces = Faces::load().unwrap();
    let mut found = Vec::new();
    let units = [PressureUnit::Inches, PressureUnit::Hectopascals];
    for number in 0..40_usize {
        let view = View {
            wide_strip: number >= 20,
            whole: number % 5 >= 3,
            side: if number % 2 == 0 {
                Side::Left
            } else {
                Side::Right
            },
            synthetic: number % 4 < 2,
            pressure: units[number / 5 % 2],
            round: number % 5 == 4,
            alerts: number % 3 == 0,
        };
        let mut crew = crew(view);
        for step in 0..18 {
            show(&mut crew, step + number);
            let items = painted(&faces, crew.frame());
            let crowded = crowded(&items, pane(view)).into_iter();
            found.extend(crowded.map(|what| format!("{what} ({view:?}, {step})")));
        }
    }
    found.sort();
    assert!(found.is_empty(), "{} of them: {found:#?}", found.len());
}

#[test]
fn a_limit_in_the_plan_leaves_the_name_and_the_role_of_its_waypoint_free() {
    let faces = Faces::load().unwrap();
    let mut crew = Crew::aboard();
    crew.unit.state.show(Page::Plan);
    crew.flier.send(Command::Plan(PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: "R09".to_owned(),
        transition: Some("ALPHA".to_owned()),
        activate: false,
    }));
    let rows = crew.flier.suite.fms.plan.legs.len();
    for row in 0..rows {
        let limit = Some(AltitudeLimit::Between(10_000.0, 14_000.0));
        let edit = PlanCommand::Edit(PlanEdit::Limit(row, limit));
        crew.flier.send(Command::Plan(edit));
    }
    crew.pass(0.5);
    let mut seen = 0;
    // As many rows as the list has in sight at a time.
    for row in (0..rows).step_by(3) {
        crew.reach(|act| *act == Act::Open(Popup::Plan(PlanWindow::Point(row))));
        seen += beside_limits(&painted(&faces, crew.frame()));
    }
    assert!(seen >= 5, "{seen} rows with a limit");
}

/// Checks that what stands left of the limits in sight ends before them, and counts them.
fn beside_limits(items: &[Painted]) -> usize {
    let words = items.iter().filter_map(|item| match item {
        Painted::Word(word) => Some((word.text.as_str(), word.over?)),
        Painted::Surface(_) | Painted::Outside(_) | Painted::Frame(_) => None,
    });
    let words: Vec<_> = words.collect();
    let limits = words.iter().filter(|(text, _)| *text == "10000-14000ft");
    let mut seen = 0;
    for (_, limit) in limits {
        let beside = words.iter().filter(|(_, over)| {
            over.x < limit.x
                && over.x > limit.x - PANE_PX
                && limit.contains(pt(limit.x, over.centre().y))
        });
        let end = beside.map(|(_, over)| over.right()).fold(0.0, f32::max);
        assert!(end > 0.0 && end + 8.0 < limit.x, "{end} and {limit:?}");
        seen += 1;
    }
    seen
}

/// The box of a value or the window of an inset: it holds a word, and is no upright scale,
/// along which a readout stands by its nature.
fn boxes(ink: &Ink, pane: Rect) -> Vec<Rect> {
    let holds = |fill: &&Fill| {
        let over = fill.over;
        let scale = over.h > 100.0 && over.w < 100.0;
        let whole = over.w > PANE_PX || over.h > PANE_PX;
        let sized = over.w > 16.0 && over.h > 12.0 && fill.corners >= 4;
        sized && !scale && !whole && pane.contains(fill.at) && ink.words_in(over).next().is_some()
    };
    ink.fills
        .iter()
        .filter(holds)
        .map(|fill| fill.over)
        .collect()
}

/// Boxes that stand on each other's edge without one being part of the other.
fn meeting(boxes: &[Rect]) -> Vec<[Rect; 2]> {
    let within = |one: Rect, other: Rect| {
        let both = shared(one, other);
        both.w >= one.w - 1.0 && both.h >= one.h - 1.0
    };
    let mut found = Vec::new();
    for (place, one) in boxes.iter().enumerate() {
        let meets = boxes[place + 1..].iter().filter(|other| {
            let both = shared(*one, **other);
            let apart = both.w <= TOUCH_PX || both.h <= TOUCH_PX;
            !apart && !within(*one, **other) && !within(**other, *one)
        });
        found.extend(meets.map(|other| [*one, *other]));
    }
    found
}

#[test]
fn no_box_of_the_flight_display_meets_another_in_either_view() {
    let mut found = Vec::new();
    for number in 0..32_usize {
        let view = View {
            wide_strip: number >= 16,
            whole: number % 2 == 0,
            side: if number % 4 < 2 {
                Side::Left
            } else {
                Side::Right
            },
            synthetic: number % 3 == 0,
            pressure: PressureUnit::Inches,
            round: false,
            alerts: number % 5 < 2,
        };
        let mut crew = crew(view);
        let mut pfd = crew.flier.suite.settings.pfd;
        if number % 16 >= 8 {
            pfd.insets = [Inset::Traffic, Inset::NearestAirports];
        }
        crew.flier.send(Command::Set(Setting::Pfd(pfd)));
        for step in 0..18 {
            show(&mut crew, step + number);
            let boxes = boxes(&Ink::of(crew.frame()), pane(view));
            assert!(boxes.len() >= 8, "{boxes:?}");
            let meeting = meeting(&boxes).into_iter();
            found.extend(meeting.map(|pair| format!("{pair:?} ({view:?}, {step})")));
        }
    }
    found.sort();
    assert!(found.is_empty(), "{} of them: {found:#?}", found.len());
}
