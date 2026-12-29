//! The planning of the fuel (sec. 14.5).

use sim_glass::Canvas;
use sim3x_lines::Miles;
use sim3x_navigator::{
    FuelField, FuelNumber, FuelResultsView, FuelShown, FuelTouch, FuelView, Touch, UtilitiesView,
    UtilityTouch,
};

use super::entered::Around;
use super::keys::{Key, Look};
use super::pads;
use super::planning::{self, cell, named, only_for_planning};
use super::settings::title;
use super::writing::{Writing, fuel, lasting};

const fn touch(touch: FuelTouch) -> Touch {
    Touch::Utility(UtilityTouch::Fuel(touch))
}

/// The numbers with which the page begins, each with its column in the lowest row.
fn numbers(page: &FuelShown) -> impl Iterator<Item = (usize, FuelNumber, Option<f64>)> {
    let numbers = FuelNumber::ALL.into_iter().zip(page.numbers).enumerate();
    numbers.map(|(column, (number, value))| (column, number, value))
}

pub(super) fn keys(page: &FuelView, writing: &Writing) -> Vec<Key> {
    match page {
        FuelView::Shown(page) => {
            let look = Look::Switch(FuelShown::SENSORS.to_owned(), page.uses_sensors);
            let mut keys = vec![Key::new(cell(0, 1), look, touch(FuelTouch::Sensors))];
            if let Some(stretch) = &page.stretch {
                keys.extend(planning::keys(stretch, cell(1, 1)));
            }
            let entered = numbers(page).filter(|_| !page.uses_sensors);
            keys.extend(entered.map(|(column, number, value)| {
                let name = number.as_str().to_owned();
                let look = Look::Value(name, writing.of_fuel(number, value));
                Key::new(cell(column, 2), look, touch(FuelTouch::Number(number)))
            }));
            keys
        }
        FuelView::Number(_, entry) => {
            let mut keys = pads::digits();
            if entry.has_point() {
                keys.push(pads::point());
            }
            keys
        }
        FuelView::Results(page) => page
            .stretch
            .as_ref()
            .map_or_else(Vec::new, planning::keys_beside),
    }
}

pub(super) fn draw(canvas: &mut Canvas<'_>, page: &FuelView, writing: &Writing) {
    if let FuelView::Number(number, entry) = page {
        let title = number.as_str();
        let unit = writing.fuel_unit();
        return match number {
            FuelNumber::OnBoard => {
                pads::amount_of_fuel(canvas, title, entry, (FuelField::OnBoard, unit))
            }
            FuelNumber::Flow => pads::amount_of_fuel(canvas, title, entry, (FuelField::Flow, unit)),
            FuelNumber::GroundSpeed => {
                pads::entry(canvas, title, entry, Around::unit(writing.speed_unit()))
            }
        };
    }
    title(
        canvas,
        &format!("{} - {}", UtilitiesView::TITLE, FuelView::title()),
    );
    match page {
        FuelView::Shown(page) => {
            if let Some(stretch) = &page.stretch {
                planning::draw(canvas, stretch);
            }
            only_for_planning(canvas, cell(2, 1));
            for (column, number, value) in numbers(page).filter(|_| page.uses_sensors) {
                let place = cell(column, 2);
                let value = writing.of_fuel(number, value);
                named(canvas, place.centre(), place.w, number.as_str(), &value);
            }
        }
        FuelView::Results(page) => results(canvas, page, writing),
        FuelView::Number(..) => {}
    }
}

fn results(canvas: &mut Canvas<'_>, page: &FuelResultsView, writing: &Writing) {
    let mut to = String::new();
    if let Some(stretch) = &page.stretch {
        planning::heading(canvas, stretch);
        let [_, end] = &stretch.names;
        to = format!(" {}", end.as_str());
    }
    let amount = |value| fuel(FuelField::OnBoard, value, writing.fuel_unit());
    let at_end = [
        amount(page.required),
        amount(page.left),
        lasting(page.reserve_s),
    ];
    let range = page.range_nm.and_then(|nm| Miles::new(nm).ok());
    let rest = [
        writing.distance_or_dashes(range),
        writing.efficiency(page.efficiency_nm),
        lasting(page.endurance_s),
    ];
    let names = FuelResultsView::AT_END.map(|name| format!("{name}{to}"));
    let rows = [
        (names, at_end),
        (FuelResultsView::NAMES.map(str::to_owned), rest),
    ];
    for (nth, (names, values)) in rows.into_iter().enumerate() {
        for (column, (name, value)) in names.iter().zip(values).enumerate() {
            let place = cell(column, nth + 1);
            named(canvas, place.centre(), place.w - 2.0, name, &value);
        }
    }
}
