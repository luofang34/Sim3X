//! Every page of the navigator, found with a finger alone.

mod plan;

use std::collections::VecDeque;

use sim3x_navigator::{
    Action, AirwayRows, DescentView, EditTouch, FuelView, GuidanceView, InfoView, Key, Line,
    MapTouch, NearestList, NearestView, PageView, PanTouch, PlacedBy, ProcedureList,
    ProceduresView, RemindersView, Right, Screen, StretchList, StretchMode, StretchView,
    TimerDirection, Touch, TripPlanView, UserQuestion, UserView, UtilitiesView, WindowView,
};

use self::plan::kind_of_plan;

use super::Shots;
use super::airway::with_airway;
use super::banner;
use super::bench::Bench;
use super::map;
use super::procedures;
use crate::NAVIGATOR;
use crate::navigator::touched;

/// How close together the finger tries the screen, pixels. The smallest key is larger.
const PITCH: usize = 6;

/// What a finger finds on the screen that `bench` shows, each once and with a place of it.
pub(super) fn touches(bench: &Bench) -> Vec<(Touch, [f32; 2])> {
    let screen = bench.unit.screen().unwrap();
    let [wide, high] = NAVIGATOR.map(|size| size as usize);
    let mut found: Vec<(Touch, [f32; 2])> = Vec::new();
    for y in (0..high).step_by(PITCH) {
        for x in (0..wide).step_by(PITCH) {
            let at = [x as f32, y as f32];
            if let Some(touch) = touched(&screen, at)
                && !found.iter().any(|(known, _)| is_one(*known, touch))
            {
                found.push((touch, at));
            }
        }
    }
    found
}

/// The map itself is one key, though each place of it is told apart.
fn is_one(known: Touch, touch: Touch) -> bool {
    let is_map = |touch| {
        matches!(
            touch,
            Touch::Map(MapTouch::Pan(PanTouch::Point(_)) | MapTouch::Edit(EditTouch::Enter(_)))
        )
    };
    known == touch || (is_map(known) && is_map(touch))
}

/// What tells one page from another. A page whose keys depend on what was done on it counts for
/// each of them.
fn kind(screen: &Screen) -> String {
    let view = match screen {
        Screen::Start(_) => return "start".to_owned(),
        Screen::Cleaning => return "utilities_cleaning".to_owned(),
        Screen::Page(view) => view,
    };
    match view.window {
        Some(WindowView::Missed) => return "procedures_missed".to_owned(),
        Some(WindowView::Hold(_)) => return "procedures_hold".to_owned(),
        None => {}
    }
    match view.page {
        PageView::Planning(page) => return kind_of_plan(&page),
        PageView::Procedures(page) => return kind_of_procedures(&page),
        PageView::Guidance(page) => return kind_of_guidance(&page),
        PageView::Info(page) => return kind_of_info(&page),
        PageView::Nearest(page) => return kind_of_nearest(&page),
        PageView::User(page) => return kind_of_user(&page),
        PageView::Utilities(page) => return kind_of_utilities(&page),
        PageView::Map(page) => return map::kind(&page),
        _ => {}
    }
    let written = format!("{:?}", view.page);
    // What stands behind the name of the page and what it is for changes from day to day.
    let head = [
        " lines",
        " entry",
        " rows",
        " full",
        " on_board",
        " solution",
    ]
    .iter()
    .filter_map(|word| written.find(word))
    .min()
    .unwrap_or(written.len());
    let more = match view.page {
        PageView::Dial(page) => format!(
            "{}{}{}",
            if page.has_transfer { "standby" } else { "own" },
            if page.asks { " asks" } else { "" },
            if page.monitor.is_some() { " com" } else { "" },
        ),
        PageView::Station(_) => return "station".to_owned(),
        PageView::Details(_) => return "details".to_owned(),
        PageView::Own(page) => {
            return if page.is_stored {
                "own_edited"
            } else {
                "own_new"
            }
            .to_owned();
        }
        PageView::OwnName(page) => return format!("name_{}", page.keys.name.len()),
        PageView::Home(_) | PageView::System(_) => match view.right {
            Right::Scroll(ways) if ways.up() => "down".to_owned(),
            _ => String::new(),
        },
        PageView::Settings(page) => moved(view.right, page.lines[0]),
        _ => String::new(),
    };
    let name = written.split_at(head).0.replace("View", "") + " " + &more;
    let words = name.split(|sign: char| !sign.is_alphanumeric());
    let words: Vec<&str> = words.filter(|word| !word.is_empty()).skip(1).collect();
    words.join("_").to_lowercase()
}

/// Where a list of settings was moved to: what the key says that stands `first` now.
fn moved(right: Right, first: Option<Line>) -> String {
    match (right, first) {
        (
            Right::Scroll(ways),
            Some(Line::Choice(_, name, _) | Line::Amount(_, name, ..) | Line::Switch(_, name, _)),
        ) if ways.up() => format!("from {name}"),
        _ => String::new(),
    }
}

/// The same for the page with the guidance.
fn kind_of_guidance(page: &GuidanceView) -> String {
    let name = match page {
        GuidanceView::Shown(_) => "shown",
        GuidanceView::Menu => "menu",
        GuidanceView::Fields(_) => "fields",
        GuidanceView::Course(_) => "course",
    };
    format!("guidance_{name}")
}

/// The same for a page with what is known of a waypoint.
fn kind_of_info(page: &InfoView) -> String {
    let name = match page {
        InfoView::Menu => "menu",
        InfoView::Point(page) => {
            let state = if page.chosen.is_some() { "" } else { "_empty" };
            return format!("info_{}{state}", page.kind.as_str().to_lowercase());
        }
        InfoView::Airport(_) => "of_airport",
        InfoView::User(page) => {
            let state = if page.chosen.is_some() { "" } else { "_empty" };
            return format!("info_user{state}");
        }
        InfoView::Runway(_) => "runway",
        InfoView::Runways(_) => "runways",
        InfoView::Vrps(_) => "vrps",
        InfoView::Weather(_) => "weather",
        InfoView::Notices(_) => "notices",
        InfoView::Services(_) => "frequencies",
        InfoView::Service(_) => "frequency",
        InfoView::Airspace(_) => "airspace",
    };
    format!("info_{name}")
}

/// The same for a page with what is nearest.
fn kind_of_nearest(page: &NearestView) -> String {
    let name = match page {
        NearestView::Menu([[first, ..], _]) => format!("menu_{}", first.unwrap().as_str()),
        NearestView::Waypoints(page) => match page.list {
            NearestList::Kind(kind) => kind.as_str().to_owned(),
            NearestList::Heliports => "heliports".to_owned(),
            NearestList::Weather => "weather".to_owned(),
        },
        NearestView::Stations(page) => page.filter.as_str().to_owned(),
        NearestView::Airspaces(_) => "airspaces".to_owned(),
    };
    format!("nearest_{}", name.to_lowercase())
}

/// The same for a page of the scheduled messages.
fn kind_of_reminders(page: &RemindersView) -> String {
    match page {
        RemindersView::List(page) => {
            let state = if page.can_create { "" } else { "_full" };
            format!("scheduled{state}")
        }
        RemindersView::Menu(_) => "scheduled_menu".to_owned(),
        RemindersView::Asks(_) => "scheduled_asks".to_owned(),
        RemindersView::Draft(page) => {
            format!("scheduled_{}", page.kind.as_str().to_lowercase())
        }
        RemindersView::Words(_, keys) => format!("scheduled_words_{}", keys.name.len()),
        RemindersView::Kinds(_) => "scheduled_types".to_owned(),
        RemindersView::Timer(_) => "scheduled_timer".to_owned(),
    }
}

/// The same for a page with the waypoints of the crew.
fn kind_of_user(page: &UserView) -> String {
    let told = |by| match by {
        PlacedBy::Radials => "radials",
        PlacedBy::Distance => "distance",
        PlacedBy::Spot => "spot",
    };
    let name = match page {
        UserView::List(_) => "list",
        UserView::Menu(..) => "menu",
        UserView::Asks(UserQuestion::Delete(_)) => "delete",
        UserView::Asks(UserQuestion::DeleteAll) => "delete_all",
        UserView::Draft(page) if page.is_new => "create",
        UserView::Draft(_) => "edit",
        UserView::Name(_) | UserView::Comment(_) => "name",
        UserView::Preview(_) => "preview",
        UserView::Place(page) => return format!("user_by_{}", told(page.by)),
        UserView::Number(number, _) => {
            return format!("user_number_{}", number.as_str().to_lowercase());
        }
        UserView::Coordinates(..) => "coordinates",
    };
    format!("user_{name}")
}

/// The same for a page with a utility.
fn kind_of_utilities(page: &UtilitiesView) -> String {
    let name = match page {
        UtilitiesView::Menu([[first, ..], ..]) => {
            format!("menu_{}", first.unwrap().as_str().to_lowercase())
        }
        UtilitiesView::Timers(page) => {
            let way = match page.direction {
                TimerDirection::Up => "up",
                TimerDirection::Down => "down",
            };
            let state = if page.is_running { "_running" } else { "" };
            format!("timer_{way}{state}")
        }
        UtilitiesView::Preset(_) => "timer_preset".to_owned(),
        UtilitiesView::Trip(_) => "timer_trip".to_owned(),
        UtilitiesView::Air(page) if page.uses_sensors => "air_told".to_owned(),
        UtilitiesView::Air(_) => "air_entered".to_owned(),
        UtilitiesView::AirEntry(input, ..) => format!("air_{}", input.as_str().to_lowercase()),
        UtilitiesView::AirResults(_) => "air_results".to_owned(),
        UtilitiesView::Descent(DescentView::Shown(_)) => "descent".to_owned(),
        UtilitiesView::Descent(DescentView::Menu(_)) => "descent_menu".to_owned(),
        UtilitiesView::Descent(DescentView::Targets(_)) => "descent_targets".to_owned(),
        UtilitiesView::Descent(DescentView::Number(number, ..)) => {
            format!("descent_{}", number.as_str().to_lowercase())
        }
        UtilitiesView::Fuel(FuelView::Shown(page)) => {
            let source = if page.uses_sensors { "told" } else { "entered" };
            format!("fuel_{source}_{}", kind_of_stretch(page.stretch))
        }
        UtilitiesView::Fuel(FuelView::Number(number, _)) => {
            format!("fuel_{}", number.as_str().to_lowercase())
        }
        UtilitiesView::Fuel(FuelView::Results(page)) => {
            format!("fuel_results_{}", kind_of_stretch(page.stretch))
        }
        UtilitiesView::Stretch(StretchList::Plans(_)) => "stretch_plans".to_owned(),
        UtilitiesView::Stretch(StretchList::Legs(_)) => "stretch_legs".to_owned(),
        UtilitiesView::Prediction(page) => {
            let state = match (page.waypoint, page.can_compute) {
                (None, _) => "",
                (Some(_), true) => "_chosen",
                (Some(_), false) => "_computing",
            };
            format!("prediction{state}")
        }
        UtilitiesView::Reminders(page) => kind_of_reminders(page),
        UtilitiesView::Checklists(page) => super::checklists::name(page).to_owned(),
        UtilitiesView::Logs(_) => "logs".to_owned(),
        UtilitiesView::Date(page) => page.list.map_or_else(
            || "date".to_owned(),
            |list| {
                let [name, _] = list.part.names();
                format!("date_{}", name.to_lowercase())
            },
        ),
        UtilitiesView::Time(_) => "time".to_owned(),
        UtilitiesView::TripPlan(TripPlanView::Shown(page)) => {
            let source = if page.uses_sensors { "told" } else { "entered" };
            format!("trip_{source}_{}", kind_of_stretch(page.stretch))
        }
        UtilitiesView::TripPlan(TripPlanView::GroundSpeed(_)) => "trip_ground_speed".to_owned(),
        UtilitiesView::TripPlan(TripPlanView::Results(page)) => {
            format!("trip_results_{}", kind_of_stretch(page.stretch))
        }
    };
    let signs = name
        .chars()
        .map(|sign| if sign.is_alphanumeric() { sign } else { '_' });
    format!("utilities_{}", signs.collect::<String>())
}

const fn kind_of_stretch(stretch: Option<StretchView>) -> &'static str {
    match stretch {
        Some(stretch) => match (stretch.mode, stretch.begins_here, stretch.is_whole) {
            (StretchMode::Points, false, _) => "points",
            (StretchMode::Points, true, _) => "from_here",
            (StretchMode::Plan, _, true) => "plan",
            (StretchMode::Plan, _, false) => "leg",
        },
        None => "nowhere",
    }
}

/// The same for a page with procedures.
fn kind_of_procedures(page: &ProceduresView) -> String {
    let name = match page {
        ProceduresView::Overview(page) => {
            let has_any = page.kinds.iter().any(|(_, loaded)| loaded.is_some());
            if has_any { "loaded" } else { "empty" }.to_owned()
        }
        ProceduresView::Selection(page) => {
            let state = if page.chosen.is_some() { "" } else { "_empty" };
            format!("{}{state}", page.kind.as_str())
        }
        ProceduresView::List(page) => match page.list {
            ProcedureList::Procedures { kind, .. } => format!("list_{}", kind.as_str()),
            ProcedureList::Channel { .. } => "list_channel".to_owned(),
            ProcedureList::Every { .. } => "list_every".to_owned(),
            ProcedureList::Transitions { .. } => "transitions".to_owned(),
            ProcedureList::Runways { .. } => "runways".to_owned(),
        },
        ProceduresView::Channel(_) => "channel".to_owned(),
        ProceduresView::Options(page) => format!("options_{}", page.kind.as_str()),
        ProceduresView::Removes(kind, _) => format!("removes_{}", kind.as_str()),
    };
    format!("procedures_{}", name.to_lowercase())
}

/// Each page once, with a unit that shows it.
pub(super) fn pages() -> Shots {
    pages_from([
        Bench::starting(),
        Bench::new(),
        nav_side(),
        Bench::asking(),
        direct_course(),
        procedures::loaded(),
        procedures::missed(),
        procedures::hold(),
        with_airway(AirwayRows::Whole, 2),
        banner::in_plan(3),
    ])
}

/// Each page that a finger finds from where the `first` ones are.
pub(super) fn pages_from(first: impl IntoIterator<Item = Bench>) -> Shots {
    let mut found: Shots = Vec::new();
    let mut waiting: VecDeque<Bench> = first.into_iter().collect();
    while let Some(bench) = waiting.pop_front() {
        let kind = kind(&bench.unit.screen().unwrap());
        if found.iter().any(|(known, _)| *known == kind) {
            continue;
        }
        for (touch, _) in touches(&bench) {
            let mut next = bench.clone();
            if next.unit.act(Action::Touch(touch)).is_ok() {
                next.wait(0.25);
                waiting.push_back(next);
            }
        }
        found.push((kind, bench));
    }
    found
}

/// A unit whose windows show the receiver for navigation, on the page of its keypad.
fn nav_side() -> Bench {
    let mut bench = Bench::new();
    bench.act(Action::Down(Key::SmallKnob));
    bench.act(Action::Up(Key::SmallKnob));
    bench.act(Action::Touch(Touch::StandbyWindow));
    bench.wait(0.25);
    bench
}

/// A unit on whose page for a direct course nothing was chosen yet.
fn direct_course() -> Bench {
    let mut bench = Bench::new();
    bench.act(Action::Down(Key::DirectTo));
    bench.act(Action::Up(Key::DirectTo));
    bench.wait(0.25);
    bench
}
