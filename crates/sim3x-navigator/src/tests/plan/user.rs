//! The pages with the waypoints of the crew (190-01004-03 Rev. P, sec. 7.7 and 7.8).

mod place;

use super::info::info;
use super::*;

const NOT_THERE: Result<(), Refused> = Err(Refused::KeyInhibited);
/// Where the aircraft of the bench is.
const HERE: [f64; 2] = [40.0, -75.0];

fn spot([latitude, longitude]: [f64; 2]) -> Spot {
    Spot {
        latitude: Latitude::new(latitude).unwrap(),
        longitude: Longitude::new(longitude).unwrap(),
    }
}

pub(super) fn own(ident: &str) -> Place {
    let mut place = place(ident, "BTG247 / 17");
    place.waypoint.kind = WaypointKind::User;
    place
}

fn range(ident: &str) -> Waypoint {
    Waypoint {
        kind: WaypointKind::Vor,
        ..place(ident, "").waypoint
    }
}

/// The store with so many.
const fn storing(count: usize) -> UserStore {
    UserStore { count, room: 3_000 }
}

/// Told by a radial and a distance.
fn by_distance() -> PlaceParts {
    PlaceParts {
        from: [Some(range("BTG")), None],
        radials: [Direction::new(247.3).ok(), None],
        distance: miles(16.8),
        spot: None,
    }
}

impl Bench {
    pub(super) fn user(&mut self, touch: UserTouch) -> Result<(), Refused> {
        self.touch(Touch::User(touch))
    }

    /// Somebody answers what the unit asks, with `change` made to it.
    fn tell_of_user(&mut self, change: impl FnOnce(&mut UserAnswer)) {
        let search = self.unit.asks_user().unwrap();
        let mut answer = UserAnswer {
            search,
            ends: ["DOCK", "PIER"].map(text),
            rows: [None; USER_ROWS],
            free: text("USR001"),
            is_taken: false,
            spot: Some(spot([41.0, -74.0])),
            area: text("NE USA"),
            parts: Some(by_distance()),
        };
        change(&mut answer);
        self.inputs.page = Some(PageAnswer::User(answer));
        self.wait(STEP_S);
    }

    pub(super) fn told_of_user(&mut self) {
        self.tell_of_user(|_| {});
    }

    /// Behind `key` of the menu.
    fn at(key: InfoKey) -> Self {
        let mut bench = Self::new();
        bench.inputs.user_store = Some(storing(2));
        bench.inputs.variation.deg = Some(-11.0);
        bench.touch(Touch::Home(HomeKey::WaypointInfo)).unwrap();
        bench.touch(Touch::Info(InfoTouch::Menu(key))).unwrap();
        bench.wait(STEP_S);
        if key == InfoKey::Create {
            bench.told_of_user();
        }
        bench
    }

    /// On the page of one that is in the store.
    fn at_dock() -> Self {
        let mut bench = Self::at(InfoKey::User);
        bench.touch(Touch::Info(InfoTouch::Waypoint)).unwrap();
        bench.look_up("DOCK", &[own("DOCK")], None);
        bench.touch(Touch::Enter).unwrap();
        bench.tell(stored());
        bench
    }

    /// On the page on which its place is told in that way.
    fn placing(by: PlacedBy) -> Self {
        let mut bench = Self::at(InfoKey::Create);
        bench.user(UserTouch::Place).unwrap();
        bench.told_of_user();
        if by != PlacedBy::Distance {
            bench.user(UserTouch::By(by)).unwrap();
            bench.told_of_user();
        }
        bench
    }
}

/// What the databases tell of it, an airport.
pub(super) fn stored() -> Facts {
    Facts {
        place: own("DOCK"),
        what: Text::EMPTY,
        city: Text::EMPTY,
        area: Text::EMPTY,
        variation_deg: -11.0,
        class: Text::EMPTY,
        khz: None,
        nearest: None,
        airport: None,
        user: Some(UserFacts {
            is_airport: true,
            elevation_ft: Some(807.0),
            reference: Some(Reference {
                waypoint: range("PIE"),
                bearing: Direction::new(159.0).unwrap(),
                distance: miles(8.5).unwrap(),
                variation_deg: -11.0,
            }),
        }),
    }
}

fn view(bench: &Bench) -> UserView {
    match bench.page() {
        PageView::User(view) => view,
        page => panic!("{page:?}"),
    }
}

fn draft(bench: &Bench) -> UserDraftView {
    match view(bench) {
        UserView::Draft(view) => view,
        view => panic!("{view:?}"),
    }
}

fn told_place(bench: &Bench) -> UserPlaceView {
    match view(bench) {
        UserView::Place(view) => view,
        view => panic!("{view:?}"),
    }
}

fn coordinates(bench: &Bench) -> [String; 2] {
    match view(bench) {
        UserView::Coordinates(entry, _) => entry.lines().map(|line| line.to_string()),
        view => panic!("{view:?}"),
    }
}

fn asked(bench: &mut Bench) -> UserRequest {
    match bench.unit.take_request() {
        Some(PlanRequest::User(request)) => request,
        request => panic!("{request:?}"),
    }
}

// Fig. 7-21.
#[test]
fn the_page_of_one_tells_from_where_it_is_told_and_how_many_there_are() {
    let mut bench = Bench::at(InfoKey::User);
    let InfoView::User(empty) = info(&bench) else {
        panic!("{:?}", info(&bench));
    };
    assert_eq!((empty.chosen, empty.is_stored), (None, false));
    assert_eq!(empty.used, Some([2, 3_000]));
    for touch in [UserTouch::Edit, UserTouch::Delete] {
        assert_eq!(bench.user(touch), NOT_THERE);
    }

    bench = Bench::at_dock();
    let InfoView::User(shown) = info(&bench) else {
        panic!("{:?}", info(&bench));
    };
    assert_eq!(shown.chosen, Some(own("DOCK").waypoint));
    assert_eq!(shown.comment.as_str(), "BTG247 / 17");
    assert!(shown.is_stored);
    let from = shown.reference.unwrap();
    assert_eq!(from.ident.as_str(), "PIE");
    let radial = from.bearing.unwrap().direction.get();
    assert!((radial - 170.0).abs() < 1e-9, "by the compass there");
    // The display takes it out.
    let gone = Facts {
        user: None,
        ..stored()
    };
    bench.tell(gone);
    assert_eq!(bench.user(UserTouch::Edit), NOT_THERE);
}

// Fig. 7-24 and sec. 7.8.
#[test]
fn one_more_is_made_with_what_the_crew_enters() {
    let mut bench = Bench::at(InfoKey::Create);
    assert_eq!(
        bench.unit.asks_user(),
        Some(UserSearch::Draft(
            None,
            DraftPlace {
                by: PlacedBy::Distance,
                before: Some(spot(HERE)),
                entered: None,
                north_deg: None,
            }
        ))
    );
    let shown = draft(&bench);
    assert!(shown.is_new && !shown.is_airport);
    assert_eq!(shown.name.as_str(), "USR001");
    assert_eq!(shown.place.distance, miles(16.8));
    let right = |is_new, works| Right::StoreUser { is_new, works };
    assert_eq!(bench.view().right, right(true, true));
    assert_eq!(bench.view().left.back, Some(BackKey::Cancel));
    for touch in [UserTouch::Comment, UserTouch::Temporary, UserTouch::Preview] {
        bench.user(touch).unwrap();
        if touch == UserTouch::Comment {
            for sign in "RIVER OVERLOOK".chars() {
                bench.touch(Touch::Sign(sign)).unwrap();
            }
            bench.touch(Touch::Enter).unwrap();
        } else if touch == UserTouch::Preview {
            assert!(matches!(view(&bench), UserView::Preview(_)));
            bench.touch(Touch::Back).unwrap();
        }
    }
    assert!(draft(&bench).is_temporary);
    assert_eq!(draft(&bench).comment.unwrap().as_str(), "RIVER OVERLOOK");
    // Only an airport has a height that is entered.
    let height = UserTouch::Number(UserNumber::Elevation);
    assert_eq!(bench.user(height), NOT_THERE);
    bench.user(UserTouch::Airport).unwrap();
    bench.user(height).unwrap();
    bench.digits(&[8, 0, 7]);
    bench.touch(Touch::Enter).unwrap();

    bench.user(UserTouch::Name).unwrap();
    for sign in "RIVER1".chars() {
        bench.touch(Touch::Sign(sign)).unwrap();
    }
    assert!(bench.touch(Touch::Sign('X')).is_err(), "six places");
    bench.touch(Touch::Enter).unwrap();
    // Nobody has told yet whether another has that name.
    assert_eq!(bench.view().right, right(true, false));
    assert_eq!(bench.user(UserTouch::Store), NOT_THERE);
    bench.told_of_user();
    bench.user(UserTouch::Store).unwrap();
    let UserRequest::Create(point) = asked(&mut bench) else {
        panic!("one more");
    };
    assert_eq!(point.name.as_str(), "RIVER1");
    assert_eq!(
        (point.is_airport, point.is_temporary, point.elevation_ft),
        (true, true, Some(807.0))
    );
    assert_eq!(point.comment.unwrap().as_str(), "RIVER OVERLOOK");
    assert_eq!(point.place.before, Some(spot(HERE)));
    let InfoView::User(shown) = info(&bench) else {
        panic!("{:?}", info(&bench));
    };
    assert_eq!(shown.chosen.unwrap().ident.as_str(), "RIVER1");
}

// Sec. 7.7.3.
#[test]
fn one_that_is_there_is_changed_under_its_name() {
    let mut bench = Bench::at_dock();
    bench.user(UserTouch::Edit).unwrap();
    bench.told_of_user();
    let shown = draft(&bench);
    assert!(!shown.is_new && shown.is_airport);
    assert_eq!(shown.name.as_str(), "DOCK");
    assert_eq!(shown.elevation_ft, Some(807.0));
    let Some(UserSearch::Draft(None, place)) = bench.unit.asks_user() else {
        panic!("its own name is not one that another has");
    };
    assert_eq!(place.before, Some(spot([41.0, -74.0])));

    bench.user(UserTouch::Place).unwrap();
    bench.told_of_user();
    bench.user(UserTouch::Number(UserNumber::Distance)).unwrap();
    bench.digits(&[1, 2]);
    bench.touch(Touch::Point).unwrap();
    bench.digits(&[5]);
    bench.touch(Touch::Enter).unwrap();
    assert_eq!(told_place(&bench).distance, miles(12.5));
    bench.touch(Touch::Back).unwrap();
    assert_eq!(draft(&bench).elevation_ft, None, "that of the place before");
    bench.told_of_user();
    bench.user(UserTouch::Store).unwrap();
    let UserRequest::Change(name, point) = asked(&mut bench) else {
        panic!("a change");
    };
    assert_eq!([name, point.name].map(|name| name.as_str().len()), [4, 4]);
    let entered = point.place.entered.unwrap();
    assert_eq!(entered.distance, miles(12.5));
    assert_eq!(entered.from, by_distance().from);
}

#[test]
fn a_name_that_another_has_and_a_full_memory_are_told() {
    let mut bench = Bench::at(InfoKey::Create);
    bench.tell_of_user(|answer| answer.is_taken = true);
    assert_eq!(bench.user(UserTouch::Store), NOT_THERE);
    assert_eq!(bench.view().notice, Some(Notice::NameTaken));
    bench.inputs.user_store = Some(storing(3_000));
    bench.told_of_user();
    assert_eq!(bench.user(UserTouch::Store), NOT_THERE);
    assert_eq!(bench.view().notice, Some(Notice::UserListFull));
    assert_eq!(bench.unit.take_request(), None);
    // A place that leads nowhere cannot be stored.
    bench.tell_of_user(|answer| answer.spot = None);
    let dead = Right::StoreUser {
        is_new: true,
        works: false,
    };
    assert_eq!(bench.view().right, dead);
    assert_eq!(bench.user(UserTouch::Store), NOT_THERE);
}

// Sec. 7.7.2, 7.7.4 and 7.7.5.
#[test]
fn the_list_leads_to_each_and_all_are_taken_out_after_a_question() {
    let mut bench = Bench::at(InfoKey::User);
    bench.user(UserTouch::ViewAll).unwrap();
    assert_eq!(bench.unit.asks_user(), Some(UserSearch::List(0)));
    bench.tell_of_user(|answer| {
        answer.rows[0] = Some(own("DOCK"));
        answer.rows[1] = Some(own("PIER"));
    });
    let UserView::List(list) = view(&bench) else {
        panic!("{:?}", view(&bench));
    };
    assert_eq!(list.lines.iter().flatten().count(), 2);
    assert_eq!(bench.user(UserTouch::Row(2)), NOT_THERE);
    bench.user(UserTouch::Row(1)).unwrap();
    let InfoView::User(shown) = info(&bench) else {
        panic!("{:?}", info(&bench));
    };
    assert_eq!(shown.chosen, Some(own("PIER").waypoint));

    bench.user(UserTouch::ViewAll).unwrap();
    bench.user(UserTouch::Menu).unwrap();
    assert_eq!(view(&bench), UserView::Menu(true, UserFilter::All));
    bench.user(UserTouch::Filter).unwrap();
    assert_eq!(view(&bench), UserView::Menu(true, UserFilter::Airports));
    bench.user(UserTouch::Filter).unwrap();
    assert_eq!(view(&bench), UserView::Menu(true, UserFilter::Temporary));
    bench.user(UserTouch::Filter).unwrap();
    assert_eq!(view(&bench), UserView::Menu(true, UserFilter::All));
    bench.user(UserTouch::DeleteAll).unwrap();
    assert_eq!(bench.unit.take_request(), None, "it asks first");
    assert_eq!(view(&bench), UserView::Asks(UserQuestion::DeleteAll));
    bench.touch(Touch::Back).unwrap();
    assert_eq!(view(&bench), UserView::Menu(true, UserFilter::All));
    bench.user(UserTouch::DeleteAll).unwrap();
    bench.user(UserTouch::Accept).unwrap();
    assert_eq!(asked(&mut bench), UserRequest::DeleteAll);
    bench.inputs.user_store = Some(storing(0));
    bench.told_of_user();
    let UserView::List(list) = view(&bench) else {
        panic!("{:?}", view(&bench));
    };
    assert_eq!(list.ends, None);
    bench.user(UserTouch::Menu).unwrap();
    assert_eq!(view(&bench), UserView::Menu(false, UserFilter::All));
    assert_eq!(bench.user(UserTouch::DeleteAll), NOT_THERE);

    let mut bench = Bench::at_dock();
    bench.user(UserTouch::Delete).unwrap();
    let question = UserQuestion::Delete(text("DOCK"));
    assert_eq!(view(&bench), UserView::Asks(question));
    bench.user(UserTouch::Accept).unwrap();
    assert_eq!(asked(&mut bench), UserRequest::Delete(text("DOCK")));
    let InfoView::User(shown) = info(&bench) else {
        panic!("{:?}", info(&bench));
    };
    assert_eq!(shown.chosen, None);
}
