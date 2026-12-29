//! Where one of them lies, as the crew tells it (sec. 7.8.1 to 7.8.3).

use super::*;

// Fig. 7-26 and 7-29.
#[test]
fn the_waypoints_from_which_it_is_told_come_from_the_keyboard() {
    let mut bench = Bench::placing(PlacedBy::Radials);
    let place = told_place(&bench);
    assert_eq!(place.by, PlacedBy::Radials);
    let Some(UserSearch::Draft(_, draft)) = bench.unit.asks_user() else {
        panic!("{:?}", bench.unit.asks_user());
    };
    // The same place, told in another way.
    assert_eq!(draft.before, Some(spot([41.0, -74.0])));
    for touch in [
        UserTouch::Number(UserNumber::Distance),
        UserTouch::Coordinates,
    ] {
        assert_eq!(bench.user(touch), NOT_THERE);
    }
    bench.user(UserTouch::From(1)).unwrap();
    let mut other = place_of_range("OLM");
    other.name = text("OLYMPIA");
    bench.look_up("OLM", &[other], None);
    bench.touch(Touch::Enter).unwrap();
    let from = told_place(&bench).from;
    assert_eq!(
        from.map(|from| from.unwrap().as_str().to_owned()),
        ["BTG", "OLM"]
    );
    bench
        .user(UserTouch::Number(UserNumber::Radial(1)))
        .unwrap();
    bench.digits(&[3, 6, 1]);
    assert!(
        bench.touch(Touch::Enter).is_err(),
        "there is no such radial"
    );
    for _ in 0..4 {
        bench.touch(Touch::Erase).ok();
    }
    bench.digits(&[1, 2, 0]);
    bench.touch(Touch::Enter).unwrap();
    let radial = told_place(&bench).radials[1].unwrap();
    assert_eq!(radial.direction, Direction::new(120.0).unwrap());
}

fn place_of_range(ident: &str) -> Place {
    Place {
        waypoint: range(ident),
        ..place(ident, "")
    }
}

// Fig. 7-28.
#[test]
fn a_latitude_and_a_longitude_are_entered_sign_by_sign() {
    let mut bench = Bench::placing(PlacedBy::Spot);
    bench.tell_of_user(|answer| {
        answer.parts = Some(PlaceParts {
            spot: Some(spot([45.739, -122.991_5])),
            ..PlaceParts::NONE
        });
    });
    bench.user(UserTouch::Coordinates).unwrap();
    bench.told_of_user();
    assert_eq!(coordinates(&bench), ["N45\u{b0}44.34'", "W122\u{b0}59.49'"]);
    let entry = |bench: &Bench| match view(bench) {
        UserView::Coordinates(entry, format) => (entry, format),
        view => panic!("{view:?}"),
    };
    assert_eq!(entry(&bench).0.cursor(), None);
    assert_eq!(entry(&bench).0.hemisphere(), 'S');
    assert_eq!(bench.view().left.key, Some(LeftKey::Format));

    // After the letter the first figure is next.
    bench.user(UserTouch::Hemisphere).unwrap();
    assert_eq!(entry(&bench).0.cursor(), Some([0, 1]));
    bench.digits(&[1, 2, 3, 4, 5, 6]);
    assert_eq!(coordinates(&bench)[0], "S12\u{b0}34.56'");
    assert_eq!(entry(&bench).0.cursor(), Some([1, 0]));
    bench.digits(&[0, 7]);
    assert_eq!(coordinates(&bench)[1], "W072\u{b0}59.49'");
    bench.user(UserTouch::Cursor { is_right: false }).unwrap();
    assert_eq!(entry(&bench).0.cursor(), Some([0, 0]));

    for (format, written) in [
        (PositionFormat::Seconds, "S12\u{b0}34'34\""),
        (PositionFormat::Degrees, "S12.5761\u{b0}"),
        (PositionFormat::Minutes, "S12\u{b0}34.57'"),
    ] {
        bench.user(UserTouch::Format).unwrap();
        assert_eq!(entry(&bench).1, format);
        assert_eq!(coordinates(&bench)[0], written, "{format:?}");
    }
    bench.touch(Touch::Enter).unwrap();
    let place = told_place(&bench).position.unwrap();
    assert_eq!(place[0].to_string(), "S12\u{b0}34.57'");

    // There is no such latitude.
    bench.told_of_user();
    bench.user(UserTouch::Coordinates).unwrap();
    bench.digits(&[9, 9]);
    assert!(bench.touch(Touch::Enter).is_err());
}

#[test]
fn a_distance_is_entered_in_the_unit_that_the_crew_has_chosen() {
    let mut memory = memory();
    memory.settings.units.distance = DistanceUnit::Kilometres;
    let mut bench = Bench::of(memory, setup());
    bench.touch(Touch::Home(HomeKey::WaypointInfo)).unwrap();
    bench
        .touch(Touch::Info(InfoTouch::Menu(InfoKey::Create)))
        .unwrap();
    bench.told_of_user();
    bench.user(UserTouch::Place).unwrap();
    bench.told_of_user();
    bench.user(UserTouch::Number(UserNumber::Distance)).unwrap();
    let UserView::Number(_, entry) = view(&bench) else {
        panic!("{:?}", view(&bench));
    };
    assert!((entry.value().unwrap() - 16.8 * 1.852).abs() < 0.05);
    bench.digits(&[5, 0]);
    bench.touch(Touch::Enter).unwrap();
    let far = told_place(&bench).distance.unwrap().get();
    assert!((far - 50.0 / 1.852).abs() < 1e-9);
}
