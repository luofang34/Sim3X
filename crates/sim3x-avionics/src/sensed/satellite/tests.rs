use super::*;

/// The numbers from 33 on are those of the satellites that send corrections.
#[test]
fn a_satellite_with_corrections_has_a_number_that_the_page_has_room_for() {
    for (own, shown) in [
        (1, 1),
        (32, 32),
        (119, 119),
        (120, 33),
        (133, 46),
        (151, 64),
        (152, 152),
    ] {
        assert_eq!(Satellite::shown(own), shown, "{own}");
    }
}

#[test]
fn a_bar_is_as_high_as_its_signal_is_strong() {
    let bar = |signal_db_hz| {
        let satellite = Satellite {
            signal_db_hz,
            ..Satellite::default()
        };
        satellite.bar()
    };
    assert_eq!(
        [None, Some(-3.0), Some(25.0), Some(50.0), Some(60.0)].map(bar),
        [0.0, 0.0, 0.5, 1.0, 1.0]
    );
}

/// What sends corrections is heard on, and there is no more use for it.
#[test]
fn without_corrections_only_the_distances_are_left() {
    let used = |prn| Satellite {
        prn,
        reception: Reception::Used,
        is_corrected: prn == 7,
        ..Satellite::default()
    };
    assert!(used(7).gives_distance() && !used(46).gives_distance());
    let left = [7, 46].map(|prn| used(prn).without_corrections());
    assert_eq!(
        left.map(|seen| (seen.reception, seen.is_corrected)),
        [(Reception::Used, false), (Reception::Ready, false)]
    );
}
