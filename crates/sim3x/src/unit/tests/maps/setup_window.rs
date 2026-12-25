//! The window the map is set up in, and the options its menu offers.

use sim_glass::{MapContent, MapProjection, Point, Theme, pt};

use super::super::album::show_page;
use super::super::choosing::opens_list;
use super::super::crew::Crew;
use super::super::drawn::projection;
use super::super::ink::Ink;
use super::setting_up::beneath;
use crate::unit::Key;
use crate::unit::act::{Act, Entry, ListId, MapAct, NumberFor, Page, Popup, Setup, Tabs};
use sim3x_avionics::suite::settings::MapType;

/// Opens the setup from the menu of the map's page.
fn setup() -> Crew {
    let mut crew = Crew::aboard();
    show_page(&mut crew, Page::Map);
    crew.key(Key::Menu);
    crew.tap(&Act::Instead(Popup::Setup(Setup::Map)));
    crew
}

/// The strip of the map at the head of the window.
fn strip(crew: &Crew) -> MapProjection {
    let maps = crew.frame().sheets.iter().flat_map(|sheet| &sheet.maps);
    let mut views = maps.filter(|map| map.id == "page");
    match &views.next().expect("a map in the window").content {
        MapContent::TopDown(view) => view.projection,
        other => panic!("{other:?}"),
    }
}

/// The tabs in sight, from the left.
fn in_sight(crew: &Crew) -> Vec<usize> {
    let tabs = crew.unit.hits.iter().filter(|hit| hit.rect.w > 100.0);
    let tabs = tabs.filter_map(|hit| match hit.action {
        Act::Tab(Tabs::MapSetup, index) => Some(index),
        _ => None,
    });
    tabs.collect()
}

fn word(crew: &Crew, text: &str) -> Point {
    let ink = Ink::of(crew.frame());
    let mut words = ink.words.iter().filter(|word| word.text == text);
    words.next().unwrap_or_else(|| panic!("no {text}")).at
}

#[test]
fn the_ring_of_the_glide_cannot_be_chosen_without_a_temperature() {
    let mut crew = setup();
    crew.turn_to_tab(1);
    let offered = |crew: &Crew| crew.offers(|act| opens_list(act, "Glide Range Ring"));
    crew.reach(|act| opens_list(act, "Glide Range Ring"));
    assert!(offered(&crew));
    crew.flier.suite.sensed.air.as_mut().unwrap().oat_c = None;
    crew.look();
    assert!(!offered(&crew));
    assert_eq!(crew.lettered("Glide Range Ring"), 1, "its name stays");
}

#[test]
fn the_setup_shows_the_map_as_it_is_being_set_up() {
    let mut crew = setup();
    let map = strip(&crew);
    assert!(map.rect.h > 100.0 && map.rect.bottom() < word(&crew, "General").y);
    // The ground the host draws beneath shows through the window.
    let ink = Ink::of(crew.frame());
    let covers = |at: Point| {
        let fills = ink.fills.iter();
        fills
            .filter(|fill| fill.colour == Theme::WINDOW && fill.over.contains(at))
            .count()
    };
    assert_eq!(covers(map.rect.centre()), 0);
    assert!(covers(pt(map.rect.centre().x, map.rect.bottom() + 150.0)) > 0);

    assert!(beneath(&crew).topography);
    crew.turn_to_tab(1);
    crew.set("Topo Shading", "Off");
    assert!(!beneath(&crew).topography);

    let before = crew.unit.state.map.scale_nm();
    crew.tap(&Act::Map(MapAct::Zoom(1)));
    assert!(crew.unit.state.map.scale_nm() < before);
    assert!(strip(&crew).metres_per_pixel() < map.metres_per_pixel());
    let [scale, set] = [
        strip(&crew).metres_per_pixel(),
        crew.unit.state.map.scale_nm(),
    ];
    crew.key(Key::Back);
    assert_eq!(crew.top(), None);
    assert_eq!(crew.unit.state.map.scale_nm(), set);
    // The page has the same scale as the strip had.
    assert!((projection(&crew).metres_per_pixel() / scale - 1.0).abs() < 0.02);
}

#[test]
fn the_setup_has_a_map_whatever_the_screen_shows() {
    let mut crew = Crew::aboard();
    for page in [Page::Weather, Page::Terrain, Page::Traffic, Page::Info] {
        show_page(&mut crew, page);
        crew.open(Popup::Setup(Setup::Map));
        crew.pass(0.5);
        assert!(beneath(&crew).topography, "{page:?}");
        crew.key(Key::Back);
    }
    crew.unit.state.toggle_split();
    crew.open(Popup::Setup(Setup::Map));
    crew.pass(0.5);
    let ink = Ink::of(crew.frame());
    assert!(
        ink.words_in(strip(&crew).rect)
            .any(|word| word.text == "KHAL")
    );
}

#[test]
fn three_tabs_are_in_sight_and_a_finger_draws_the_others_along() {
    let mut crew = setup();
    let last = 8;
    let arrows = |crew: &Crew| {
        // An arrow is touched where it stands and lit where there are more tabs.
        let tabs = crew.unit.hits.iter().filter(|hit| hit.rect.w < 30.0);
        let tabs = tabs.filter_map(|hit| match hit.action {
            Act::Tab(Tabs::MapSetup, index) => Some(index),
            _ => None,
        });
        tabs.collect::<Vec<_>>()
    };
    assert_eq!((in_sight(&crew), arrows(&crew)), (vec![0, 1, 2], vec![3]));
    crew.turn_to_tab(4);
    assert!(in_sight(&crew).contains(&4) && in_sight(&crew).len() == 3);
    assert_eq!(arrows(&crew).len(), 2);
    crew.turn_to_tab(last);
    assert_eq!(in_sight(&crew), [6, 7, 8]);
    assert_eq!(arrows(&crew), [5]);
    assert_eq!(crew.lettered("Miscellaneous"), 1);
    assert_eq!(crew.lettered("Field of View"), 1);
    // The arrow brings the next one to the front.
    let arrow = |act: &Act| *act == Act::Tab(Tabs::MapSetup, 5);
    crew.tap_on(arrow);
    assert_eq!(in_sight(&crew), [5, 6, 7]);
    assert_eq!(crew.lettered("Highlight by Altitude"), 1);
    // The setup is as it was left when a list closes over it.
    crew.reach(|act| opens_list(act, "Other/ADIZ"));
    let at = crew.unit.state.scroll(ListId::MapSettings);
    assert!(at > 0.0);
    crew.set("Other/ADIZ", "Off");
    assert_eq!(crew.unit.state.scroll(ListId::MapSettings), at);
}

#[test]
fn how_much_stands_left_of_what_is_chosen() {
    let mut crew = setup();
    crew.turn_to_tab(2);
    crew.set("Track Vector", "Distance");
    let length = Act::Enter(Entry::Number(NumberFor::VectorLength));
    crew.reach(|act| *act == length);
    let amount = crew.place(|act| *act == length).unwrap();
    let kind = crew.place(|act| opens_list(act, "Track Vector")).unwrap();
    assert!(amount.x < kind.x && (amount.y - kind.y).abs() < 1.0);
    let name = word(&crew, "Track Vector");
    assert!(name.y < kind.y - 20.0, "the name stands over both");
}

#[test]
fn the_options_of_the_map_light_what_is_drawn() {
    let mut crew = Crew::aboard();
    show_page(&mut crew, Page::Map);
    crew.key(Key::Menu);
    let lamp = |crew: &Crew, name: &str| {
        let name = word(crew, name);
        let ink = Ink::of(crew.frame());
        let under =
            |at: Point| (at.x - name.x).abs() < 4.0 && at.y > name.y && at.y < name.y + 50.0;
        ink.fills
            .iter()
            .any(|fill| fill.colour == Theme::LAMP[1] && under(fill.at))
    };
    assert!(lamp(&crew, "VFR") && !lamp(&crew, "IFR") && lamp(&crew, "Shading"));
    let sets = |wanted: fn(&sim3x_avionics::suite::settings::MapSetup) -> bool| {
        move |act: &Act| {
            use sim3x_avionics::command::{Command, Setting};
            matches!(act, Act::Send(Command::Set(Setting::Map(map))) if wanted(map))
        }
    };
    crew.tap_on(sets(|map| map.map_type == MapType::Ifr));
    assert!(lamp(&crew, "IFR") && !lamp(&crew, "VFR"));
    crew.tap_on(sets(|map| map.map_type == MapType::Vfr));
    assert!(!lamp(&crew, "View"));
    crew.tap_on(sets(|map| map.profile_view));
    assert!(lamp(&crew, "View"));
    let whole = projection(&crew).rect;
    crew.key(Key::Back);
    crew.pass(0.1);
    // The ground ahead has the foot of the page, with the distances along it.
    let map = projection(&crew).rect;
    assert_eq!(map, whole, "the page beneath the window is live");
    let ink = Ink::of(crew.frame());
    assert_eq!(ink.measured("0", "NM"), 1);
}

#[test]
fn the_bar_of_the_detail_is_full_while_everything_is_drawn() {
    let mut crew = Crew::aboard();
    show_page(&mut crew, Page::Map);
    crew.key(Key::Menu);
    let [most, least] = ["Most", "Least"].map(|name| word(&crew, name));
    assert!(most.y < least.y - 150.0 && (most.x - least.x).abs() < 1.0);
    let steps = ["-1", "-2", "-3"].map(|step| {
        let ink = Ink::of(crew.frame());
        let mut words = ink.words.iter().filter(|word| word.text == step);
        let place = words.find(|word| (word.at.x - most.x).abs() < 4.0);
        place.unwrap().at.y
    });
    assert!(steps.windows(2).all(|pair| pair[0] < pair[1]));
    // Touched at a step the map goes to it, at the top everything comes back.
    for (step, y) in [
        (1, steps[0]),
        (2, steps[1]),
        (3, steps[2]),
        (0, most.y),
        (3, least.y),
    ] {
        crew.finger(&[pt(most.x, y)]);
        assert_eq!(crew.unit.state.map.declutter, step);
    }
}
