//! The pages with the waypoints of the crew (190-01004-03 Rev. P, sec. 7.7 and 7.8).

use sim_glass::{Rgba8, Theme};
use sim3x_lines::{Direction, Latitude, Longitude, Miles};
use sim3x_navigator::{
    Facts, HomeKey, InfoKey, InfoTouch, Listed, PageAnswer, Place, PlaceParts, PlacedBy, Reference,
    Spot, Text, Touch, USER_ROWS, UserAnswer, UserFacts, UserNumber, UserSearch, UserStore,
    UserTouch, WaypointKind,
};

use super::bench::Bench;
use super::nearest::ORANGE;
use super::planning::press;
use super::route::{text, waypoint};
use super::{Shots, ink};

/// Those of fig. 7-22 and one more.
const POINTS: [(&str, &str, f64, f64); 4] = [
    ("FRNKCK", "PIE170 / 8", 1.7, 281.0),
    ("USR000", "SEA339 / 1", 2_195.0, 318.0),
    ("USR002", "SEA279 / 1", 2_195.0, 318.0),
    ("WWWWWWWWWW", "WWW360 / 999", 88.8, 8.0),
];

fn spot() -> Spot {
    Spot {
        latitude: Latitude::new(45.739).unwrap(),
        longitude: Longitude::new(-122.991_5).unwrap(),
    }
}

/// The store with them.
pub(super) const STORE: UserStore = UserStore {
    count: POINTS.len(),
    room: 3_000,
};

/// What the bench is told of them.
pub(super) fn answer(search: UserSearch) -> UserAnswer {
    let from = match search {
        UserSearch::List(from) => from,
        UserSearch::Draft(..) => POINTS.len(),
    };
    let mut rows = POINTS.iter().skip(from).map(|(ident, name, far, bearing)| {
        let bearing = Direction::new(*bearing).ok();
        Place {
            waypoint: waypoint(ident, WaypointKind::User),
            name: text(name),
            region: Text::EMPTY,
            distance: Miles::new(*far).ok(),
            bearing,
            ahead: bearing,
            listed: Listed::Nothing,
        }
    });
    let range = |ident| Some(waypoint(ident, WaypointKind::Vor));
    let radial = |degrees| Direction::new(degrees).ok();
    UserAnswer {
        search,
        ends: [POINTS[0].0, POINTS[3].0].map(text),
        rows: std::array::from_fn::<_, USER_ROWS, _>(|_| rows.next()),
        free: text("USR003"),
        is_taken: false,
        spot: Some(spot()),
        area: text("NW USA"),
        parts: Some(PlaceParts {
            from: [range("BTG"), range("OLM")],
            radials: [radial(247.3), radial(80.7)],
            distance: Miles::new(16.8).ok(),
            spot: Some(spot()),
        }),
    }
}

/// What the databases tell of one, an airport.
pub(super) fn facts(known: Facts) -> Facts {
    Facts {
        place: Place {
            name: text("PIE170 / 8"),
            distance: Miles::new(1.7).ok(),
            ..known.place
        },
        city: Text::EMPTY,
        area: Text::EMPTY,
        user: Some(UserFacts {
            is_airport: true,
            elevation_ft: Some(807.0),
            reference: Some(Reference {
                waypoint: waypoint("PIE", WaypointKind::Vor),
                bearing: Direction::new(170.3).unwrap(),
                distance: Miles::new(8.5).unwrap(),
                variation_deg: -5.0,
            }),
        }),
        ..known
    }
}

/// Behind a key of the menu of the waypoints.
fn behind(key: InfoKey) -> Bench {
    let mut bench = Bench::new();
    press(&mut bench, Touch::Home(HomeKey::WaypointInfo));
    press(&mut bench, Touch::Info(InfoTouch::Menu(key)));
    bench
}

fn user(bench: &mut Bench, touch: UserTouch) {
    press(bench, Touch::User(touch));
}

/// The keypad for a latitude and a longitude with something entered.
fn entered() -> Bench {
    let mut bench = behind(InfoKey::Create);
    user(&mut bench, UserTouch::Place);
    user(&mut bench, UserTouch::By(PlacedBy::Spot));
    user(&mut bench, UserTouch::Coordinates);
    press(&mut bench, Touch::Digit(4));
    bench
}

pub(super) fn shots() -> Shots {
    let mut listed = behind(InfoKey::User);
    user(&mut listed, UserTouch::ViewAll);
    press(&mut listed, Touch::Down);
    let shots = [("list_down", listed), ("coordinates_entered", entered())];
    let shots = shots.map(|(name, bench)| (format!("user_{name}"), bench));
    shots.into_iter().collect()
}

/// A finger on `word` works the key that does this.
fn press_on(bench: &mut Bench, word: &str, touch: UserTouch) {
    let at = ink(bench).word(word).over.centre();
    let screen = bench.unit.screen().unwrap();
    let found = super::touched(&screen, [at.x, at.y]);
    assert_eq!(found, Some(Touch::User(touch)), "{word}");
    user(bench, touch);
}

/// Fig. 7-21 and 12-16.
#[test]
fn one_stands_with_its_comment_and_the_range_from_which_it_is_told() {
    let mut bench = behind(InfoKey::User);
    assert!(ink(&bench).says("3000"), "how many there is room for");
    user(&mut bench, UserTouch::ViewAll);
    press_on(&mut bench, "PIE170 / 8", UserTouch::Row(0));
    let page = ink(&bench);
    for word in [
        "FRNKCK",
        "PIE170 / 8",
        "Edit",
        "Delete",
        "Preview",
        "Used WPTs",
        "Reference WPT",
        "PIE",
        "8.5 NM",
        "175.3\u{b0}",
        "View All",
    ] {
        assert!(page.says(word), "{word}");
    }
    press_on(&mut bench, "Delete", UserTouch::Delete);
    assert!(ink(&bench).says("FRNKCK?"));
    press_on(&mut bench, "OK", UserTouch::Accept);
    assert!(!ink(&bench).says("FRNKCK"));
}

/// Fig. 7-22 and 7-23.
#[test]
fn the_list_has_a_tab_with_the_first_and_the_last() {
    let mut bench = behind(InfoKey::User);
    press_on(&mut bench, "View All", UserTouch::ViewAll);
    let page = ink(&bench);
    assert!(page.says("User Waypoints") && page.says("USR002"));
    let signs = page.fills.iter().filter(|fill| fill.colour == ORANGE);
    let sides: Vec<_> = signs.map(|sign| [sign.over.w, sign.over.h]).collect();
    let is_square = |side: &[f32; 2]| side.iter().all(|side| (side - 10.5).abs() < 0.01);
    assert!(sides.len() == 3 && sides.iter().all(is_square), "{sides:?}");
    // The tab has no room for all of the last one.
    let on_tab = |name: &str| {
        let mut words = page.words.iter().filter(|word| word.over.right() < 156.0);
        words.any(|word| name.starts_with(&word.text) && word.text.len() > 5)
    };
    assert!(on_tab("FRNKCK") && on_tab("WWWWWWWWWW"), "{page:?}");
    assert!(page.says("SEA279 / 1") && page.says("2195 NM"));
    let mut down = bench.clone();
    press(&mut down, Touch::Down);
    assert!(ink(&down).says("WWWWWWWWWW"), "all of it in its row");
    press_on(&mut bench, "Menu", UserTouch::Menu);
    assert!(ink(&bench).says("User Waypoints Menu"));
}

/// What is drawn behind these words of the page.
fn ground_at(bench: &Bench, words: &str) -> Rgba8 {
    let page = ink(bench);
    let at = page.word(words).over.centre();
    let wide = page.fills.iter().filter(|it| it.over.w > 300.0);
    let mut under = wide.filter(|it| it.over.contains(at));
    under.next_back().unwrap().colour
}

/// Fig. 7-21, 7-24 and 7-26.
#[test]
fn the_pages_that_place_one_are_black_and_that_of_one_is_not() {
    let mut bench = behind(InfoKey::Create);
    assert_eq!(ground_at(&bench, "Create User Waypoint"), Theme::BLACK);
    user(&mut bench, UserTouch::Place);
    assert_eq!(ground_at(&bench, "Set User WPT Position"), Theme::BLACK);
    let of_one = behind(InfoKey::User);
    assert_eq!(ground_at(&of_one, "Used WPTs"), Theme::BENEATH);
}

/// Fig. 7-24 to 7-26 and 7-29.
#[test]
fn the_page_for_one_more_leads_to_a_keypad_for_each_value() {
    let mut bench = behind(InfoKey::Create);
    let page = ink(&bench);
    for word in [
        "Create User Waypoint",
        "USR003",
        "BTG247 / 17",
        "BTG",
        "247.3\u{b0} 16.8 NM",
        "Create",
    ] {
        assert!(page.says(word), "{word}");
    }
    assert_ne!(page.word("Elevation").colour, Theme::WHITE, "no airport");
    press_on(&mut bench, "Airport", UserTouch::Airport);
    let height = UserNumber::Elevation;
    press_on(&mut bench, "Elevation", UserTouch::Number(height));
    press(&mut bench, Touch::Back);
    press_on(&mut bench, "Position", UserTouch::Place);
    let distance = UserNumber::Distance;
    press_on(&mut bench, "16.8 NM", UserTouch::Number(distance));
    assert!(ink(&bench).says("016.8 NM"), "with all of its places");
    press(&mut bench, Touch::Back);
    user(&mut bench, UserTouch::By(PlacedBy::Radials));
    press_on(
        &mut bench,
        "080.7\u{b0}",
        UserTouch::Number(UserNumber::Radial(1)),
    );
    press(&mut bench, Touch::Back);
    press_on(&mut bench, "OLM", UserTouch::From(1));
}

/// Fig. 7-27 and 7-28.
#[test]
fn the_sign_that_is_entered_next_is_highlighted() {
    let mut bench = behind(InfoKey::Create);
    user(&mut bench, UserTouch::Place);
    user(&mut bench, UserTouch::By(PlacedBy::Spot));
    let page = ink(&bench);
    // The figures stand one under the other.
    assert!(page.says("N 45\u{b0}44.34'") && page.says("W122\u{b0}59.49'"));
    assert!(page.says("NW USA"));
    press_on(&mut bench, "Latitude/Longitude", UserTouch::Coordinates);
    let page = ink(&bench);
    assert!(page.says("FRMT") && page.says("D\u{b0}M.M'"));
    press_on(&mut bench, "S", UserTouch::Hemisphere);
    let black = |bench: &Bench| {
        let page = ink(bench);
        let words = page.words.iter();
        let next = words.filter(|word| word.colour == Theme::BLACK);
        next.map(|word| word.text.clone()).collect::<String>()
    };
    assert_eq!(black(&bench), "4");
    let bench = entered();
    assert_eq!(black(&bench), "5", "behind the figure that was entered");
}

#[test]
fn an_empty_list_has_no_tab() {
    let mut bench = behind(InfoKey::User);
    user(&mut bench, UserTouch::ViewAll);
    let mut told = answer(UserSearch::List(0));
    told.rows = [None; USER_ROWS];
    bench.inputs.page = Some(PageAnswer::User(told));
    bench.inputs.user_store = Some(UserStore { count: 0, ..STORE });
    bench.unit.step(&bench.inputs, 0.0);
    let page = ink(&bench);
    assert!(page.says("User Waypoints") && !page.says("FRNKCK"));
}
