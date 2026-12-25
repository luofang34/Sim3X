//! What this adapter gives the avionics, all the way to the pages of the display: the weather
//! of a stormy day as it is broadcast, and the failures by their names.

use sim_glass::{KnobRing, Rgba8, Theme, pt};
use sim3x_avionics::demo::Flier;
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::sensed::{AdvisoryKind, Observed, Weather};
use sim3x_avionics::suite::alerts::Sound;
use sim3x_avionics::suite::fms::{PlanCommand, PlanEdit};

use super::broadcast::{Airports, Storms, heard, heard_from};
use super::*;
use crate::data_link::DataLink;

pub(super) mod screen;

use screen::{ALL, PAGE, Page, Screen};

/// Turns of the inner ring until the storms are on the map.
const WIDER: i32 = -4;

/// An aircraft at `at` that has received `weather`.
fn with(weather: Weather, at: LatLon) -> Flier {
    let mut flier = Flier::at(0.0, 0.0, 70.0);
    flier.at = at;
    flier.weather = Some(weather);
    flier.fly(0.1);
    flier
}

/// The weather page at the product whose tab begins with `tab`.
fn on_product(tab: &str, aboard: screen::Aboard<'_>) -> Screen {
    let mut screen = Screen::on(Page::Weather, aboard);
    screen.turn(KnobRing::Inner, WIDER, aboard);
    screen.tab(tab, aboard);
    screen
}

struct Product {
    /// The first word of its tab.
    tab: &'static str,
    /// What the line of its age begins with.
    age: &'static str,
    /// The altitude it is looked at.
    altitude: Option<&'static str>,
    /// What the broadcast has of it is drawn in.
    colours: &'static [Rgba8],
    without: fn(&mut Weather),
}

const PRODUCTS: [Product; 7] = [
    Product {
        tab: "Lightning",
        age: "Lightning ",
        altitude: None,
        colours: &[Theme::YELLOW],
        without: |weather| weather.lightning = Observed::default(),
    },
    Product {
        tab: "G-AIRMET",
        age: "G-AIRMET ",
        altitude: None,
        // Turbulence, ice, low clouds and a gale on the ground.
        colours: &[
            Rgba8::rgb(248, 128, 0),
            Rgba8::rgb(40, 190, 190),
            Rgba8::rgb(236, 64, 236),
            Rgba8::rgb(222, 40, 84),
        ],
        without: |weather| weather.advisories.clear(),
    },
    Product {
        tab: "Center WX",
        age: "CWA ",
        altitude: None,
        colours: &[Rgba8::rgb(206, 124, 60)],
        without: |weather| weather.advisories.clear(),
    },
    Product {
        tab: "SIGMET",
        age: "SIGMET ",
        altitude: None,
        colours: &[Theme::YELLOW],
        without: |weather| weather.advisories.clear(),
    },
    Product {
        tab: "Pilot",
        age: "PIREP ",
        altitude: None,
        colours: &[Rgba8::rgb(120, 124, 128)],
        without: |weather| weather.pilot_reports.clear(),
    },
    Product {
        tab: "Turbulence",
        age: "Turbulence ",
        altitude: Some("8000ft"),
        // Moderate in the west, extreme in the storms.
        colours: &[
            Rgba8::rgba(255, 150, 40, 225),
            Rgba8::rgba(160, 10, 24, 225),
        ],
        without: |weather| weather.turbulence = Observed::default(),
    },
    Product {
        tab: "Icing",
        age: "Icing ",
        altitude: Some("8000ft"),
        // Moderate and severe ice, and the dots of the large drops.
        colours: &[
            Rgba8::rgba(36, 104, 164, 225),
            Rgba8::rgba(248, 74, 108, 225),
            Rgba8::rgb(230, 0, 230),
        ],
        without: |weather| weather.icing = Observed::default(),
    },
];

#[test]
fn every_product_of_the_broadcast_is_on_the_page_of_the_weather() {
    let db = Airports(World::default());
    let weather = heard(&mut DataLink::default(), &Storms, &db);
    let here = with(weather.clone(), FIELD);
    for product in PRODUCTS {
        let tab = product.tab;
        let mut poorer = weather.clone();
        (product.without)(&mut poorer);
        let without = with(poorer, FIELD);
        let mut screen = on_product(tab, (&here.suite, &db));
        if let Some(altitude) = product.altitude {
            // The arrow to the next altitude is right of the present one.
            let lowest = screen.place_of("2000ft", PAGE);
            for _ in 0..3 {
                screen.tap(pt(lowest.x + 149.5, lowest.y), (&here.suite, &db));
            }
            screen.place_of(altitude, PAGE);
        }
        let words = screen.words(PAGE);
        let told = |word: &&str| word.starts_with(product.age) && word.ends_with(" min");
        assert!(words.iter().any(told), "{tab}: {words:?}");
        let marks = |screen: &Screen| -> Vec<usize> {
            let colours = product.colours.iter();
            colours.map(|colour| screen.marks(PAGE, *colour)).collect()
        };
        let drawn = marks(&screen);
        screen.look((&without.suite, &db));
        let left = marks(&screen);
        let more = drawn.iter().zip(&left).all(|(drawn, left)| drawn > left);
        assert!(more, "{tab}: {drawn:?}, and {left:?} without");
    }
}

#[test]
fn an_event_that_closes_the_air_turns_from_yellow_to_red() {
    let db = Airports(World::default());
    let mut seen = [false; 2];
    for hour in (0..240).step_by(2) {
        let weather = heard_from(hour, 60);
        let mut others = weather.clone();
        others.advisories.clear();
        for (state, active) in [false, true].into_iter().enumerate() {
            let mut only = weather.clone();
            let kind = AdvisoryKind::FlightRestriction { active };
            only.advisories.retain(|advisory| advisory.kind == kind);
            if seen[state] || only.advisories.is_empty() {
                continue;
            }
            let [with, without] = [only, others.clone()].map(|weather| with(weather, FIELD));
            let mut screen = on_product("TFR", (&with.suite, &db));
            let marks = |screen: &Screen| {
                [Theme::YELLOW, Theme::RED].map(|colour| screen.marks(PAGE, colour))
            };
            let drawn = marks(&screen);
            screen.look((&without.suite, &db));
            let left = marks(&screen);
            assert!(drawn[state] > left[state], "{active}: {drawn:?} {left:?}");
            assert_eq!(drawn[1 - state], left[1 - state], "{active}");
            seen[state] = true;
        }
    }
    assert_eq!(seen, [true; 2]);
}

#[test]
fn the_notices_of_an_airport_are_on_its_page() {
    let db = Airports(World::default());
    let mut noticed = (0..100).step_by(10).map(|hour| heard_from(hour, 700));
    let weather = noticed.find(|weather| !weather.notams.is_empty()).unwrap();
    let notam = weather.notams[0].clone();
    let mut flier = with(weather, FIELD);
    // The page opens at the airport of the plan.
    let airport = Box::new(db.airport(&notam.ident).unwrap().point);
    flier.send(Command::Plan(PlanCommand::Edit(PlanEdit::Insert(
        0, airport,
    ))));
    let aboard: screen::Aboard<'_> = (&flier.suite, &db);
    let mut screen = Screen::on(Page::Waypoint, aboard);
    screen.tab("NOTAM", aboard);
    let words = screen.words(PAGE).join(" ");
    assert!(words.contains(&notam.text), "{} in {words}", notam.text);
}

/// The aeroplane aloft at `at`, in a country with ground stations about the airport.
fn aloft(at: LatLon) -> Flown {
    let mut flown = Flown::at(at, 70.0);
    flown.weather = true;
    flown.world = World::country();
    // The stations are looked up every half minute.
    flown.fly(31.0);
    flown
}

#[test]
fn a_failure_of_the_receiver_is_on_the_page_of_the_traffic() {
    let mut flown = aloft(FIELD);
    let mut screen = Screen::on(Page::Traffic, (&flown.deck.suite, &flown.world));
    let calls = |flown: &Flown| {
        let sounds = flown.deck.suite.alerts.sounds.iter();
        sounds.filter(|(_, of)| *of == Sound::TrafficLost).count()
    };
    for (before, (name, state)) in [
        ("traffic-receiver", "FAIL"),
        ("traffic-standby", "STBY"),
        ("traffic-unavailable", "UNAVL"),
    ]
    .into_iter()
    .enumerate()
    {
        assert!(screen.words(PAGE).contains(&"OPER"), "before {name}");
        assert!(flown.deck.failures.switch(name, true), "{name}");
        flown.fly(1.0);
        screen.look((&flown.deck.suite, &flown.world));
        let words = screen.words(PAGE);
        assert!(
            words.contains(&state) && !words.contains(&"OPER"),
            "{name}: {words:?}"
        );
        assert_eq!(calls(&flown), before + 1, "{name}");
        assert!(flown.deck.failures.switch(name, false), "{name}");
        flown.fly(1.0);
        screen.look((&flown.deck.suite, &flown.world));
    }
}

#[test]
fn a_failure_of_the_transponder_is_on_the_display() {
    let mut flown = aloft(FIELD);
    let mut screen = Screen::on(Page::Map, (&flown.deck.suite, &flown.world));
    for (name, message) in [
        ("transponder", "XPDR FAULT"),
        ("transponder-configuration", "XPDR CONFIG ERROR"),
    ] {
        for (fails, times) in [(true, 1), (false, 0)] {
            assert!(flown.deck.failures.switch(name, fails), "{name}");
            flown.fly(1.0);
            screen.look((&flown.deck.suite, &flown.world));
            let words = screen.words(ALL);
            let told = words.iter().filter(|word| **word == message).count();
            assert_eq!(told, times, "{name} {fails}: {words:?}");
        }
    }
}

#[test]
fn the_signs_of_the_service_are_dark_below_the_horizon_of_every_station() {
    // A sign of what is received stands on green while all of it is.
    let green = |at: LatLon| {
        let flown = aloft(at);
        let aboard = (&flown.deck.suite, &flown.world as &dyn NavDb);
        let screen = Screen::on(Page::Traffic, aboard);
        assert!(screen.words(PAGE).contains(&"OPER"));
        screen.marks(PAGE, Rgba8::rgb(58, 132, 58))
    };
    assert_eq!([FIELD, FIELD.moved(180.0, 250.0)].map(green), [2, 0]);
}
