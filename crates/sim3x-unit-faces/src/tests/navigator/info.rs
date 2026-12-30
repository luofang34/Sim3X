//! The pages with what is known of a waypoint (190-01004-03 Rev. P, sec. 7).

use sim_glass::{Rect, Theme};
use sim3x_lines::{ComChannel, Direction, Latitude, Longitude, Miles, NavChannel};
use sim3x_navigator::{
    AirportFacts, AirportKey, Facts, Frequency, HomeKey, InfoKey, InfoTouch, InfoView, Lights,
    Listed, Place, RUNWAYS, RunwayFacts, SERVICES, Service, Text, Touch, Traffic, VRPS, VrpEntry,
    Waypoint, WaypointKind,
};

use super::super::ink::Ink;
use super::bench::Bench;
use super::planning::press;
use super::route::waypoint;
use super::user;
use super::{Shots, ink, touched};

fn text<const N: usize>(words: &str) -> Text<N> {
    Text::new(words).unwrap()
}

/// What the databases of the bench tell of `asked`.
pub(super) fn facts(asked: Waypoint) -> Facts {
    let is = |kind| asked.kind == kind;
    let known = Facts {
        place: Place {
            waypoint: asked,
            name: text("Some Place"),
            region: text("Idaho"),
            distance: Miles::new(9.1).ok(),
            bearing: Direction::new(50.0).ok(),
            ahead: Direction::new(310.0).ok(),
            listed: Listed::Nothing,
        },
        what: Text::EMPTY,
        city: text("Twin Falls, ID"),
        area: text("NW USA"),
        variation_deg: 1.0,
        class: Text::EMPTY,
        khz: None,
        nearest: None,
        airport: None,
        user: None,
    };
    let near = |ident, kind| {
        let mut waypoint = waypoint(ident, kind);
        waypoint.latitude = Latitude::new(27.9).unwrap();
        waypoint.longitude = Longitude::new(-82.7).unwrap();
        Some(Place {
            waypoint,
            distance: Miles::new(0.2).ok(),
            bearing: Direction::new(315.0).ok(),
            ..known.place
        })
    };
    if is(WaypointKind::User) {
        return user::facts(known);
    }
    let nearest = match asked.kind {
        WaypointKind::Airport => None,
        WaypointKind::Intersection => near("LAL", WaypointKind::Vor),
        _ => near("KTPA", WaypointKind::Airport),
    };
    let city = if is(WaypointKind::Intersection) || is(WaypointKind::Visual) {
        Text::EMPTY
    } else {
        known.city
    };
    let [what, class, khz] = match asked.kind {
        WaypointKind::Airport => ["Public", "", ""],
        WaypointKind::Vor => ["VORTAC", "High Altitude", "116400"],
        WaypointKind::Ndb => ["", "Compass Locator", "388"],
        _ => [""; 3],
    };
    Facts {
        what: text(what),
        class: text(class),
        khz: khz.parse().ok(),
        city,
        nearest,
        airport: is(WaypointKind::Airport).then(airport),
        ..known
    }
}

fn com(khz: u32) -> Frequency {
    Frequency::Com(ComChannel::new(khz).unwrap())
}

fn airport() -> AirportFacts {
    let runway = |ends: [&str; 2], traffic: [Traffic; 2], lights| {
        Some(RunwayFacts {
            ends: ends.map(text),
            size_ft: [8_703.0, 150.0],
            surface: text("Hard"),
            traffic: traffic.map(Some),
            lights,
        })
    };
    let lit = Lights::Piloted(com(118_200));
    let mut runways = [None; RUNWAYS];
    runways[0] = runway(["08", "26"], [Traffic::Left; 2], lit);
    runways[1] = runway(["12", "30"], [Traffic::Left, Traffic::Right], Lights::None);
    let service = |name, frequency, details: Option<&str>| {
        Some(Service {
            name: text(name),
            frequency,
            is_common: name == "Tower",
            details: details.map(text),
        })
    };
    let mut services = [None; SERVICES];
    services[0] = service("Tower", com(118_200), None);
    services[1] = service("Unicom", com(122_950), None);
    services[2] = service("Departure", com(126_700), Some("MON-SUN: 06:00-21:00"));
    let localizer = NavChannel::new(108_500).unwrap();
    services[3] = service("ILS 26", Frequency::Nav(localizer), None);
    let mut vrps = [None; VRPS];
    vrps[0] = Some(VrpEntry {
        waypoint: Waypoint {
            kind: WaypointKind::Visual,
            ident: text("PZTES"),
            latitude: Latitude::new(45.5).unwrap(),
            longitude: Longitude::new(12.3).unwrap(),
        },
        name: text("Tessera Ad"),
    });
    vrps[1] = Some(VrpEntry {
        waypoint: Waypoint {
            kind: WaypointKind::Visual,
            ident: text("PZN2"),
            latitude: Latitude::new(45.6).unwrap(),
            longitude: Longitude::new(12.4).unwrap(),
        },
        name: text("N2 Valecenter"),
    });
    let mut notams = [None; sim3x_navigator::NOTAMS];
    notams[0] = Some(text("RWY 12/30 CLSD FOR PAINTING 1400-1800Z"));
    notams[1] = Some(text("TWY A LGT OUT OF SERVICE BTN A1 AND A3"));
    AirportFacts {
        elevation_ft: Some(4_154.0),
        fuel: Some(text("Avgas/Jet")),
        ahead_min: Some(-420),
        runways,
        services,
        vrps,
        weather: sim3x_navigator::AirportWeather {
            metar: Some(text("KPIE 121653Z 27008KT 10SM FEW050 24/14 A3002")),
            forecast: Some(text("TAF KPIE 121720Z 1218/1318 28010KT P6SM SCT060")),
        },
        notams,
    }
}

/// The bench with the page of a waypoint of that `kind`, which the finger has looked up.
fn informed(kind: WaypointKind) -> Bench {
    let mut bench = Bench::new();
    press(&mut bench, Touch::Home(HomeKey::WaypointInfo));
    press(
        &mut bench,
        Touch::Info(InfoTouch::Menu(InfoKey::Kind(kind))),
    );
    press(&mut bench, Touch::Info(InfoTouch::Waypoint));
    for sign in ['K', 'P', 'I', 'E'] {
        press(&mut bench, Touch::Sign(sign));
    }
    press(&mut bench, Touch::Enter);
    bench
}

/// What the walk over the pages does not come to.
pub(super) fn shots() -> Shots {
    let airport = informed(WaypointKind::Airport);
    let mut vrps = informed(WaypointKind::Airport);
    press_airport(&mut vrps, AirportKey::Vrps);
    let mut weather = informed(WaypointKind::Airport);
    press_airport(&mut weather, AirportKey::Weather);
    let mut notices = informed(WaypointKind::Airport);
    press_airport(&mut notices, AirportKey::Notices);
    let mut lit = informed(WaypointKind::Airport);
    press_airport(&mut lit, AirportKey::Runways);
    press(&mut lit, Touch::Info(InfoTouch::Runway));
    press(&mut lit, Touch::Info(InfoTouch::Choose(1)));
    let mut unknown = informed(WaypointKind::Vor);
    unknown.inputs.satellites.report = None;
    unknown.knows_places = false;
    unknown.wait(0.25);
    let kinds = [
        ("int", WaypointKind::Intersection),
        ("vrp", WaypointKind::Visual),
        ("ndb", WaypointKind::Ndb),
    ];
    let shown = kinds.map(|(name, kind)| (name, informed(kind)));
    [
        ("airport_keys", airport),
        ("nearest_vrps", vrps),
        ("weather", weather),
        ("notices", notices),
        ("runway_without_lights", lit),
        ("unknown", unknown),
    ]
    .into_iter()
    .chain(shown)
    .map(|(name, bench)| (format!("info_{name}"), bench))
    .collect()
}

fn press_airport(bench: &mut Bench, key: AirportKey) {
    press_word(bench, key.as_str(), InfoTouch::Airport(key));
}

/// Touches the word and sees that it is the key for `touch`.
fn press_word(bench: &mut Bench, word: &str, touch: InfoTouch) {
    let at = ink(bench).word(word).over.centre();
    let screen = bench.unit.screen().unwrap();
    let touch = Touch::Info(touch);
    assert_eq!(touched(&screen, [at.x, at.y]), Some(touch), "{word}");
    press(bench, touch);
}

/// Every one of `words` stands there, and none of them over another.
pub(super) fn says_all(ink: &Ink, words: &[&str]) {
    let places: Vec<Rect> = words.iter().map(|word| ink.word(word).over).collect();
    for (nth, place) in places.iter().enumerate() {
        for (other, beside) in places.iter().enumerate().skip(nth + 1) {
            let apart = place.right() <= beside.x
                || beside.right() <= place.x
                || place.bottom() <= beside.y
                || beside.bottom() <= place.y;
            assert!(apart, "{} and {}", words[nth], words[other]);
        }
    }
}

// Fig. 7-18.
#[test]
fn a_range_has_its_figures_in_two_columns() {
    let mut bench = informed(WaypointKind::Vor);
    let page = ink(&bench);
    says_all(
        &page,
        &[
            "KPIE",
            "VORTAC",
            "Twin Falls, ID",
            "NW USA",
            "VOR Class: High Altitude",
            "Station Declination: 1\u{b0}E",
            "9.1 NM",
            "035\u{b0}",
            "N45\u{b0}00.00'",
            "W122\u{b0}00.00'",
            "Nearest Airport",
            "KTPA",
            "0.2 NM",
            // Where the compass has its north one degree from the true one.
            "314\u{b0}",
        ],
    );
    assert_eq!(page.word("KPIE").colour, Theme::CYAN);
    press_word(&mut bench, "116.40", InfoTouch::Frequency);
    assert_eq!(ink(&bench).word("110.30").colour, Theme::GREEN);
}

// Fig. 7-20.
#[test]
fn the_frequency_of_a_beacon_is_no_key() {
    let bench = informed(WaypointKind::Ndb);
    let page = ink(&bench);
    says_all(&page, &["KPIE", "Compass Locator", "388.0", "Frequency"]);
    let at = page.word("388.0").over.centre();
    assert_eq!(touched(&bench.unit.screen().unwrap(), [at.x, at.y]), None);
    assert!(!page.says("Station Declination: 1\u{b0}E"));
}

// Fig. 7-17 and 12-12.
#[test]
fn a_point_without_a_frequency_has_only_the_way_to_it() {
    for (kind, title) in [
        (WaypointKind::Intersection, "Nearest VOR:"),
        (WaypointKind::Visual, "Nearest APT:"),
    ] {
        let page = ink(&informed(kind));
        says_all(&page, &["KPIE", "NW USA", "9.1 NM", title, "Preview"]);
        assert!(!page.says("Frequency"), "{kind:?}");
    }
}

// Fig. 7-4 and 7-5.
#[test]
fn an_airport_has_keys_and_behind_the_first_its_figures() {
    let mut bench = informed(WaypointKind::Airport);
    let keys = AirportKey::ALL.map(AirportKey::as_str);
    let page = ink(&bench);
    says_all(&page, &keys);
    says_all(&page, &["KPIE", "Public", "9.1 NM"]);
    press_airport(&mut bench, AirportKey::Info);
    says_all(
        &ink(&bench),
        &[
            "KPIE Information",
            "KPIE",
            "Public",
            "Some Place",
            "Twin Falls, ID",
            "NW USA",
            "4154 FT",
            "Avgas/Jet",
            "UTC -7",
            "N45\u{b0}00.00'",
        ],
    );
}

// Fig. 7-9, 7-10 and 7-15.
#[test]
fn a_runway_has_its_figures_and_the_key_for_its_lights() {
    let mut bench = informed(WaypointKind::Airport);
    press_airport(&mut bench, AirportKey::Runways);
    let page = ink(&bench);
    let words = [
        "KPIE Runways",
        "8703 FT x 150 FT",
        "Hard Surface",
        "Left Traffic",
        "PCL",
    ];
    says_all(&page, &words);
    press_word(&mut bench, "118.20", InfoTouch::Lights);
    press_word(&mut bench, "08/26", InfoTouch::Runway);
    assert!(ink(&bench).says("Select Runway"));
    press_word(&mut bench, "12/30", InfoTouch::Choose(1));
    let page = ink(&bench);
    says_all(&page, &["12 Left, 30 Right", "Lighting", "No Lights"]);
    assert!(!page.says("PCL"));
}

/// Sec. 7.2.5, fig. 7-11 and 7-12.
#[test]
fn the_sign_for_the_common_frequency_stands_on_its_key() {
    let mut bench = informed(WaypointKind::Airport);
    press_airport(&mut bench, AirportKey::Services);
    let page = ink(&bench);
    says_all(&page, &["Tower", "Unicom", "Departure", "C", "122.95"]);
    let sign = page.word("C").over.centre();
    let screen = bench.unit.screen().unwrap();
    let service = Touch::Info(InfoTouch::Service(0));
    assert_eq!(touched(&screen, [sign.x, sign.y]), Some(service));
    press_word(&mut bench, "Departure", InfoTouch::More(2));
    says_all(&ink(&bench), &["Departure", "MON-SUN: 06:00-21:00"]);
    press_word(&mut bench, "126.70", InfoTouch::Detailed);
}

#[test]
fn until_a_waypoint_is_chosen_the_page_asks_for_one() {
    let mut bench = Bench::new();
    press(&mut bench, Touch::Home(HomeKey::WaypointInfo));
    let kinds = InfoKey::ALL.map(InfoKey::as_str);
    let one_line = kinds.iter().filter(|words| !words.contains(' '));
    says_all(&ink(&bench), &one_line.copied().collect::<Vec<_>>());
    let ndb = InfoKey::Kind(WaypointKind::Ndb);
    press_word(&mut bench, "NDB", InfoTouch::Menu(ndb));
    let page = ink(&bench);
    says_all(&page, &["____ NM", "___\u{b0}"]);
    assert!(!page.says("Preview"));
    press_word(&mut bench, InfoView::EMPTY, InfoTouch::Waypoint);
}

// Fig. 7-7: in the corner of each key, over the name, stands what it is.
#[test]
fn the_procedures_of_an_airport_say_what_they_are() {
    let mut bench = informed(WaypointKind::Airport);
    press_airport(&mut bench, AirportKey::Procedures);
    let page = ink(&bench);
    for word in [
        "KPIE Procedures",
        "ILS 26",
        "RNAV 08",
        "SNAKO1",
        "Departure",
    ] {
        assert!(page.says(word), "{word}");
    }
    let kinds = page.words.iter().filter(|word| word.text == "Approach");
    assert_eq!(kinds.count(), 2);
    let (kind, name) = (page.word("Departure").over, page.word("SNAKO1").over);
    assert!(kind.y < name.y && kind.h < name.h);
    assert!(kind.right() < name.x, "{kind:?} {name:?}");
}

// Sec. 7.2.9, fig. 7-16.
#[test]
fn nearest_vrps_show_title_ident_name_and_touch_target() {
    let mut bench = informed(WaypointKind::Airport);
    press_airport(&mut bench, AirportKey::Vrps);
    let page = ink(&bench);
    says_all(
        &page,
        &[
            "KPIE - Nearest VRPs",
            "PZTES",
            "Tessera Ad",
            "PZN2",
            "N2 Valecenter",
        ],
    );
    let at = page.word("PZN2").over.centre();
    let screen = bench.unit.screen().unwrap();
    assert_eq!(
        touched(&screen, [at.x, at.y]),
        Some(Touch::Info(InfoTouch::Vrp(1)))
    );
}

#[test]
fn airport_weather_and_notams_pages_display_reports() {
    let mut bench = informed(WaypointKind::Airport);
    press_airport(&mut bench, AirportKey::Weather);
    let page = ink(&bench);
    says_all(&page, &["KPIE Weather", "METAR", "TAF"]);
    assert!(page.words.iter().any(|w| w.text.contains("27008KT")));
    assert!(page.words.iter().any(|w| w.text.contains("TAF KPIE")));
    let mut bench = informed(WaypointKind::Airport);
    press_airport(&mut bench, AirportKey::Notices);
    let page = ink(&bench);
    says_all(&page, &["KPIE NOTAMs"]);
    assert!(page.words.iter().any(|w| w.text.contains("RWY 12/30 CLSD")));
}
