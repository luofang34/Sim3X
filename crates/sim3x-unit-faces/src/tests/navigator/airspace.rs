//! The pages with airspaces (190-01004-03 Rev. P, sec. 12.8).

use sim_glass::Theme;
use sim3x_lines::ComChannel;
use sim3x_navigator::{
    AIRSPACE_SERVICES, AIRSPACES, AirspaceFacts, AirspaceSector, AirspaceStatus, Airspaces,
    Frequency, HomeKey, InfoTouch, InfoView, NearAirspace, NearestKey, NearestTouch, NearestView,
    PageView, Service, SubKey, SystemKey, Text, Touch,
};

use super::bench::Bench;
use super::info::says_all;
use super::planning::press;
use super::{ink, touched};

fn text<const N: usize>(words: &str) -> Text<N> {
    Text::new(words).unwrap()
}

/// What the databases of the bench tell while a page with airspaces is shown.
pub(super) fn airspaces(page: &PageView, asked: Option<AirspaceSector>) -> Option<Airspaces> {
    let is_theirs = matches!(page, PageView::Nearest(NearestView::Airspaces(_)));
    (is_theirs || asked.is_some()).then(|| told(asked))
}

fn told(asked: Option<AirspaceSector>) -> Airspaces {
    let space = |name, sign, limits_ft, status, entry_s| NearAirspace {
        sector: AirspaceSector {
            name: text(name),
            sign: text(sign),
            switch: None,
            limits_ft,
        },
        status,
        entry_s,
    };
    let round = [0.0, 2_500.0];
    let all = [
        space("NORTH PERRY", "CL D", round, AirspaceStatus::Inside, None),
        space(
            "OPA LOCKA",
            "CL D",
            round,
            AirspaceStatus::Ahead,
            Some(123.4),
        ),
        space(
            "MIAMI",
            "CL B",
            [1_500.0, 7_000.0],
            AirspaceStatus::AheadAndNear,
            Some(41.0),
        ),
        space(
            "LAKE PLACID NORTH LOW",
            "MOA",
            [7_000.0, 17_999.0],
            AirspaceStatus::Near,
            None,
        ),
    ];
    let mut near = [None; AIRSPACES];
    for (place, space) in near.iter_mut().zip(all) {
        *place = Some(space);
    }
    let of = |sector: AirspaceSector| all.into_iter().find(|space| space.sector == sector);
    let mut services = [None; AIRSPACE_SERVICES];
    services[0] = Some(Service {
        name: text("Tower"),
        frequency: Frequency::Com(ComChannel::new(132_100).unwrap()),
        is_common: false,
        details: None,
    });
    Airspaces {
        has_database: true,
        near,
        asked: asked.map(|sector| AirspaceFacts {
            sector,
            contact: text("OPA LOCKA TWR"),
            standing: of(sector).map(|space| (space.status, space.entry_s)),
            services,
        }),
    }
}

fn listed() -> Bench {
    let mut bench = Bench::new();
    press(&mut bench, Touch::Home(HomeKey::Nearest));
    let list = NearestTouch::Menu(NearestKey::Airspace);
    press(&mut bench, Touch::Nearest(list));
    bench
}

/// What is touched on the word.
fn at(bench: &Bench, word: &str) -> Option<Touch> {
    let at = ink(bench).word(word).over.centre();
    touched(&bench.unit.screen().unwrap(), [at.x, at.y])
}

const fn nth(nth: usize) -> Option<Touch> {
    Some(Touch::Nearest(NearestTouch::Airspace(nth)))
}

// Fig. 12-18.
#[test]
fn a_row_has_the_name_the_class_in_a_ring_and_how_it_stands() {
    let mut bench = listed();
    let page = ink(&bench);
    says_all(
        &page,
        &[
            "Nearest Airspace",
            "Status",
            "NORTH PERRY",
            "Inside of",
            "airspace",
            "OPA LOCKA",
            "02:03",
            "MIAMI",
            "CL B",
            "< 2 NM",
        ],
    );
    let classes = page.words.iter().filter(|word| word.text == "CL D");
    assert_eq!(classes.count(), 2);
    assert_eq!(page.word("CL B").colour, Theme::CYAN);
    assert_eq!(at(&bench, "NORTH PERRY"), nth(0));
    assert_eq!(at(&bench, "CL B"), nth(2));
    assert_eq!(at(&bench, "02:03"), None);
    press(&mut bench, Touch::Down);
    says_all(&ink(&bench), &["LAKE PLACID NORTH LOW", "MOA", "Within"]);
}

#[test]
fn an_empty_list_has_words_that_say_why() {
    let mut bench = listed();
    let told = bench.inputs.airspaces.as_mut().unwrap();
    (told.near, told.has_database) = ([None; AIRSPACES], false);
    bench.unit.step(&bench.inputs, 0.25);
    assert!(ink(&bench).says("No airspace database"));
}

// Fig. 12-19.
#[test]
fn the_page_of_one_has_its_limits_and_two_keys() {
    let mut bench = listed();
    press(&mut bench, Touch::Nearest(NearestTouch::Airspace(1)));
    let page = ink(&bench);
    says_all(
        &page,
        &[
            "Airspace Info",
            "OPA LOCKA",
            "CL D",
            "Status",
            "02:03",
            "Ahead",
            "OPA LOCKA TWR",
            "MAX ALT:",
            "2500 FT",
            "MIN ALT:",
            "Surface",
            "Frequencies",
            "Preview",
        ],
    );
    let frequencies = Touch::Info(InfoTouch::Frequencies);
    assert_eq!(at(&bench, "Frequencies"), Some(frequencies));
    assert_eq!(at(&bench, "OPA LOCKA"), None);
    press(&mut bench, frequencies);
    assert!(matches!(
        bench.page(),
        PageView::Info(InfoView::Services(_))
    ));
    says_all(&ink(&bench), &["OPA LOCKA Frequencies", "Tower"]);
}

#[test]
fn a_floor_over_the_ground_is_written_as_a_height() {
    let mut bench = listed();
    press(&mut bench, Touch::Nearest(NearestTouch::Airspace(2)));
    let page = ink(&bench);
    says_all(&page, &["MIAMI", "7000 FT", "1500 FT", "Ahead", "< 2 NM"]);
    assert!(!page.says("Surface"));
}

// Fig. 15-37.
#[test]
fn the_kinds_of_alerts_stand_in_two_rows_of_three_over_the_buffer() {
    let mut bench = Bench::new();
    for touch in [
        Touch::Home(HomeKey::System),
        Touch::System(SystemKey::Alerts),
        Touch::Sub(SubKey::AirspaceOptions),
    ] {
        press(&mut bench, touch);
    }
    let page = ink(&bench);
    assert!(page.says("System - Airspace Alerts"));
    let at = |word: &str| page.word(word).over.centre();
    let rows = [
        ["Class B /", "Class C /", "Class D"],
        ["Restricted", "MOA", "Other"],
    ];
    let [upper, lower] = rows.map(|row| row.map(at));
    for ((above, below), next) in upper.iter().zip(&lower).zip(&upper[1..]) {
        assert!((above.x - below.x).abs() < 1.0 && above.y < below.y);
        assert!(above.x < next.x);
    }
    for (kind, name) in [
        ("Class B /", "TMA"),
        ("Class C /", "TCA"),
        ("MOA", "(Military)"),
    ] {
        assert!(at(kind).y < at(name).y && (at(kind).x - at(name).x).abs() < 1.0);
    }
    let buffer = at("Altitude Buffer");
    assert!((buffer.x - at("MOA").x).abs() < 1.0 && buffer.y > at("(Military)").y);
    assert_eq!(page.word("200 FT").colour, Theme::CYAN);
}
