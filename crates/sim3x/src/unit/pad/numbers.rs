//! The keypad of figures.

use sim_glass::{ButtonLook, PageCaps, Rect, Ui};

use sim3x_avionics::Suite;
use sim3x_avionics::command::{Command, Select};
use sim3x_avionics::earth::wrap_360;
use sim3x_avionics::suite::fms::{PlanCommand, PlanEdit};

use super::super::View;
use super::super::act::{Act, Entry, HoldAct, KeyCap, NumberFor, Pad};
use super::super::style::compass;
use super::caps::round_key;
use super::keys::{Sign, key};
use super::lies::{COM, Lies, NAV};
use super::plate::Dialled;
use super::{Keys, names, place};

/// Where the keypad of `entry` has its keys: as the one of a frequency, the wider one where
/// there is more than one button beside `Enter`.
pub(super) const fn lies(entry: &Entry) -> Lies {
    match entry {
        Entry::Place(_) | Entry::Baro | Entry::Obs(_) => COM,
        _ => NAV,
    }
}

/// Draws the keypad inside `window`.
pub(super) fn draw(ui: &mut Ui<'_, '_, Act>, view: &View<'_>, pad: &Pad, window: Rect) {
    let lies = lies(&pad.entry);
    ui.window(window, names::title(&pad.entry), Some(Act::Nothing));
    let back = lies.head(window, 1);
    key(ui, back, Sign::Backspace, Act::Key(KeyCap::Backspace));
    if matches!(pad.entry, Entry::Place(_)) {
        let left = lies.head(window, 0);
        let lines = Rect::new(left.x, left.y + 7.0, back.x - left.x - 16.0, 66.0);
        place::field(ui, pad, lines);
        place::arrows(ui, &lies, window);
    } else {
        let dialled = Dialled {
            name: "",
            unit: names::unit(&pad.entry, view.suite),
            note: "",
            wide: 0.0,
            lit: false,
        };
        dialled.draw(ui, view.suite, pad, lies.dialled(window));
    }
    digits(ui, pad, &lies, window);
    key(ui, lies.foot(window, 0), Sign::Cancel, Act::Close);
    key(ui, lies.last(window), Sign::Enter, Act::Key(KeyCap::Enter));
    let offered = shortcuts(view.suite, pad);
    let count = offered.len();
    for (index, (label, act, enabled)) in offered.into_iter().enumerate() {
        let look = ButtonLook::default().sized(PageCaps::ROW).enabled(enabled);
        ui.button(lies.between(window, count, index), label, look, act);
    }
}

fn digits(ui: &mut Ui<'_, '_, Act>, pad: &Pad, lies: &Lies, window: Rect) {
    let digit = |digit: char| Some(Act::Key(KeyCap::Type(digit)));
    let mut put = |aside: f32, down: u8, label: &str, act| {
        let cell = lies.round(window, aside, down);
        round_key(ui, cell, label, PageCaps::FIGURE, act);
    };
    for index in 0..9_u8 {
        let figure = char::from(b'1' + index);
        let aside = f32::from(index % 3) - 1.0;
        put(aside, index / 3, &figure.to_string(), digit(figure));
    }
    put(0.0, 3, "0", digit('0'));
    if matches!(pad.entry, Entry::Place(_)) {
        put(-1.0, 3, "N/S", digit(pad.side(false)));
        put(1.0, 3, "E/W", digit(pad.side(true)));
        return;
    }
    let Keys::Digits { point, sign } = pad.entry.keys() else {
        return;
    };
    if point {
        put(1.0, 3, ".", digit('.'));
    }
    if sign {
        put(-1.0, 3, "±", Some(Act::Key(KeyCap::Sign)));
    }
}

/// A button that writes `value` on the keypad, when there is one.
fn filled(label: &'static str, value: Option<String>) -> (&'static str, Act, bool) {
    let known = value.is_some();
    (label, value.map_or(Act::Nothing, Act::Fill), known)
}

fn current(value: Option<String>) -> (&'static str, Act, bool) {
    filled("Set To\nCurrent", value)
}

/// What the present values offer beside typing.
fn shortcuts(suite: &Suite, pad: &Pad) -> Vec<(&'static str, Act, bool)> {
    let select = |select| Act::SendClose(Command::Select(select));
    let grounded = suite.sensed.on_ground;
    match &pad.entry {
        Entry::Heading => {
            let attitude = suite.sensed.attitude;
            let heading = attitude.and_then(|attitude| attitude.heading_deg);
            vec![current(heading.map(compass))]
        }
        Entry::Altitude => {
            let altitude = suite.flight.altitude_ft;
            vec![current(
                altitude.map(|ft| format!("{:.0}", (ft / 10.0).round() * 10.0)),
            )]
        }
        Entry::Obs(worked) => {
            let flown = worked.flown(suite);
            let bearing = flown.and_then(|flown| flown.guidance?.bearing_deg);
            let to_waypoint =
                bearing.map(|deg| compass(wrap_360(deg - suite.flight.variation_deg)));
            let release = Act::SendClose(worked.command(PlanCommand::Obs(None)));
            let mut offered = vec![filled("Sync\nCourse", to_waypoint)];
            if flown.is_some_and(|flown| flown.obs_deg().is_some()) {
                offered.push(("Release\nOBS Hold", release, true));
            }
            offered
        }
        Entry::Baro => vec![
            ("Set For\nField", select(Select::BaroForField), grounded),
            (
                "Set To\nStandard",
                select(Select::Baro(
                    sim3x_avionics::suite::selections::STANDARD_INHG,
                )),
                true,
            ),
        ],
        Entry::Course => vec![("Sync\nCourse", select(Select::CentreCourse), true)],
        Entry::Minimums => vec![("Off", select(Select::Minimums(None)), true)],
        Entry::Number(NumberFor::LimitAt(index)) => vec![(
            "Remove",
            Act::All(vec![Act::Edit(PlanEdit::Limit(*index, None)), Act::Close]),
            true,
        )],
        Entry::Number(NumberFor::HoldEfc) => {
            vec![("Clear\nEFC", Act::Hold(HoldAct::SetEfc(None)), true)]
        }
        _ => Vec::new(),
    }
}
