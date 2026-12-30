//! The marks of a published approach on the map from above.

use sim_glass::{Point, pt};
use sim3x_avionics::Command;
use sim3x_avionics::command::Setting;
use sim3x_avionics::demo::{Flier, World};
use sim3x_avionics::navdata::FixRole;
use sim3x_avionics::suite::afcs::AfcsKey;
use sim3x_avionics::suite::fms::{Mark, NavigatorCommand, Phase, PlanCommand, Stroke};
use sim3x_avionics::suite::settings::DisplaySetup;

use super::above::{CORE_PX, HEAD_PX, TIPS, grounds, is_of, looks, map_of, route};
use super::{Display, Printed};

/// Seconds in which an aircraft is at a hold and round it.
const ROUND_S: f64 = 600.0;

/// The arrows of a hold that is being flown and the line beneath them, in the guide of the
/// external navigator (8-47).
const ARROW: Printed = Printed {
    colours: [[184, 90, 158], [82, 67, 78]],
    page: 237,
};
/// How far from its line the edges of a mark are, pixels.
const MARK_PX: f32 = 9.0;

fn ask(flier: &mut Flier, command: PlanCommand) {
    let command = Command::Navigator(NavigatorCommand::Plan(command));
    flier.ask(command).unwrap();
}

/// On the way to the approach from `transition`, at a bearing and a distance from the field
/// and on a heading.
fn arriving(transition: &str, [deg, nm, heading]: [f64; 3]) -> Flier {
    let mut flier = Flier::at(deg, nm, heading);
    flier.world = World::coded();
    flier.altitude_ft = 2_000.0;
    let load = PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: "R09Y".to_owned(),
        transition: Some(transition.to_owned()),
        activate: true,
    };
    ask(&mut flier, load);
    flier.fly(0.5);
    flier
}

/// Whether something of the plan in this phase is drawn with `marks`.
fn has(flier: &Flier, marks: &[Mark], phase: Phase) -> bool {
    let lines = flier.suite.plan_lines();
    let mut strokes = lines.iter().flat_map(|line| &line.strokes);
    strokes.any(|stroke| stroke.phase == phase && marks.contains(&stroke.mark))
}

fn is_arrow_flown(stroke: &Stroke) -> bool {
    stroke.phase == Phase::Active && ARROWS.contains(&stroke.mark)
}

const ARROWS: [Mark; 2] = [Mark::Arrows, Mark::Inbound];

/// The hold lies ahead, and the way into it comes from the side.
fn before_the_hold() -> Flier {
    let flier = arriving("INTER", [300.0, 9.0, 230.0]);
    assert!(has(&flier, &[Mark::Dots], Phase::Ahead) && has(&flier, &ARROWS, Phase::Ahead));
    flier
}

/// The aircraft is on its way into the hold, or already goes round it.
fn in_the_hold(is_round: bool) -> Flier {
    let mut flier = arriving("INTER", [240.0, 13.5, 30.0]);
    ask(&mut flier, PlanCommand::ActivateLeg(1));
    ask(&mut flier, PlanCommand::Suspend);
    for key in [AfcsKey::Autopilot, AfcsKey::Navigation, AfcsKey::Altitude] {
        flier.send(Command::Afcs(key));
        flier.fly(0.5);
    }
    let enters = |flier: &Flier| has(flier, &ARROWS, Phase::Active);
    assert!(flier.fly_until(ROUND_S, enters));
    let turns = |flier: &Flier| enters(flier) && !has(flier, &[Mark::Dots], Phase::Ahead);
    assert!(!is_round || flier.fly_until(ROUND_S, turns));
    flier
}

/// The hold lies behind, and the missed approach ahead.
fn behind_the_hold() -> Flier {
    let mut flier = arriving("INTER", [285.0, 6.0, 90.0]);
    ask(&mut flier, PlanCommand::ActivateLeg(3));
    flier.fly(0.5);
    assert!(has(&flier, &[Mark::Dots], Phase::Flown) && has(&flier, &[Mark::Line], Phase::Missed));
    flier
}

/// The missed approach is begun: its heading lies ahead.
fn going_around() -> Flier {
    let mut flier = arriving("FINAL", [300.0, 3.0, 90.0]);
    // Below the height to which it climbs first.
    flier.altitude_ft = 400.0;
    flier.fly(0.5);
    let legs = &flier.suite.fms.plan.legs;
    let first = legs.iter().position(|leg| leg.role() == FixRole::Missed);
    ask(&mut flier, PlanCommand::ActivateLeg(first.unwrap()));
    flier.fly(0.5);
    assert!(has(&flier, &[Mark::Heading], Phase::Ahead));
    flier
}

#[test]
fn every_mark_of_an_approach_shows_on_every_ground() {
    let mut failures = Vec::new();
    let mut needed = false;
    for (scene, flier) in [
        ("before the hold", before_the_hold()),
        ("into the hold", in_the_hold(false)),
        ("round the hold", in_the_hold(true)),
        ("behind the hold", behind_the_hold()),
        ("going around", going_around()),
    ] {
        let mut display = Display::new(flier);
        for (look, setup, map_colours) in looks() {
            let colours = DisplaySetup {
                map_colours,
                ..display.flier.suite.settings.display
            };
            for setting in [Setting::Map(setup), Setting::Display(colours)] {
                display.flier.send(Command::Set(setting));
            }
            let frame = display.frame(display.flier.at);
            let (map, above) = map_of(&frame);
            let area = map.rect.inset(2.0).split_top(HEAD_PX).1;
            let of = |wanted: fn(&Stroke) -> bool| route(&display.flier, &above.projection, wanted);
            let [all, arrows] = [of(|_| true), of(is_arrow_flown)];
            for ground in grounds(&above.detail) {
                let picture = display.picture(&frame, map, ground);
                let lost = picture.lost(area, CORE_PX).into_iter();
                let lost = lost.map(|[x, y]| pt(x as f32, y as f32));
                let lost = lost.filter(|at| is_of(&all, *at, MARK_PX));
                let is_printed =
                    |at: &Point| ARROW.is_lost_on(picture.ground) && is_of(&arrows, *at, MARK_PX);
                let (printed, lost): (Vec<_>, Vec<_>) = lost.partition(is_printed);
                needed |= printed.len() > TIPS;
                if lost.len() > TIPS {
                    let (count, first) = (lost.len(), lost.first());
                    failures.push(format!("{scene}, {look}, {ground:?}: {count}, {first:?}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
    let page = ARROW.page;
    assert!(needed, "the arrows show everywhere, unlike on p. {page}");
}
