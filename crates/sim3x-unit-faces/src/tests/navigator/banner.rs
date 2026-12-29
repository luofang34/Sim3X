//! The row over the legs of a procedure in the plan (190-01004-03 Rev. P, fig. 6-7, 6-14 and
//! 6-22).

use sim_glass::Theme;
use sim3x_lines::Direction;
use sim3x_navigator::{
    ApproachFix, CourseBy, HomeKey, LegCourse, LoadedProcedure, Plan, PlanRow, PlanTouch,
    ProcedureKind, Procedures, RowKind, Text, Touch, WaypointKind,
};

use super::bench::Bench;
use super::planning::{press, press_word};
use super::route::{plan_of, text};
use super::{Shots, ink};

/// Where the procedures begin in that plan.
const BEGINS: [usize; 3] = [1, 3, 5];

/// The way of the figures: a departure, an arrival and an approach, with the leg to the point at
/// `active` flown.
fn plan(active: usize) -> Plan {
    let point = RowKind::Waypoint;
    let mut plan = plan_of(
        &[
            ("KTWF", "Twin Falls", point(WaypointKind::Airport)),
            ("4551FT", "", RowKind::Leg),
            ("JACKS", "", point(WaypointKind::Intersection)),
            ("BDF", "Bradford", point(WaypointKind::Vor)),
            ("MOTIF", "", point(WaypointKind::Intersection)),
            ("COLDI", "", point(WaypointKind::Intersection)),
            ("RW16", "", point(WaypointKind::Intersection)),
        ],
        active,
    );
    let mut rows: Vec<PlanRow> = plan.rows.into_iter().flatten().collect();
    [rows[5].fix, rows[6].fix] = [ApproachFix::Final, ApproachFix::MissedPoint].map(Some);
    // The variation is 15 degrees to the east.
    rows[1].course = Some(LegCourse {
        by: CourseBy::Heading,
        direction: Direction::new(271.0).unwrap(),
        is_all: false,
    });
    for (kind, place) in ProcedureKind::ALL.into_iter().zip(BEGINS).rev() {
        let row = PlanRow {
            place,
            ident: Text::EMPTY,
            name: Text::EMPTY,
            kind: RowKind::Procedure(kind),
            fix: None,
            course: None,
            waypoint: None,
            track: None,
            distance: None,
            total: None,
            ..rows[place]
        };
        rows.insert(place, row);
    }
    if let Some(shown) = &mut plan.active {
        shown.line += BEGINS.iter().filter(|begin| **begin <= active).count();
    }
    plan.lines = rows.len();
    let mut rows = rows.into_iter();
    plan.rows = std::array::from_fn(|_| rows.next());
    plan
}

/// The bench with that plan on its screen. The list begins with the procedure if its first leg
/// is flown.
pub(super) fn in_plan(active: usize) -> Bench {
    let loaded = |airport: &str, name: &str, level: Option<&str>| {
        Some(LoadedProcedure {
            airport: text(airport),
            name: text(name),
            level: level.map(text),
        })
    };
    let mut bench = Bench::new();
    bench.inputs.plan = Some(plan(active));
    bench.inputs.procedures = Some(Procedures {
        loaded: [
            loaded("KTWF", "RW25.SNAKO1.JACKS", None),
            loaded("KMDW", "BDF.MOTIF3.ALL", None),
            loaded("KONP", "RNAV 16", Some("LNAV")),
        ],
        ..Procedures::default()
    });
    press(&mut bench, Touch::Home(HomeKey::FlightPlan));
    bench
}

pub(super) fn shots() -> Shots {
    let kinds = ProcedureKind::ALL.into_iter().zip(BEGINS);
    kinds
        .map(|(kind, begin)| {
            let name = format!("plan_{}", kind.as_str().to_lowercase());
            (name, in_plan(begin))
        })
        .collect()
}

/// What does not fit into one line stands in two.
#[test]
fn a_procedure_stands_with_its_airport_on_a_key_over_its_points() {
    let words: [&[&str]; 3] = [
        &["Departure - KTWF", "RW25.SNAKO1.JACKS"],
        &["Arrival - KMDW BDF.MOTIF3.ALL"],
        &["Approach - KONP", "RNAV 16", "LNAV"],
    ];
    let options = ["Departure Options", "Arrival Options", "Approach Options"];
    for ((begin, words), options) in BEGINS.into_iter().zip(words).zip(options) {
        let page = ink(&in_plan(begin));
        let rows: Vec<f32> = words
            .iter()
            .map(|word| {
                let word = page.word(word);
                assert_eq!(word.colour, Theme::WHITE);
                word.over.centre().y
            })
            .collect();
        assert!(rows.is_sorted(), "{words:?}: {rows:?}");
        for word in words {
            let mut bench = in_plan(begin);
            press_word(&mut bench, word, PlanTouch::Point(0));
            assert!(ink(&bench).says(options), "{word}");
        }
    }
}

/// What it is for stands before the symbol of a point, in white, and in magenta where the aircraft
/// flies to.
#[test]
fn a_point_of_the_approach_tells_what_it_is_for() {
    for (active, colours) in [
        (5, [Theme::MAGENTA, Theme::WHITE]),
        (6, [Theme::WHITE, Theme::MAGENTA]),
    ] {
        let mut bench = in_plan(active);
        if active == 6 {
            // The list begins with the leg that is flown.
            press(&mut bench, Touch::Up);
        }
        let page = ink(&bench);
        for ((ident, fix), colour) in [("COLDI", "faf"), ("RW16", "map")].into_iter().zip(colours) {
            let [ident, fix] = [ident, fix].map(|word| page.word(word));
            assert_eq!(fix.colour, colour, "{}", fix.text);
            let apart = ident.over.centre().y - fix.over.centre().y;
            assert!(apart.abs() < 3.0, "{apart}");
            assert!(ident.over.right() < fix.over.x);
        }
    }
}

/// Fig. 6-7. It is white also where the aircraft flies there, as sec. 6.14 has it.
#[test]
fn what_is_flown_stands_over_what_ends_a_leg_without_a_waypoint() {
    for (active, colour) in [(0, Theme::CYAN), (1, Theme::MAGENTA)] {
        let bench = in_plan(active);
        let page = ink(&bench);
        let [heading, end] = ["HDG 256\u{b0}", "4551FT"].map(|word| page.word(word));
        assert_eq!([heading.colour, end.colour], [Theme::WHITE, colour]);
        assert!(heading.over.bottom() <= end.over.y + 1.0);
        assert!((heading.over.x - end.over.x).abs() < 2.0);
        assert!(heading.over.h < end.over.h);
    }
}

/// The points of a procedure stand as all others do, without a line that leads to them.
#[test]
fn no_line_leads_from_a_procedure_to_its_points() {
    let page = ink(&in_plan(3));
    let word = page.word("MOTIF").over;
    let white = page
        .strokes
        .iter()
        .filter(|line| line.colour == Theme::WHITE);
    let mut beside = white.filter(|line| line.over.right() < word.x && line.over.x > 90.0);
    assert!(beside.next().is_none());
    // The mark of the leg that is flown leads to the first of them, and not to the key above.
    let first = page.word("BDF");
    assert_eq!(first.colour, Theme::MAGENTA);
}
