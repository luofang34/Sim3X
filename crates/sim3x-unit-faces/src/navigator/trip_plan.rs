//! The planning of a trip (sec. 14.4).

use sim_glass::{Canvas, pt};
use sim3x_lines::Height;
use sim3x_navigator::{
    TimeOf, ToTheMinute, Touch, TripPlanResults, TripPlanShown, TripPlanTouch, TripPlanView,
    UtilitiesView, UtilityTouch, WhenTouch,
};

use super::keys::{Key, Look};
use super::pads;
use super::planning::{self, GRID, cell, named, only_for_planning};
use super::settings::title;
use super::writing::{Writing, angle, lasting};

/// The middles of the three rows of what is worked out, and how far beside the middle of the page
/// its values stand: three in the first, two in the second (fig. 14-21).
const ROWS: [f32; 3] = [130.0, 178.0, 227.0];
const OF_THREE: f32 = 89.0;
const OF_TWO: f32 = 61.0;
/// What stands for a time that is not known.
const NO_TIME: &str = "__:__";

const fn touch(touch: TripPlanTouch) -> Touch {
    Touch::Utility(UtilityTouch::TripPlan(touch))
}

const fn when(touch: WhenTouch) -> Touch {
    Touch::Utility(UtilityTouch::When(touch))
}

fn of_the_page(page: &TripPlanShown, writing: &Writing) -> Vec<Key> {
    let look = Look::Switch(TripPlanShown::SENSORS.to_owned(), page.uses_sensors);
    let mut keys = vec![Key::new(cell(0, 1), look, touch(TripPlanTouch::Sensors))];
    if let Some(stretch) = &page.stretch {
        keys.extend(planning::keys(stretch, cell(1, 1)));
    }
    let [date, time] = TimeOf::Departure.names();
    let moments = [
        (
            time,
            page.time.map(|time| time.to_string()),
            WhenTouch::Time,
        ),
        (
            date,
            page.date.map(|date| date.to_string()),
            WhenTouch::Date,
        ),
    ];
    for (column, (name, value, does)) in moments.into_iter().enumerate() {
        let is_known = value.is_some();
        let value = value.unwrap_or_else(|| NO_TIME.to_owned());
        let look = Look::Value(name.to_owned(), value);
        keys.push(Key::new(cell(column, 2), look, when(does)).working(is_known));
    }
    if !page.uses_sensors {
        let name = TripPlanView::GROUND_SPEED.to_owned();
        let look = Look::Value(name, writing.of_speed(page.ground_speed));
        keys.push(Key::new(
            cell(2, 2),
            look,
            touch(TripPlanTouch::GroundSpeed),
        ));
    }
    keys
}

pub(super) fn keys(page: &TripPlanView, writing: &Writing) -> Vec<Key> {
    match page {
        TripPlanView::Shown(page) => of_the_page(page, writing),
        TripPlanView::GroundSpeed(_) => pads::digits(),
        TripPlanView::Results(page) => page
            .stretch
            .as_ref()
            .map_or_else(Vec::new, planning::keys_beside),
    }
}

pub(super) fn draw(canvas: &mut Canvas<'_>, page: &TripPlanView, writing: &Writing) {
    if let TripPlanView::GroundSpeed(entry) = page {
        let value = writing.of_speed(entry.value());
        return pads::entry(
            canvas,
            TripPlanView::GROUND_SPEED,
            &value,
            entry.is_changed(),
        );
    }
    title(
        canvas,
        &format!("{} - {}", UtilitiesView::TITLE, TripPlanView::title()),
    );
    match page {
        TripPlanView::Shown(page) => {
            if let Some(stretch) = &page.stretch {
                planning::draw(canvas, stretch);
            }
            only_for_planning(canvas, cell(2, 1));
            if page.uses_sensors {
                let place = cell(2, 2);
                let value = writing.of_speed(page.ground_speed);
                let name = TripPlanView::GROUND_SPEED;
                named(canvas, place.centre(), place.w, name, &value);
            }
        }
        TripPlanView::Results(page) => results(canvas, page, writing),
        TripPlanView::GroundSpeed(_) => {}
    }
}

fn results(canvas: &mut Canvas<'_>, page: &TripPlanResults, writing: &Writing) {
    if let Some(stretch) = &page.stretch {
        planning::heading(canvas, stretch);
    }
    let middle = GRID.centre().x;
    let [first, second, third] = ROWS;
    let time = |time: Option<ToTheMinute>| {
        time.map_or_else(|| NO_TIME.to_owned(), |time| time.to_string())
    };
    let values = [
        writing.distance_or_dashes(page.distance),
        angle(page.track),
        writing.height_or_dashes(page.safe.map(Height::get)),
        lasting(page.enroute_s),
        time(page.arrives),
    ];
    let places = [
        (pt(middle - OF_THREE, first), OF_THREE),
        (pt(middle, first), OF_THREE),
        (pt(middle + OF_THREE, first), OF_THREE),
        (pt(middle - OF_TWO, second), 2.0 * OF_TWO),
        (pt(middle + OF_TWO, second), 2.0 * OF_TWO),
    ];
    let named_values = TripPlanResults::NAMES.into_iter().zip(&values);
    for ((name, value), (at, room)) in named_values.zip(places) {
        named(canvas, at, room - 4.0, name, value);
    }
    let sun = page.sun.map(time).join(" / ");
    named(
        canvas,
        pt(middle, third),
        GRID.w,
        TripPlanResults::SUN,
        &sun,
    );
}
