//! The page between the columns: each kind of page has its keys and what stands beneath them.

use sim_glass::{Canvas, Rect, Theme};
use sim3x_navigator::{
    DescentView, FuelView, GuidanceView, HomeView, InfoView, NearestView, PageView, ProceduresView,
    Right, TripPlanView, UtilitiesView, View,
};

use super::keys::Key;
use super::writing::Writing;
use super::{
    entries, guidance, info, nearest, pads, plan, prediction, procedures, reminders, settings, sky,
    start, utilities,
};

/// The page.
const PAGE: Rect = Rect::new(68.0, 0.0, 412.0, 252.0);

pub(super) fn keys(view: &View) -> Vec<Key> {
    let writing = &Writing::of(view);
    match &view.page {
        PageView::Updates(page) => start::of_updates(page),
        PageView::SelfTest(page) => start::of_self_test(page),
        PageView::Number(page) => pads::of_number(page),
        PageView::Capacities(page) => start::of_capacities(page),
        PageView::Home(page) => settings::of_home(page),
        PageView::Dial(page) => pads::of_frequency(page),
        PageView::Find(page) => entries::of_finding(page),
        PageView::Recent(page) => entries::of_recent(page, writing),
        PageView::NearestFrequencies(page) => entries::of_stations(&page.lines, writing),
        PageView::Plan(page) => entries::of_stations(&page.lines, writing),
        PageView::Station(page) => entries::of_station(page, writing),
        PageView::Details(page) => entries::of_details(page, writing),
        PageView::Owns(page) => entries::of_owns(page, writing),
        PageView::Own(page) => entries::of_own(page, view.radio.side, writing),
        PageView::OwnName(page) => pads::of_words(&page.keys),
        PageView::System(page) => settings::of_system(page),
        PageView::Settings(page) => settings::of_page(page, writing),
        PageView::Choice(page) => entries::of_choice(page),
        PageView::Amount(page) => pads::of_amount(page),
        PageView::Planning(page) => plan::keys(page),
        PageView::Guidance(page) => guidance::keys(page, writing),
        PageView::Info(page) => info::keys(page, writing),
        PageView::Nearest(page) => nearest::keys(page, writing),
        PageView::Procedures(page) => procedures::keys(page),
        PageView::Utilities(page) => utilities::keys(page, writing),
        PageView::Databases(_) | PageView::Messages(_) | PageView::GpsStatus(_) => Vec::new(),
    }
}

/// How far apart the rows are that a finger moves on the page, pixels: none on one whose rows stay
/// where they are.
pub(super) fn pitch(view: &View) -> Option<f32> {
    let Right::Scroll(_) = view.right else {
        return None;
    };
    match &view.page {
        PageView::Utilities(UtilitiesView::Descent(_) | UtilitiesView::Stretch(_)) => {
            Some(entries::ROW_PITCH)
        }
        PageView::Utilities(UtilitiesView::Date(_)) => Some(prediction::LIST_PITCH),
        PageView::Utilities(UtilitiesView::Reminders(_)) => Some(reminders::LINE_PITCH),
        PageView::Home(_)
        | PageView::System(_)
        | PageView::Nearest(NearestView::Menu(_))
        | PageView::Utilities(_) => Some(settings::TILE_PITCH),
        PageView::Owns(_) => Some(entries::OWN_PITCH),
        PageView::Choice(page) => Some(entries::choice_pitch(page)),
        PageView::Info(InfoView::Runways(_)) => Some(entries::VALUE_PITCH),
        PageView::Settings(page) => settings::pitch(page.page),
        PageView::Planning(_)
        | PageView::Info(_)
        | PageView::Nearest(_)
        | PageView::Procedures(_)
        | PageView::Messages(_)
        | PageView::Recent(_)
        | PageView::NearestFrequencies(_)
        | PageView::Station(_)
        | PageView::Plan(_) => Some(entries::ROW_PITCH),
        PageView::Databases(_)
        | PageView::Guidance(_)
        | PageView::Updates(_)
        | PageView::SelfTest(_)
        | PageView::Number(_)
        | PageView::Capacities(_)
        | PageView::Dial(_)
        | PageView::Find(_)
        | PageView::Details(_)
        | PageView::Own(_)
        | PageView::OwnName(_)
        | PageView::GpsStatus(_)
        | PageView::Amount(_) => None,
    }
}

/// Draws what stands beneath the keys.
pub(super) fn draw(canvas: &mut Canvas<'_>, view: &View) {
    let writing = &Writing::of(view);
    canvas.fill(PAGE, ground(&view.page));
    match &view.page {
        PageView::Databases(page) => start::databases(canvas, page),
        PageView::Updates(_) => start::updates_title(canvas),
        PageView::SelfTest(page) => start::self_test(canvas, page),
        PageView::Number(page) => pads::number(canvas, page),
        PageView::Capacities(_) => start::capacities(canvas),
        PageView::Home(_) => settings::title(canvas, HomeView::TITLE),
        PageView::Messages(page) => entries::messages(canvas, page),
        PageView::Dial(page) => pads::frequency(canvas, page, writing),
        PageView::Find(page) => entries::finding(canvas, page),
        PageView::Recent(page) => entries::recent(canvas, page),
        PageView::NearestFrequencies(page) => entries::nearest(canvas, page, writing),
        PageView::Station(page) => entries::station_page(canvas, page),
        PageView::Details(page) => entries::details(canvas, page),
        PageView::Plan(page) => entries::plan(canvas, page, writing),
        PageView::Owns(page) => entries::owns(canvas, page),
        PageView::Own(page) => entries::own(canvas, page),
        PageView::OwnName(page) => {
            pads::words(canvas, "User Frequency Name", &page.entry, &page.keys);
        }
        PageView::System(_) => settings::title(canvas, "System"),
        PageView::Settings(page) => settings::draw(canvas, page),
        PageView::GpsStatus(page) => sky::draw(canvas, page, writing),
        PageView::Choice(page) => entries::choice(canvas, page),
        PageView::Amount(page) => pads::amount(canvas, page, writing),
        PageView::Planning(page) => plan::draw(canvas, page, writing),
        PageView::Guidance(page) => guidance::draw(canvas, page, writing),
        PageView::Info(page) => info::draw(canvas, page, writing),
        PageView::Nearest(page) => nearest::draw(canvas, page, writing),
        PageView::Procedures(page) => procedures::draw(canvas, page),
        PageView::Utilities(page) => utilities::draw(canvas, page, writing),
    }
}

/// Draws what stands on the keys and is more than they say themselves.
pub(super) fn over(canvas: &mut Canvas<'_>, view: &View) {
    match &view.page {
        PageView::Updates(page) => start::updates(canvas, page),
        PageView::Info(page) => info::over(canvas, page),
        PageView::Procedures(page) => procedures::over(canvas, page),
        _ => {}
    }
}

/// The pages of the start, of the system and the Home page have the ground of the unit, those of
/// the radios and the keypads a black one.
const fn ground(page: &PageView) -> sim_glass::Rgba8 {
    match page {
        PageView::Guidance(GuidanceView::Course(_))
        | PageView::Procedures(ProceduresView::List(_) | ProceduresView::Channel(_))
        | PageView::Utilities(
            UtilitiesView::Preset(_)
            | UtilitiesView::AirEntry(..)
            | UtilitiesView::Descent(DescentView::Number(..) | DescentView::Targets(_))
            | UtilitiesView::Fuel(FuelView::Number(..))
            | UtilitiesView::Stretch(_)
            | UtilitiesView::Reminders(_)
            | UtilitiesView::Date(_)
            | UtilitiesView::Time(_)
            | UtilitiesView::TripPlan(TripPlanView::GroundSpeed(_)),
        ) => Theme::BLACK,
        PageView::Info(InfoView::Menu | InfoView::Point(_))
        | PageView::Nearest(NearestView::Menu(_))
        | PageView::Databases(_)
        | PageView::Updates(_)
        | PageView::SelfTest(_)
        | PageView::Home(_)
        | PageView::System(_)
        | PageView::Settings(_)
        | PageView::Guidance(_)
        | PageView::Procedures(_)
        | PageView::Utilities(_)
        | PageView::GpsStatus(_) => Theme::BENEATH,
        PageView::Number(_)
        | PageView::Capacities(_)
        | PageView::Messages(_)
        | PageView::Dial(_)
        | PageView::Find(_)
        | PageView::Recent(_)
        | PageView::NearestFrequencies(_)
        | PageView::Station(_)
        | PageView::Details(_)
        | PageView::Plan(_)
        | PageView::Owns(_)
        | PageView::Own(_)
        | PageView::OwnName(_)
        | PageView::Choice(_)
        | PageView::Planning(_)
        | PageView::Info(_)
        | PageView::Nearest(_)
        | PageView::Amount(_) => Theme::BLACK,
    }
}
