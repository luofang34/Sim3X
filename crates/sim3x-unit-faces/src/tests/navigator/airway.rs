//! The pages for an airway (190-01004-03 Rev. P, sec. 4.2.2).

use sim_glass::Theme;
use sim3x_navigator::{
    AIRWAY_ROWS, AirwayChoice, AirwayKey, AirwayList, AirwayRow, AirwayRows, AirwayTouch, Airways,
    HomeKey, Listed, Place, Plan, PlanRow, PlanTouch, RowKind, Touch, WaypointKey, WaypointKind,
};

use super::super::ink::Shape;
use super::bench::Bench;
use super::planning::{press, press_word};
use super::route::{plan_of, text, waypoint};
use super::{Shots, ink};

/// The points of V165 with what stands under each: a name, or a region where there is none.
const EXITS: [(&str, &str, WaypointKind); 5] = [
    ("BTG", "Battle Ground", WaypointKind::Vor),
    ("LAPEL", "", WaypointKind::Intersection),
    ("LSO", "Kelso", WaypointKind::Ndb),
    ("NOONS", "", WaypointKind::Intersection),
    ("OLM", "Olympia", WaypointKind::Vor),
];

pub(super) fn airways((list, from): (AirwayList, usize)) -> Airways {
    let all: Vec<AirwayRow> = match list {
        AirwayList::Over(_) => ["V165", "V182", "V287", "V448"]
            .map(|name| AirwayRow::Airway(text(name)))
            .to_vec(),
        AirwayList::Exits(..) => EXITS
            .map(|(ident, name, kind)| {
                AirwayRow::Exit(Place {
                    waypoint: waypoint(ident, kind),
                    name: text(name),
                    region: text("Washington"),
                    distance: None,
                    bearing: None,
                    ahead: None,
                    listed: Listed::Nothing,
                })
            })
            .to_vec(),
    };
    let mut rows = all.iter().skip(from).copied();
    Airways {
        list,
        count: all.len(),
        from,
        rows: std::array::from_fn::<_, AIRWAY_ROWS, _>(|_| rows.next()),
    }
}

/// A plan with V165 from UBG over NOONS to the beacon LSO, whose leg to the point at `active` is
/// flown.
fn over_v165(how: AirwayRows, active: usize) -> Plan {
    let point = RowKind::Waypoint;
    let mut plan = plan_of(
        &[
            ("KSLE", "Salem", point(WaypointKind::Airport)),
            ("UBG", "Newberg", point(WaypointKind::Vor)),
            ("NOONS", "", point(WaypointKind::Intersection)),
            ("LSO", "Kelso", point(WaypointKind::Ndb)),
            ("KDLS", "Columbia Gorge", point(WaypointKind::Airport)),
        ],
        active,
    );
    let mut rows: Vec<PlanRow> = plan.rows.into_iter().flatten().collect();
    for row in &mut rows[2..4] {
        row.is_under_head = true;
    }
    let airway = PlanRow {
        place: 2,
        ident: text("LSO"),
        name: text("V165"),
        kind: RowKind::Airway { legs: 2 },
        fix: None,
        course: None,
        waypoint: rows[1].waypoint,
        is_under_head: false,
        track: None,
        distance: None,
        total: None,
        is_beside: false,
    };
    rows.insert(2, airway);
    if how == AirwayRows::Collapsed {
        rows.drain(3..5);
    }
    let is_it = |row: &PlanRow| row.place == active && !matches!(row.kind, RowKind::Airway { .. });
    if let Some(shown) = &mut plan.active {
        shown.line = rows.iter().position(is_it).unwrap_or(2);
    }
    plan.lines = rows.len();
    let mut rows = rows.into_iter();
    plan.rows = std::array::from_fn(|_| rows.next());
    plan
}

/// The bench with that plan on its screen.
pub(super) fn with_airway(how: AirwayRows, active: usize) -> Bench {
    let mut bench = Bench::new();
    bench.inputs.plan = Some(over_v165(how, active));
    press(&mut bench, Touch::Home(HomeKey::FlightPlan));
    bench
}

fn airway(touch: AirwayTouch) -> PlanTouch {
    PlanTouch::Airway(touch)
}

/// The page with an airway from UBG on, without what is not chosen yet.
pub(super) fn from_ubg() -> Bench {
    let mut bench = with_airway(AirwayRows::Whole, 1);
    press(&mut bench, Touch::Drag(-9));
    press_word(&mut bench, "UBG", PlanTouch::Point(1));
    let key = PlanTouch::Waypoint(WaypointKey::LoadAirway);
    press_word(&mut bench, "Load Airway", key);
    bench
}

/// What the walk over the pages does not come to.
pub(super) fn shots() -> Shots {
    let mut first = with_airway(AirwayRows::Whole, 3);
    press(&mut first, Touch::Drag(-9));
    let shots = [
        ("above", first),
        ("flown", with_airway(AirwayRows::Whole, 2)),
        ("left", with_airway(AirwayRows::Whole, 4)),
        ("collapsed", with_airway(AirwayRows::Collapsed, 3)),
    ];
    let shots = shots.into_iter();
    shots
        .map(|(name, bench)| (format!("plan_airway_{name}"), bench))
        .collect()
}

// Fig. 4-22 to 4-25.
#[test]
fn an_airway_is_chosen_from_lists_and_stands_on_the_keys() {
    let mut bench = from_ubg();
    let page = ink(&bench);
    assert_eq!(page.word("Select Airway").colour, Theme::WHITE);
    assert!(page.word("V165").over.centre().y < page.word("V287").over.centre().y);
    press_word(&mut bench, "V165", airway(AirwayTouch::Row(0)));
    let page = ink(&bench);
    for word in [
        "Select Exit - V165",
        "BTG",
        "Battle Ground",
        "LAPEL",
        "Washington",
    ] {
        assert_eq!(page.word(word).colour, Theme::WHITE, "{word}");
    }
    press(&mut bench, Touch::Back);
    let page = ink(&bench);
    assert_eq!(page.word("V165").colour, Theme::CYAN);
    assert_eq!(page.word("UBG").colour, Theme::WHITE, "it is no key");
    assert_eq!(page.word("Load").colour, Theme::DISABLED);
    let exit = airway(AirwayTouch::Choose(AirwayChoice::Exit));
    press_word(&mut bench, "Exit Waypoint", exit);
    press(&mut bench, Touch::Drag(9));
    press_word(&mut bench, "OLM", airway(AirwayTouch::Row(2)));
    let page = ink(&bench);
    assert_eq!(page.word("OLM").colour, Theme::CYAN);
    press_word(&mut bench, "Load", airway(AirwayTouch::Load));
}

// Fig. 4-27.
#[test]
fn the_points_of_an_airway_stand_behind_a_line_under_its_key() {
    let mut bench = with_airway(AirwayRows::Whole, 2);
    let page = ink(&bench);
    let [airway, first, last] = ["Airway - V165.LSO", "NOONS", "LSO"].map(|word| page.word(word));
    assert!(airway.over.x > first.over.x, "in the middle of a wide key");
    assert!(first.over.x == last.over.x);
    assert_eq!(first.colour, Theme::MAGENTA);
    // The line to each point ends where its key begins.
    let to_point = |ident: &str| {
        let word = page.word(ident).over;
        let ends_there = |line: &&Shape| {
            line.colour == Theme::WHITE
                && line.over.right() < word.x
                && line.over.x > 90.0
                && line.over.bottom() > word.y
                && line.over.y < word.y
        };
        page.strokes.iter().filter(ends_there).count()
    };
    assert!(to_point("NOONS") > 0 && to_point("LSO") > 0);
    // It goes on behind the first and ends at the last.
    let goes_on = |ident: &str| {
        let row = page.word(ident).over;
        let leaves = |line: &&Shape| {
            line.colour == Theme::WHITE
                && line.over.w < 3.0
                && (90.0..row.x).contains(&line.over.x)
                && (row.y..row.bottom() + 30.0).contains(&line.over.y)
                && line.over.bottom() > row.bottom() + 20.0
        };
        page.strokes.iter().any(|line| leaves(&line))
    };
    assert!(goes_on("NOONS") && !goes_on("LSO"));
    press_word(&mut bench, "Airway - V165.LSO", PlanTouch::Point(0));
    assert!(ink(&bench).says("Airway Options"));
}

// Fig. 4-28.
#[test]
fn the_options_of_an_airway_tell_whether_its_points_are_shown() {
    let mut bench = with_airway(AirwayRows::Whole, 2);
    press_word(&mut bench, "Airway - V165.LSO", PlanTouch::Point(0));
    let key = airway(AirwayTouch::Option(AirwayKey::Collapse));
    let lamp = |bench: &Bench| {
        let page = ink(bench);
        let row = page.word("Collapse All Airways").over.centre().y;
        let is_green = |fill: &Shape| u16::from(fill.colour.g) > 2 * u16::from(fill.colour.r);
        let is_near = |fill: &Shape| (fill.over.centre().y - row).abs() < 30.0;
        page.fills
            .iter()
            .any(|fill| is_green(fill) && is_near(fill))
    };
    assert!(!lamp(&bench));
    press_word(&mut bench, "Collapse All Airways", key);
    assert!(lamp(&bench));
    let remove = airway(AirwayTouch::Option(AirwayKey::Remove));
    press_word(&mut bench, "Remove Airway", remove);
    let page = ink(&bench);
    assert!(page.says("Remove Airway?") && page.says("V165.LSO"));
}
