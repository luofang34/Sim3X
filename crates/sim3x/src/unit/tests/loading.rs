//! Weight and balance.

use sim_glass::{Theme, pt};

use sim3x_avionics::command::{Command, Setting};
use sim3x_avionics::suite::load::{Balance, LoadCommand};

use super::choosing::asks;
use super::crew::Crew;
use super::ink::{Ink, Word};
use super::painted::{Mark, Shape};
use crate::unit::Key;
use crate::unit::act::{Act, Entry, NumberFor, Popup, Tool};
use crate::unit::painter::SCREEN;

fn balance(crew: &Crew) -> Balance {
    let suite = &crew.flier.suite;
    let fuel_gal = suite.engine.fuel_remaining();
    suite.load.balance(&suite.aircraft, fuel_gal).unwrap()
}

fn load(crew: &mut Crew, station: usize, typed: &str) {
    crew.tap(&Act::Enter(Entry::Number(NumberFor::Station(station))));
    crew.enter(typed);
}

fn open(crew: &mut Crew) {
    crew.key(Key::Menu);
    crew.key(Key::Menu);
    crew.tap(&Act::Instead(Popup::Tool(Tool::WeightBalance)));
}

#[test]
fn stations_are_loaded_and_the_graph_follows() {
    let mut crew = Crew::aboard();
    open(&mut crew);
    assert_eq!(crew.lettered("Aircraft Empty"), 1);
    assert!(crew.lettered("Arm 37.00") >= 1);
    assert!(crew.lettered("Max 800.0 lbs") >= 1);
    let empty = LoadCommand::Station(0, 0.0);
    crew.flier.send(Command::Load(empty));
    let before = balance(&crew);
    load(&mut crew, 0, "340");
    let after = balance(&crew);
    assert!((after.weight_lb - before.weight_lb - 340.0).abs() < 0.1);
    assert_eq!(
        crew.lettered(&format!("{:.1}lbs", after.weight_lb)),
        1,
        "{after:?}"
    );
    assert_eq!(crew.lettered(&format!("{:+.1}", after.arm_in)), 1);
    assert!(crew.reads("Normal Category", Theme::WHITE));
    assert_eq!(crew.lettered("Out Of Range"), 0);
}

/// What a scale of the graph says at `at`, by its first and its last figure: where each stands
/// and its value.
fn read(figures: impl Iterator<Item = (f32, f64)>, at: f32) -> f64 {
    let figures: Vec<_> = figures.collect();
    let [(from, least), .., (to, most)] = figures[..] else {
        panic!("{figures:?}");
    };
    least + f64::from((at - from) / (to - from)) * (most - least)
}

/// The empty aircraft weighs 1691 pounds at 39.9 inches, the front seats are at 37, the rear
/// ones at 73 and the fuel, six pounds a gallon, at 48.
#[test]
fn the_mark_in_the_graph_stands_at_the_weight_and_the_arm() {
    let mut crew = Crew::aboard();
    open(&mut crew);
    for (front_lb, rear_lb, fuel_gal, [weight_lb, arm_in]) in [
        (150.0, 0.0, 20.0, [1_961.0, 40.174]),
        (200.0, 0.0, 53.0, [2_209.0, 40.804]),
        (170.0, 150.0, 40.0, [2_251.0, 42.750]),
    ] {
        for load in [
            LoadCommand::Station(0, front_lb),
            LoadCommand::Station(1, rear_lb),
            LoadCommand::Fuel(fuel_gal),
        ] {
            crew.flier.send(Command::Load(load));
        }
        crew.look();
        let ink = Ink::of(crew.frame());
        let named = |text: &str| ink.words.iter().rfind(|word| word.text == text).unwrap().at;
        // One figure of each scale tells where the others stand.
        let (across, up) = (named("40"), named("2000"));
        let says = |word: &Word| word.text.parse::<f64>().ok();
        let words = || ink.words.iter();
        let arms = words().filter(|word| word.at.y == across.y);
        let weights = words().filter(|word| word.at.x == up.x);
        let mut discs = ink.fills.iter().filter(|fill| fill.colour == Theme::CYAN);
        let mark = discs.rfind(|fill| fill.corners == 0).unwrap().at;
        let arm = read(arms.filter_map(|w| Some((w.at.x, says(w)?))), mark.x);
        let weight = read(weights.filter_map(|w| Some((w.at.y, says(w)?))), mark.y);
        assert!((arm - arm_in).abs() < 0.02, "{arm} for {arm_in}");
        assert!((weight - weight_lb).abs() < 2.0, "{weight} for {weight_lb}");
    }
}

#[test]
fn too_much_is_out_of_range_and_an_empty_aircraft_is_not_loaded() {
    let mut crew = Crew::aboard();
    open(&mut crew);
    load(&mut crew, 0, "790");
    load(&mut crew, 1, "790");
    assert!(crew.reads("Out Of Range", Theme::RED));
    assert_eq!(crew.lettered("Category"), 0);
    crew.menu(|act| asks(act, "Empty the aircraft?"));
    crew.confirm();
    let stations = &crew.flier.suite.load.stations_lb;
    assert!(stations.iter().all(|lb| *lb == 0.0), "{stations:?}");
    assert_eq!(crew.top(), Some(&Popup::Tool(Tool::WeightBalance)));
}

#[test]
fn a_station_over_its_limit_is_kept_as_it_was_typed() {
    let mut crew = Crew::aboard();
    open(&mut crew);
    let plain = crew.frame().clone();
    load(&mut crew, 1, "900");
    assert_eq!(crew.flier.suite.load.stations_lb[1], 900.0);
    assert!(!crew.flier.suite.aircraft.mass.stations[1].holds(900.0));
    assert_eq!(crew.lettered("900.0lbs"), 1);
    assert_ne!(plain, *crew.frame());
}

#[test]
fn weights_are_shown_and_typed_in_kilograms() {
    let mut crew = Crew::aboard();
    open(&mut crew);
    let kilograms = |act: &Act| matches!(act, Act::SendClose(Command::Set(Setting::Units(units))) if units.kilograms);
    crew.menu(kilograms);
    assert_eq!(crew.top(), Some(&Popup::Tool(Tool::WeightBalance)));
    load(&mut crew, 0, "100");
    let lb = crew.flier.suite.load.stations_lb[0];
    assert!((lb - 220.46).abs() < 0.05, "{lb}");
    assert_eq!(crew.lettered("100.0kg"), 1);
    assert_eq!(crew.lettered("lbs"), 0);
}

#[test]
fn the_stations_stand_beside_the_graph_on_the_full_screen() {
    let mut crew = Crew::aboard();
    open(&mut crew);
    let first = Act::Enter(Entry::Number(NumberFor::Station(0)));
    let stacked = crew.place(|act| *act == first).unwrap();
    let fuel = Act::Enter(Entry::Number(NumberFor::LoadedFuel));
    assert!(!crew.offers(|act| *act == fuel));
    crew.hold(Key::Back);
    open(&mut crew);
    assert!(crew.place(|act| *act == first).unwrap().y < stacked.y - 100.0);
    // Every station is in sight.
    assert!(crew.offers(|act| *act == fuel));
    for title in ["Weight vs CG", "Stations"] {
        assert_eq!(crew.words(title).len(), 1, "{title}");
    }
    // The load stands on the button beneath the name of its station.
    load(&mut crew, 0, "340");
    assert!(crew.reads("340.0lbs", Theme::CYAN) && crew.reads("Arm +37.0", Theme::WHITE));
    let down = |text: &str| crew.words(text)[0].middle();
    let (name, value) = (down("Front Seats"), down("340.0lbs"));
    assert!((name.x - value.x).abs() < 1.0 && value.y > name.y);
    load(&mut crew, 0, "900");
    assert!(crew.reads("900.0lbs", Theme::YELLOW) && crew.reads("Arm +37.0", Theme::YELLOW));
}

#[test]
fn the_graph_shows_moments_when_asked() {
    let mut crew = Crew::aboard();
    open(&mut crew);
    assert_eq!(crew.lettered("Loading - Weight vs CG"), 1);
    let moment = Act::SendClose(Command::Load(LoadCommand::ByMoment(true)));
    crew.menu(|act| *act == moment);
    load(&mut crew, 0, "300");
    assert_eq!(crew.lettered("Loading - Weight vs Moment"), 1);
    assert_eq!(crew.lettered("Moment +11100"), 1);
    let whole = format!("{:+.0}", balance(&crew).moment());
    assert_eq!(crew.lettered(&whole), 1, "{whole}");
}

/// Page 371: a small white mark beside that of the balance tells where it goes as the fuel
/// is burnt.
#[test]
fn the_graph_of_the_moments_marks_the_balance_without_fuel() {
    let mut crew = Crew::aboard();
    open(&mut crew);
    let marks = |crew: &Crew| {
        let painted = crew.painted().into_iter();
        let white = painted.filter(|mark| mark.colour == Theme::WHITE && mark.at.len() == 3);
        white
            .filter(|mark| mark.shape == Shape::Filled && mark.at[0].x > 720.0)
            .map(|mark| pt(mark.at[0].x, mark.at[0].y + 4.0))
            .collect::<Vec<_>>()
    };
    let here = |crew: &Crew| {
        let painted = crew.painted().into_iter();
        let mut discs = painted.filter(|mark| {
            let round = matches!(mark.shape, Shape::Disc(radius) if radius < 5.0);
            round && mark.colour == Theme::CYAN && mark.at[0].x > 720.0
        });
        discs.next().unwrap().at[0]
    };
    assert_eq!(marks(&crew), [], "not among the centres of gravity");
    let moment = Act::SendClose(Command::Load(LoadCommand::ByMoment(true)));
    crew.menu(|act| *act == moment);
    crew.flier.send(Command::Load(LoadCommand::Fuel(40.0)));
    crew.look();
    let (full, burnt) = (here(&crew), marks(&crew)[0]);
    assert!(burnt.x < full.x && burnt.y > full.y);
    crew.flier.send(Command::Load(LoadCommand::Fuel(0.0)));
    crew.look();
    let (dry, mark) = (here(&crew), marks(&crew)[0]);
    assert!((dry.x - mark.x).abs() < 0.1 && (dry.y - mark.y).abs() < 0.1);
    assert!((dry.x - burnt.x).abs() < 0.1 && (dry.y - burnt.y).abs() < 0.1);
}

#[test]
fn the_fuel_to_plan_with_is_typed_in_gallons() {
    let mut crew = Crew::aboard();
    open(&mut crew);
    let entry = Act::Enter(Entry::Number(NumberFor::LoadedFuel));
    crew.reach(|act| *act == entry);
    crew.tap(&entry);
    crew.enter("30");
    assert_eq!(crew.flier.suite.load.fuel_gal, Some(30.0));
    let suite = &crew.flier.suite;
    let fuel_lb = suite.load.weight_at(4, &suite.aircraft, None).unwrap();
    assert!((fuel_lb - 180.0).abs() < 1.0, "{fuel_lb}");
}

/// An aircraft whose fuel nobody knows may be too heavy or not.
#[test]
fn without_an_amount_of_fuel_nothing_is_said_of_the_balance() {
    let mut crew = Crew::aboard();
    assert!(crew.flier.failures.switch("probe-fuel-flow", true));
    crew.pass(3.0);
    let moments = Command::Load(LoadCommand::ByMoment(true));
    // Over the whole display every station is in sight.
    crew.hold(Key::Back);
    open(&mut crew);
    let dot = |crew: &Crew| crew.painted_in(SCREEN, Theme::CYAN).len();
    // Dashes in the line of `name`.
    let dashes = |crew: &Crew, name: &str| {
        let line = crew.words(name)[0].middle().y;
        let dashes = crew.words("___");
        dashes
            .iter()
            .any(|dash| (dash.middle().y - line).abs() < 2.0)
    };
    assert_eq!((crew.lettered("___lbs"), crew.lettered("___gal")), (1, 1));
    assert!(dashes(&crew, "CG"));
    for words in ["Out Of Range", "Normal Category", "Utility Category"] {
        assert_eq!(crew.lettered(words), 0, "{words}");
    }
    crew.flier.send(moments);
    crew.look();
    assert_eq!(crew.lettered("Moment ___"), 1, "that of the fuel");
    assert!(dashes(&crew, "Moment"), "that of the aircraft");
    let unknown = dot(&crew);
    let fuel = Entry::Number(NumberFor::LoadedFuel);
    crew.tap(&Act::Enter(fuel));
    crew.enter("30");
    assert_eq!(crew.lettered("___lbs") + crew.lettered("___gal"), 0);
    assert!(!dashes(&crew, "Moment"));
    assert_eq!(crew.lettered("Utility Category"), 1);
    assert!(dot(&crew) > unknown);
}

#[test]
fn the_graph_names_the_category_and_strokes_the_narrower_one() {
    let mut crew = Crew::aboard();
    open(&mut crew);
    let strokes = |crew: &Crew| {
        let marks = crew.painted().into_iter();
        let green = |mark: &Mark| mark.colour.g > mark.colour.r && mark.colour.g > mark.colour.b;
        // Down to the right, as in the figure of page 368.
        let slanting = |mark: &Mark| match mark.at.as_slice() {
            [a, b] => (a.x - a.y - b.x + b.y).abs() < 0.1 && (a.x - b.x).abs() > 1.0,
            _ => false,
        };
        marks
            .filter(|mark| mark.shape == Shape::Stroke && green(mark) && slanting(mark))
            .count()
    };
    crew.flier.send(Command::Load(LoadCommand::Fuel(10.0)));
    load(&mut crew, 0, "170");
    assert!(crew.reads("Utility Category", Theme::WHITE));
    assert!(strokes(&crew) > 10);
    // Two behind them bring the centre of gravity aft of what the narrower one allows.
    load(&mut crew, 1, "300");
    assert!(crew.reads("Normal Category", Theme::WHITE));
    assert_eq!(crew.lettered("Utility Category"), 0);
}
