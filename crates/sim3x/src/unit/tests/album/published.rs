//! Approaches whose legs are of many kinds, as the external navigator sends them.

use sim3x_avionics::command::{Command, NavCommand, Select};
use sim3x_avionics::demo::{FIELD, Flier, LOCALIZER_KHZ};
use sim3x_avionics::navdata::FixRole;
use sim3x_avionics::suite::afcs::AfcsKey;
use sim3x_avionics::suite::fms::{Mark, PlanCommand, PlanSource};
use sim3x_avionics::suite::nav::NavSource;

use super::super::crew::Crew;
use super::super::published::{arriving, departure, map_about, map_of_all};
use super::Shot;
use super::flying::fly;
use crate::unit::Key;
use crate::unit::act::{Page, Popup};
use crate::unit::planning::Worked;

/// On the leg published as `letters` of the approach `key` from `transition`, at a bearing and
/// a distance from the field and on a heading.
fn on_leg(key: &str, transition: &str, letters: &str, place: [f64; 3]) -> Crew {
    let mut crew = arriving(key, transition, place);
    let legs = &crew.flier.suite.fms.plan.legs;
    let index = legs
        .iter()
        .position(|leg| leg.leg().code().letters() == letters);
    let go = PlanCommand::ActivateLeg(index.unwrap());
    crew.flier.send(Worked::Navigator.command(go));
    crew.pass(0.5);
    crew
}

/// Flown by the autopilot from afar to the leg of the approach R09Y published as `letters`,
/// and along it for `seconds`. At the missed approach point the crew goes on.
fn flown_to(transition: &str, letters: &str, seconds: f64) -> Crew {
    let from = match transition {
        "NORTH" => [330.0, 18.0, 200.0],
        "FINAL" => [300.0, 14.0, 150.0],
        _ => [300.0, 9.0, 230.0],
    };
    let mut crew = arriving("R09Y", transition, from);
    follow(&mut crew);
    let there = |flier: &Flier| {
        let fms = &flier.suite.fms;
        let leg = fms
            .active_index()
            .and_then(|index| fms.plan.legs.get(index));
        leg.is_some_and(|leg| leg.leg().code().letters() == letters)
    };
    let waits = |flier: &Flier| is_at(flier, FixRole::MissedApproachPoint);
    assert!(crew.flier.fly_until(3_000.0, |f| there(f) || waits(f)));
    if waits(&crew.flier) {
        crew.flier
            .send(Worked::Navigator.command(PlanCommand::Resume));
        assert!(crew.flier.fly_until(600.0, there));
    }
    crew.flier.fly(seconds);
    crew
}

/// Has the autopilot follow the plan.
fn follow(crew: &mut Crew) {
    let keys = [AfcsKey::Autopilot, AfcsKey::Navigation, AfcsKey::Altitude];
    fly(crew, &keys, 0.5);
}

/// The plan waits at the fix of the part of the approach called `role`.
fn is_at(flier: &Flier, role: FixRole) -> bool {
    let fms = &flier.suite.fms;
    fms.leg.as_ref().is_some_and(|leg| leg.to.role() == role) && fms.is_suspended()
}

fn on_the_arc() -> Crew {
    flown_to("NORTH", "AF", 120.0)
}

fn on_a_heading() -> Crew {
    flown_to("INTER", "VI", 40.0)
}

fn to_the_hold() -> Crew {
    arriving("R09Y", "INTER", [250.0, 18.0, 60.0])
}

/// Shows the map close about the hold on the way in.
fn map_of_the_hold(crew: &mut Crew) {
    map_about(crew, FIELD.moved(270.0, 13.5), 0.8);
}

/// Flown into the hold behind the missed approach by the autopilot, round it once, and half
/// the way out again.
fn holding(crew: &mut Crew) {
    *crew = on_leg("R09Y", "INTER", "HM", [59.0, 14.0, 239.0]);
    follow(crew);
    let is_outbound = |flier: &Flier| {
        let lines = flier.suite.plan_lines();
        let line = lines.iter().find(|line| line.is_active).unwrap();
        let is_round = line.strokes.iter().all(|stroke| stroke.mark != Mark::Dots);
        let part = line.to_go_nm.unwrap() / line.length_nm();
        is_round && (0.6..0.7).contains(&part)
    };
    assert!(crew.flier.fly_until(1_500.0, is_outbound));
    map_about(crew, FIELD.moved(59.0, 13.0), 0.8);
}

/// Flies the whole approach by the autopilot in a wind that blows to the east and the south,
/// knots: over against the hold on the way in, down to the missed approach point, and round
/// the hold behind the missed approach.
fn flown_through(crew: &mut Crew) {
    *crew = arriving("R09Y", "INTER", [300.0, 9.0, 230.0]);
    crew.flier.wind = [18.0, -9.0];
    follow(crew);
    let at_point = |flier: &Flier| is_at(flier, FixRole::MissedApproachPoint);
    assert!(crew.flier.fly_until(1_500.0, at_point));
    crew.flier.fly(5.0);
    let on = Worked::Navigator.command(PlanCommand::Resume);
    crew.flier.send(on);
    assert!(crew.flier.fly_until(600.0, |f| is_at(f, FixRole::Missed)));
    crew.flier.fly(700.0);
}

pub(super) const SHOTS: &[Shot] = &[
    ("60-map-arc-ahead", |crew| {
        *crew = arriving("R09Y", "NORTH", [330.0, 18.0, 200.0]);
        map_of_all(crew, 3.0);
    }),
    ("60-map-on-the-arc", |crew| {
        *crew = on_the_arc();
        map_of_all(crew, 3.0);
    }),
    ("60-map-hold-ahead", |crew| {
        *crew = to_the_hold();
        map_of_the_hold(crew);
    }),
    ("60-map-procedure-turn-ahead", |crew| {
        *crew = arriving("R09Y", "FINAL", [300.0, 14.0, 150.0]);
        map_about(crew, FIELD.moved(275.0, 10.5), 1.2);
    }),
    ("60-map-in-the-procedure-turn", |crew| {
        *crew = flown_to("FINAL", "PI", 190.0);
        // With the end of the turn, where the colour of the next leg begins.
        map_about(crew, FIELD.moved(272.0, 13.0), 1.2);
    }),
    ("60-map-heading-ahead", |crew| {
        crew.flier.at = FIELD.moved(90.0, 2.0);
        crew.flier.heading_true = 60.0;
        crew.flier.world.procedures = vec![departure()];
        let load = PlanCommand::Load {
            airport: "KTST".to_owned(),
            key: "EAST1".to_owned(),
            transition: None,
            activate: true,
        };
        crew.flier.send(Worked::Navigator.command(load));
        crew.pass(0.5);
        map_about(crew, FIELD.moved(70.0, 10.0), 1.2);
    }),
    ("60-map-holding", holding),
    ("60-map-entry-ahead", |crew| {
        *crew = arriving("R09Y", "INTER", [300.0, 9.0, 230.0]);
        map_of_the_hold(crew);
    }),
    ("60-map-in-the-entry", |crew| {
        *crew = flown_to("INTER", "HF", 75.0);
        map_of_the_hold(crew);
    }),
    ("60-map-approach-flown", |crew| {
        flown_through(crew);
        map_of_all(crew, 5.0);
    }),
    ("60-map-on-a-heading", |crew| {
        *crew = on_a_heading();
        map_of_all(crew, 3.0);
    }),
    ("60-plan", |crew| {
        *crew = to_the_hold();
        crew.unit.state.show(Page::Plan);
        crew.pass(0.5);
    }),
    ("60-approach-window", |crew| {
        *crew = to_the_hold();
        crew.open(Popup::Procedure {
            airport: "KTST".to_owned(),
            key: "R09Y".to_owned(),
        });
    }),
    ("60-plan-of-the-missed-approach", |crew| {
        *crew = on_leg("R09Y", "INTER", "CA", [90.0, 0.5, 90.0]);
        crew.unit.state.show(Page::Plan);
        crew.pass(0.5);
    }),
    ("60-plan-on-a-heading", |crew| {
        *crew = on_a_heading();
        crew.unit.state.show(Page::Plan);
        crew.pass(0.5);
    }),
    ("60-internal-in-the-arc", |crew| {
        *crew = on_the_arc();
        let own = PlanCommand::Source(PlanSource::Internal);
        crew.flier.send(Command::Plan(own));
        map_of_all(crew, 3.0);
    }),
    ("60-gates-round-the-arc", |crew| {
        *crew = on_the_arc().over_ground();
        crew.flier.send(Command::Select(Select::Altitude(2_000.0)));
        crew.hold(Key::Back);
        crew.pass(0.5);
    }),
    ("60-gates-none-in-the-hold", |crew| {
        *crew = flown_to("INTER", "HF", 75.0).over_ground();
        crew.hold(Key::Back);
        crew.pass(0.5);
    }),
    ("60-gates-past-the-step-down-fix", |crew| {
        *crew = on_leg("R09Y", "INTER", "TF", [270.0, 4.4, 90.0]).over_ground();
        crew.flier.altitude_ft = 1_360.0;
        crew.hold(Key::Back);
        crew.pass(0.5);
    }),
    ("60-gates-of-the-localizer", |crew| {
        *crew = on_leg("I09Y", "FINAL", "CF", [270.0, 7.5, 90.0]).over_ground();
        let nav = sim3x_avionics::command::TunerId::Nav(0);
        let tune = sim3x_avionics::command::RadioCommand::Active(nav, LOCALIZER_KHZ);
        crew.flier.send(Command::Radio(tune));
        let source = NavCommand::Source(NavSource::Vloc(0));
        crew.flier.send(Command::Nav(source));
        crew.hold(Key::Back);
        crew.pass(0.5);
    }),
];
