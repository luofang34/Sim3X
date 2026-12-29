//! The waypoints of the crew at the navigator (190-01004-03 Rev. P, sec. 7.7 and 7.8).

use std::format;
use std::string::String;

use sim3x_avionics::navdata::UserSymbol;
use sim3x_avionics::suite::fms::{MAX_USER, UserCommand};
use sim3x_navigator::{
    InfoKey, InfoTouch, InfoView, Listed, NearestKey, NearestList, NearestTouch, NearestView,
    PlacedBy, UserDraftView, UserNumber, UserPlaceView, UserPointView, UserTouch, UserView,
};

use super::*;

impl Planning {
    /// Leads to a page with waypoints from the Home page.
    pub(super) fn info_page(&mut self, key: InfoKey) {
        self.touch(Touch::Home(HomeKey::WaypointInfo));
        self.touch(Touch::Info(InfoTouch::Menu(key)));
    }

    /// Another key of the menu, which is shown.
    fn info_again(&mut self, key: InfoKey) {
        self.touch(Touch::Info(InfoTouch::Menu(key)));
    }

    pub(super) fn user(&mut self, touch: UserTouch) {
        self.touch(Touch::User(touch));
    }

    fn user_page(&self) -> UserView {
        match self.page() {
            PageView::User(view) => view,
            page => panic!("{page:?}"),
        }
    }

    fn draft(&self) -> UserDraftView {
        match self.user_page() {
            UserView::Draft(view) => view,
            view => panic!("{view:?}"),
        }
    }

    fn told_place(&self) -> UserPlaceView {
        match self.user_page() {
            UserView::Place(view) => view,
            view => panic!("{view:?}"),
        }
    }

    /// The page of the one that was chosen.
    fn one(&self) -> UserPointView {
        match self.page() {
            PageView::Info(InfoView::User(view)) => view,
            page => panic!("{page:?}"),
        }
    }

    /// The names in view.
    fn listed(&self) -> Vec<String> {
        let UserView::List(view) = self.user_page() else {
            panic!("{:?}", self.user_page());
        };
        let lines = view.lines.into_iter().flatten();
        lines
            .map(|line| line.place.waypoint.ident.as_str().to_owned())
            .collect()
    }

    /// Types `figures` behind the key for a number.
    pub(super) fn type_in(&mut self, number: UserNumber, figures: &str) {
        self.user(UserTouch::Number(number));
        self.type_figures(figures);
        self.touch(Touch::Enter);
    }

    fn type_figures(&mut self, figures: &str) {
        for sign in figures.chars() {
            self.touch(match sign.to_digit(10) {
                Some(digit) => Touch::Digit(digit as u8),
                None => Touch::Point,
            });
        }
    }

    /// The one with that name in the store of the suite.
    pub(super) fn crew(&self, name: &str) -> Option<&NavPoint> {
        let mut points = self.bench.suite.fms.user_points.iter();
        points.find(|point| point.ident == name)
    }

    /// The crew stores one at the display.
    fn keep(&mut self, point: NavPoint) {
        self.display(PlanCommand::User(UserCommand::Store(point.into())))
            .unwrap();
    }

    fn notice(&self) -> Option<Notice> {
        self.view().notice
    }

    /// Whether the unit takes `touch` now.
    fn takes(&mut self, touch: UserTouch) -> bool {
        let unit = self.bench.stack.navigator_mut().unwrap();
        let taken = unit.act(Work::Touch(Touch::User(touch))).is_ok();
        self.step();
        self.step();
        taken
    }
}

/// Without a comment, which the databases of the demonstration give every point of theirs.
fn own(ident: &str, course_deg: f64, nm: f64) -> NavPoint {
    let mut point = point(ident, PointKind::User, course_deg, nm);
    point.name = Default::default();
    point.elevation_ft = None;
    point
}

fn is_there(at: LatLon, wanted: LatLon) -> bool {
    at.distance_nm(wanted) < 0.01
}

/// Sec. 7.8, by a radial and a distance.
#[test]
fn one_that_is_made_at_the_navigator_is_in_the_store_of_both() {
    let mut planning = Planning::abroad();
    planning.info_page(InfoKey::Create);
    let draft = planning.draft();
    assert!(draft.is_new);
    assert_eq!(draft.name.as_str(), "USR001");
    let here = planning.at();
    let range = planning.world.nearest(PointKind::Vor, here, 1).remove(0);
    assert_eq!(draft.place.by, PlacedBy::Distance);
    assert_eq!(draft.place.from[0].unwrap().as_str(), range.ident.as_str());
    let far = draft.place.distance.unwrap().get();
    assert!((far - range.at.distance_nm(here)).abs() < 0.2);

    planning.user(UserTouch::Name);
    planning.enter("DOCK");
    planning.user(UserTouch::Place);
    planning.user(UserTouch::From(0));
    planning.enter("COL");
    planning.type_in(UserNumber::Radial(0), "90");
    planning.type_in(UserNumber::Distance, "12.5");
    let told = planning.told_place();
    assert_eq!(told.from[0].unwrap().as_str(), "COL");
    assert!(!told.area.is_empty());
    planning.touch(Touch::Back);
    planning.user(UserTouch::Store);

    let from = planning.named("COL").at;
    let at = from.moved(90.0 + VARIATION_DEG, 12.5);
    let made = planning.crew("DOCK").unwrap();
    assert!(is_there(made.at, at), "{made:?}");
    assert_eq!(made.kind, PointKind::User);
    assert_eq!(
        made.elevation_ft,
        planning.world.terrain_ft(made.at),
        "as at the display"
    );
    let shown = planning.one();
    assert_eq!(shown.chosen.unwrap().ident.as_str(), "DOCK");
    assert!(shown.is_stored);
    assert_eq!(shown.used, Some([1, MAX_USER]));
    let near = planning.world.nearest(PointKind::Vor, at, 1).remove(0);
    let told = shown.reference.unwrap();
    assert_eq!(told.ident.as_str(), near.ident.as_str());
    let radial = told.bearing.unwrap().direction.get();
    let radial_deg = near.at.course_deg(at) - VARIATION_DEG;
    assert!(
        wrap_180(radial - radial_deg).abs() < 0.1,
        "{radial} {radial_deg}"
    );
    let miles = near.at.distance_nm(at);
    assert_eq!(
        shown.comment.as_str(),
        format!("{}{radial_deg:03.0} / {miles:.0}", near.ident),
        "by the compass there"
    );
    // The next one has the next free name.
    planning.touch(Touch::Back);
    planning.info_again(InfoKey::Create);
    assert_eq!(planning.draft().name.as_str(), "USR001");
}

/// Two radials that hardly cross tell a place badly.
#[test]
fn the_second_range_is_one_whose_radial_crosses_that_of_the_first() {
    let mut planning = Planning::abroad();
    let here = planning.at();
    let first = planning.world.nearest(PointKind::Vor, here, 1).remove(0);
    let mut behind = point("BHD", PointKind::Vor, 0.0, 0.0);
    behind.at = first.at.moved(here.course_deg(first.at) + 5.0, 1.0);
    planning.world.more.push(behind);
    let near = planning.world.nearest(PointKind::Vor, here, 2);
    assert_eq!(near[1].ident, "BHD");

    planning.info_page(InfoKey::Create);
    planning.user(UserTouch::Place);
    planning.user(UserTouch::By(PlacedBy::Radials));
    let told = planning.told_place();
    let from = told.from.map(|from| planning.named(from.unwrap().as_str()));
    assert_eq!(from[0].ident, first.ident);
    let [one, other] = [0, 1].map(|nth| here.course_deg(from[nth].at));
    let sine = (one - other).to_radians().sin().abs();
    assert!(sine >= 0.5, "{} {one} {other}", from[1].ident);
}

/// Sec. 7.8.2 and 7.8.3: the same place in each of the three ways, and another one by its figures.
#[test]
fn a_place_can_be_told_in_three_ways() {
    let mut planning = Planning::abroad();
    planning.info_page(InfoKey::Create);
    let here = planning.at();
    planning.user(UserTouch::Place);
    planning.user(UserTouch::By(PlacedBy::Radials));
    let told = planning.told_place();
    let [Some(one), Some(other)] = told.from else {
        panic!("{told:?}");
    };
    assert_ne!(one, other);
    // The radials alone lead there.
    for nth in [0, 1] {
        let degrees = told.radials[nth].unwrap().direction.get();
        planning.type_in(UserNumber::Radial(nth), &format!("{degrees:.1}"));
    }
    planning.user(UserTouch::By(PlacedBy::Spot));
    let written = planning.told_place().position.unwrap();
    let there = LatLon::new(written[0].degrees().unwrap(), written[1].degrees().unwrap());
    assert!(there.distance_nm(here) < 1.0, "{there:?} {here:?}");

    planning.user(UserTouch::Coordinates);
    planning.type_figures("4130000744530");
    planning.touch(Touch::Enter);
    let written = planning.told_place().position.unwrap();
    assert_eq!(
        written.map(|line| format!("{line}")),
        ["N41\u{b0}30.00'", "W074\u{b0}45.30'"]
    );
    planning.touch(Touch::Back);
    planning.user(UserTouch::Store);
    let made = planning.crew("USR001").unwrap().at;
    assert!(is_there(made, LatLon::new(41.5, -74.755)), "{made:?}");
}

#[test]
fn a_name_means_one_place_and_the_memory_has_an_end() {
    let mut planning = Planning::abroad();
    planning.keep(own("DOCK", 90.0, 10.0));
    planning.info_page(InfoKey::Create);
    planning.user(UserTouch::Name);
    planning.enter("DOCK");
    assert!(!planning.takes(UserTouch::Store));
    assert_eq!(planning.notice(), Some(Notice::NameTaken));
    assert!(
        planning
            .crew("DOCK")
            .is_some_and(|dock| { is_there(dock.at, own("DOCK", 90.0, 10.0).at) })
    );

    planning.user(UserTouch::Name);
    planning.enter("PIER");
    let points = &mut planning.bench.suite.fms.user_points;
    let more = (points.len()..MAX_USER).map(|nth| own(&format!("P{nth}"), 90.0, 10.0));
    points.extend(more.collect::<Vec<_>>());
    planning.step();
    planning.step();
    assert!(!planning.takes(UserTouch::Store));
    assert_eq!(planning.notice(), Some(Notice::UserListFull));
    assert_eq!(planning.bench.suite.fms.user_points.len(), MAX_USER);
}

/// The display can take the name after the navigator has heard that it is free.
#[test]
fn a_name_that_the_display_takes_first_is_that_of_its_waypoint() {
    let mut planning = Planning::abroad();
    let first = own("DOCK", 90.0, 10.0);
    planning.info_page(InfoKey::Create);
    planning.user(UserTouch::Name);
    planning.enter("DOCK");
    planning.keep(first.clone());
    assert!(planning.takes(UserTouch::Store), "it has not heard of it");
    assert_eq!(planning.bench.suite.fms.user_points, [first]);
}

/// The display has more symbols than an airport and the usual one.
#[test]
fn the_symbol_of_the_display_stays_with_a_waypoint_that_is_changed() {
    let mut planning = Planning::abroad();
    let mut dock = own("DOCK", 90.0, 10.0);
    dock.symbol = UserSymbol::Tower;
    planning.keep(dock);
    let change = |planning: &mut Planning, touch| {
        planning.user(UserTouch::Edit);
        planning.user(touch);
        planning.user(UserTouch::Store);
    };
    planning.info_page(InfoKey::User);
    planning.touch(Touch::Info(InfoTouch::Waypoint));
    planning.enter("DOCK");
    planning.user(UserTouch::Edit);
    planning.user(UserTouch::Name);
    planning.enter("MAST");
    planning.user(UserTouch::Store);
    assert_eq!(planning.crew("MAST").unwrap().symbol, UserSymbol::Tower);
    change(&mut planning, UserTouch::Airport);
    assert_eq!(planning.crew("MAST").unwrap().symbol, UserSymbol::Airport);
    change(&mut planning, UserTouch::Airport);
    assert_eq!(planning.crew("MAST").unwrap().symbol, UserSymbol::Waypoint);
}

/// Sec. 7.7.2, 7.7.4 and 7.7.5.
#[test]
fn the_list_goes_along_with_what_the_display_does_and_all_can_be_taken_out() {
    let mut planning = Planning::abroad();
    for (ident, nm) in [("PIER", 5.0), ("DOCK", 30.0), ("QUAY", 12.0), ("BUOY", 8.0)] {
        planning.keep(own(ident, 90.0, nm));
    }
    planning.info_page(InfoKey::User);
    planning.user(UserTouch::ViewAll);
    assert_eq!(planning.listed(), ["BUOY", "DOCK", "PIER"]);
    let UserView::List(view) = planning.user_page() else {
        panic!("{:?}", planning.user_page());
    };
    let ends = view.ends.unwrap();
    assert_eq!(ends.map(|end| end.as_str().to_owned()), ["BUOY", "QUAY"]);
    planning.touch(Touch::Down);
    assert_eq!(planning.listed(), ["DOCK", "PIER", "QUAY"]);

    planning
        .display(PlanCommand::User(UserCommand::Delete("DOCK".into())))
        .unwrap();
    planning.step();
    planning.step();
    assert_eq!(planning.listed(), ["BUOY", "PIER", "QUAY"]);
    // Another one is there without one more.
    let change = UserCommand::Change("BUOY".into(), own("ROCK", 90.0, 8.0).into());
    planning.display(PlanCommand::User(change)).unwrap();
    planning.step();
    planning.step();
    assert_eq!(planning.listed(), ["PIER", "QUAY", "ROCK"]);

    planning.user(UserTouch::Row(0));
    assert_eq!(planning.one().chosen.unwrap().ident.as_str(), "PIER");
    planning.user(UserTouch::Delete);
    assert!(planning.crew("PIER").is_some(), "it asks first");
    planning.user(UserTouch::Accept);
    assert!(planning.crew("PIER").is_none());
    assert_eq!(planning.one().chosen, None);

    planning.user(UserTouch::ViewAll);
    planning.user(UserTouch::Menu);
    planning.user(UserTouch::DeleteAll);
    planning.user(UserTouch::Accept);
    assert_eq!(planning.bench.suite.fms.user_points.len(), 0);
    assert_eq!(planning.listed(), [""; 0]);
}

/// Sec. 12.2 and 12.7: an airport of the crew is among the nearest of both kinds.
#[test]
fn those_nearest_are_listed_and_the_airports_among_the_airports() {
    let mut planning = Planning::abroad();
    let here = planning.at();
    let mut strip = own("STRIP", 0.0, 0.0);
    (strip.at, strip.symbol) = (here.moved(45.0, 0.5), UserSymbol::Airport);
    let mut dock = own("DOCK", 0.0, 0.0);
    dock.at = here.moved(45.0, 3.0);
    planning.keep(dock);
    planning.keep(strip);
    let mut places = |key| {
        planning.touch(Touch::Home(HomeKey::Nearest));
        planning.touch(Touch::Nearest(NearestTouch::Menu(key)));
        let PageView::Nearest(NearestView::Waypoints(view)) = planning.page() else {
            panic!("{:?}", planning.page());
        };
        planning.touch(Touch::Back);
        planning.touch(Touch::Back);
        view.lines
    };
    let own = places(NearestKey::User).map(|line| line.map(|line| line.place));
    let idents = own.map(|place| place.map(|place| place.waypoint.ident.as_str().to_owned()));
    assert_eq!(idents, [Some("STRIP".into()), Some("DOCK".into()), None]);
    let airports = NearestKey::Waypoints(NearestList::Kind(WaypointKind::Airport));
    let [first, second, _] = places(airports);
    let first = first.unwrap().place;
    assert_eq!(first.waypoint.ident.as_str(), "STRIP");
    let Listed::Landing { runway_ft, .. } = first.listed else {
        panic!("{first:?}");
    };
    assert_eq!(runway_ft, None, "nobody knows it");
    assert_eq!(second.unwrap().place.waypoint.kind, WaypointKind::Airport);
}

/// Sec. 4.1: the keyboard for an identifier finds them as it finds those of the databases.
#[test]
fn one_can_be_put_into_the_plan_by_its_name() {
    let mut planning = Planning::new();
    planning.keep(own("DOCK", 90.0, 10.0));
    planning.plan(PlanTouch::Add);
    planning.enter("DOCK");
    assert_eq!(planning.idents(), ["DOCK"]);
    let added = planning.flown().plan.legs[0].point().unwrap().clone();
    assert_eq!(added, own("DOCK", 90.0, 10.0));
}
