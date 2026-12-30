//! The lines of the plan on the map: what a hold, a turn, a heading and a missed approach are
//! drawn with.

use sim_glass::{Point, Rgba8, Theme};
use sim3x_avionics::command::Command;
use sim3x_avionics::demo::FIELD;
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::FixRole;
use sim3x_avionics::suite::afcs::AfcsKey;
use sim3x_avionics::suite::fms::PlanCommand;

use super::crew::Crew;
use super::ink::{Fill, Ink, Line};
use super::published::{arriving, departure, map_of_all};
use crate::unit::act::Page;
use crate::unit::page::layers::{ARROW_PX, FLOWN_GREY, LEG_PX};
use crate::unit::planning::Worked;
use crate::unit::symbols::EDGE_PX;

fn ask(crew: &mut Crew, command: PlanCommand) {
    crew.flier.ask(Worked::Navigator.command(command)).unwrap();
    crew.pass(0.5);
}

fn away(a: Point, b: Point) -> f32 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// The dots of `colour` on the map in the order they are drawn, each on its dark edge.
fn dots(crew: &Crew, colour: Rgba8) -> Vec<Point> {
    let ink = Ink::of(crew.frame());
    let is_dot = |pair: &&[Fill]| {
        let [edge, dot] = [&pair[0], &pair[1]];
        let is_round = edge.corners == 0 && dot.corners == 0;
        let wider = edge.over.w - dot.over.w;
        is_round && away(edge.at, dot.at) < 0.01 && wider < 2.5 && dot.colour == colour
    };
    let pairs = ink.fills.windows(2).filter(is_dot);
    let small = pairs.filter(|pair| pair[1].over.w < 4.5);
    small.map(|pair| pair[1].at).collect()
}

/// The arrows of `colour` on the map in the order they are drawn, each from the middle to its
/// tip.
fn arrows(crew: &Crew, colour: Rgba8) -> Vec<[Point; 2]> {
    let [length, _] = ARROW_PX;
    // The middle of the corners lies a third of the length before the base.
    let is_long = |fill: &Fill| (away(fill.at, fill.first) - length * 2.0 / 3.0).abs() < 0.1;
    let is_arrow = |fill: &&Fill| fill.corners == 3 && fill.colour == colour && is_long(fill);
    let ink = Ink::of(crew.frame());
    let fills = ink.fills.iter().filter(is_arrow);
    fills.map(|fill| [fill.at, fill.first]).collect()
}

/// Asserts that every arrow points to the one drawn behind it.
fn assert_one_way(arrows: &[[Point; 2]]) {
    for pair in arrows.windows(2) {
        let [[at, tip], [next, _]] = [pair[0], pair[1]];
        let along = (tip.x - at.x) * (next.x - at.x) + (tip.y - at.y) * (next.y - at.y);
        assert!(along > 0.0, "{at:?} {tip:?} {next:?}");
    }
}

fn on_ground(crew: &Crew, at: Point) -> LatLon {
    let [lat_deg, lon_deg] = crew.unit.projection.unwrap().unproject(at);
    LatLon { lat_deg, lon_deg }
}

/// White lines of the plan as wide as `width`, each with its edge drawn beneath it.
fn white(crew: &Crew, width: f32) -> usize {
    let ink = Ink::of(crew.frame());
    let sides = 2.0 * EDGE_PX;
    let wanted = |line: &Line| line.width == width && line.colour == Theme::WHITE;
    let all = ink
        .lines
        .iter()
        .enumerate()
        .filter(|(_, line)| wanted(line));
    let edged = all.filter(|(index, line)| {
        ink.lines[..*index]
            .iter()
            .any(|edge| edge.points == line.points && (edge.width - width - sides).abs() < 0.01)
    });
    edged.count()
}

/// Before it is flown a hold is a row of white dots, as far from each other all the way
/// round, and the way into it white arrows.
#[test]
fn a_hold_ahead_is_even_dots_with_arrows_into_it() {
    let inter = FIELD.moved(270.0, 12.0);
    // In along the inbound course, and from the side.
    for (from, is_beside) in [([270.0, 20.0, 90.0], false), ([300.0, 9.0, 230.0], true)] {
        let mut crew = arriving("R09Y", "INTER", from);
        crew.unit.state.show(Page::Map);
        crew.pass(0.5);
        let dots = dots(&crew, Theme::WHITE);
        assert!(dots.len() > 12, "{from:?}: {dots:?}");
        let ahead = dots.iter().cycle().skip(1);
        let steps: Vec<f32> = dots.iter().zip(ahead).map(|(a, b)| away(*a, *b)).collect();
        assert!(
            steps.iter().all(|step| (7.0..11.0).contains(step)),
            "{steps:?}"
        );
        let least = steps.iter().copied().fold(f32::INFINITY, f32::min);
        let most = steps.iter().copied().fold(0.0, f32::max);
        // The shorter way across a bend is all that sets them apart.
        assert!(most - least < 0.6, "{least} {most}");
        assert!(
            dots.iter()
                .any(|at| on_ground(&crew, *at).distance_nm(inter) < 0.6)
        );
        let arrows = arrows(&crew, Theme::WHITE);
        assert_eq!(arrows.len() > 5, is_beside, "{from:?}: {arrows:?}");
        assert_one_way(&arrows);
    }
}

/// The way in is magenta beside the white dots. Once it is over only the pattern is left, in
/// magenta arrows.
#[test]
fn a_hold_flown_round_is_magenta_arrows_alone() {
    let mut crew = arriving("R09Y", "INTER", [240.0, 13.5, 30.0]);
    ask(&mut crew, PlanCommand::ActivateLeg(1));
    ask(&mut crew, PlanCommand::Suspend);
    for key in [AfcsKey::Autopilot, AfcsKey::Navigation, AfcsKey::Altitude] {
        crew.flier.send(Command::Afcs(key));
        crew.pass(0.5);
    }
    map_of_all(&mut crew, 3.0);
    // Until there is something drawn, or nothing left of it, ten minutes at the most.
    let wait = |crew: &mut Crew, done: fn(&Crew) -> bool| {
        for _ in 0..600 {
            if done(crew) {
                return;
            }
            crew.pass(1.0);
        }
        panic!("never drawn");
    };
    wait(&mut crew, |crew| !arrows(crew, Theme::MAGENTA).is_empty());
    let entering = arrows(&crew, Theme::MAGENTA);
    assert!(entering.len() > 12, "{entering:?}");
    assert_one_way(&entering);
    assert!(dots(&crew, Theme::WHITE).len() > 12);
    wait(&mut crew, |crew| dots(crew, Theme::WHITE).is_empty());
    assert_eq!(crew.flier.suite.fms.active_index(), Some(1));
    let round = arrows(&crew, Theme::MAGENTA);
    assert!(round.len() > 12, "{round:?}");
    assert_one_way(&round);
    // No whole line runs beneath them.
    let is_line = |crew: &Crew| {
        let ink = Ink::of(crew.frame());
        ink.lines_of(Theme::MAGENTA)
            .any(|line| line.width == LEG_PX[0])
    };
    assert!(!is_line(&crew));
    // On a map too small for them the pattern is a line.
    for (scale_nm, is_small) in [(5.0, true), (8.0, true), (3.0, false)] {
        map_of_all(&mut crew, scale_nm);
        let arrows = arrows(&crew, Theme::MAGENTA);
        assert_eq!(arrows.is_empty(), is_small, "{scale_nm}: {arrows:?}");
        assert_eq!(is_line(&crew), is_small, "{scale_nm}");
    }
}

/// Until the crew begins it the missed approach is thinner than the legs that will be flown,
/// and its hold a line like the rest of it.
#[test]
fn a_missed_approach_is_thin_until_it_is_begun() {
    let mut crew = arriving("R09Y", "FINAL", [270.0, 14.0, 90.0]);
    map_of_all(&mut crew, 3.0);
    let legs = crew.flier.suite.fms.plan.legs.clone();
    let missed = legs.iter().filter(|leg| leg.role() == FixRole::Missed);
    let thin = 1.4;
    assert!(white(&crew, thin) >= missed.count() && white(&crew, LEG_PX[1]) > 0);
    assert!(dots(&crew, Theme::WHITE).is_empty());
    let first = legs.iter().position(|leg| leg.role() == FixRole::Missed);
    ask(&mut crew, PlanCommand::ActivateLeg(first.unwrap()));
    assert_eq!(white(&crew, thin), 0);
    assert!(!dots(&crew, Theme::WHITE).is_empty());
    // What was flown is grey, and the narrowest line but that one.
    let ink = Ink::of(crew.frame());
    let behind = ink.lines_of(FLOWN_GREY).map(|line| line.width);
    let behind: Vec<f32> = behind.collect();
    assert!(!behind.is_empty() && behind.iter().all(|width| *width < LEG_PX[1]));
}

/// A heading is arrows with gaps as long as two of them, and its end tells what follows.
#[test]
fn a_heading_to_fly_is_arrows_with_gaps_to_a_plate() {
    let mut crew = Crew::aboard();
    crew.flier.world.procedures = vec![departure()];
    ask(
        &mut crew,
        PlanCommand::Load {
            airport: "KTST".to_owned(),
            key: "EAST1".to_owned(),
            transition: None,
            activate: true,
        },
    );
    let last = crew.flier.suite.fms.navigator.flown.plan.legs.len() - 1;
    crew.unit.state.show(Page::Map);
    ask(&mut crew, PlanCommand::ActivateLeg(last));
    let arrows = arrows(&crew, Theme::MAGENTA);
    assert!(arrows.len() > 1, "{arrows:?}");
    for pair in arrows.windows(2) {
        let step = away(pair[0][0], pair[1][0]);
        assert!((20.0..33.0).contains(&step), "{step}");
    }
    assert_one_way(&arrows);
    assert_eq!(Ink::of(crew.frame()).count("MANSEQ"), 1);
}
