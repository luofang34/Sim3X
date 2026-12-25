//! The way ahead along the legs of a published approach.

use sim_glass::Theme;

use sim3x_avionics::Command;
use sim3x_avionics::command::Select;
use sim3x_avionics::demo::{FIELD, Flier, World};
use sim3x_avionics::earth::wrap_180;
use sim3x_avionics::suite::fms::PlanCommand;

use super::super::pathways::Gate;
use super::{ahead, put_in};
use crate::unit::planning::Worked;
use crate::unit::tests::published::departure;

/// An aircraft at a bearing and a distance from the field and on a heading, with the leg
/// published as `letters`, behind the first `after` like it, of the approach from
/// `transition` active in the navigator.
fn on_leg(transition: &str, letters: &str, after: usize, from: [f64; 3]) -> Flier {
    let [course_deg, nm, heading] = from;
    let mut flier = Flier::at(course_deg, nm, heading);
    flier.world = World::coded();
    flier.altitude_ft = 2_000.0;
    let ask = |flier: &mut Flier, command| flier.ask(Worked::Navigator.command(command)).unwrap();
    let load = PlanCommand::Load {
        airport: "KTST".to_owned(),
        key: "R09Y".to_owned(),
        transition: Some(transition.to_owned()),
        activate: false,
    };
    ask(&mut flier, load);
    let legs = flier.suite.fms.plan.legs.iter().enumerate();
    let mut alike = legs.filter(|(_, leg)| leg.leg().code().letters() == letters);
    let (index, _) = alike.nth(after).unwrap();
    ask(&mut flier, PlanCommand::ActivateLeg(index));
    flier.send(Command::Select(Select::Altitude(5_000.0)));
    flier.fly(0.2);
    assert_eq!(flier.suite.fms.active_index(), Some(index));
    flier
}

fn of_the_leg(way: &[Gate]) -> Vec<&Gate> {
    let own = way.iter().filter(|gate| gate.colour == Theme::MAGENTA);
    own.collect()
}

#[test]
fn gates_stand_round_an_arc_as_it_is_flown() {
    let mut flier = on_leg("NORTH", "AF", 0, [300.0, 12.0, 210.0]);
    let way = ahead(&flier);
    let own = of_the_leg(&way);
    assert!(own.len() >= 4, "{way:?}");
    let courses: Vec<f64> = own.iter().map(|gate| gate.course_deg).collect();
    for pair in courses.windows(2) {
        let turned = wrap_180(pair[1] - pair[0]);
        // Half a mile of a circle of twelve miles about the field, flown to the left.
        assert!(
            (turned + (0.5_f64 / 12.0).to_degrees()).abs() < 0.05,
            "{turned}"
        );
    }
    for gate in &way[..4] {
        assert!(
            (gate.centre.distance_nm(FIELD) - 12.0).abs() < 0.02,
            "{gate:?}"
        );
        put_in(&mut flier, gate);
        let right = flier.suite.nav.cdi.right.unwrap();
        assert!(right.abs() < 0.04, "{right}");
    }
}

#[test]
fn no_gates_stand_round_a_hold_or_a_procedure_turn_or_on_a_heading() {
    let bare = [
        ("INTER", "HF", [270.0, 14.0, 90.0]),
        ("FINAL", "PI", [270.0, 8.0, 225.0]),
        ("INTER", "VI", [70.0, 2.0, 0.0]),
        ("INTER", "HM", [59.0, 13.0, 240.0]),
    ];
    for (transition, letters, from) in bare {
        let flier = on_leg(transition, letters, 0, from);
        assert!(flier.suite.fms.guidance.is_some(), "{letters}");
        let way = ahead(&flier);
        assert!(way.is_empty(), "{letters}: {way:?}");
    }
}

/// A departure to a radial, and on to a distance from the same station.
#[test]
fn gates_stand_toward_a_distance_and_not_toward_a_radial() {
    for (index, has_gates) in [(1, false), (2, true)] {
        let mut flier = Flier::at(90.0, 1.0, 70.0);
        flier.world.procedures = vec![departure()];
        let load = PlanCommand::Load {
            airport: "KTST".to_owned(),
            key: "EAST1".to_owned(),
            transition: None,
            activate: false,
        };
        for command in [load, PlanCommand::ActivateLeg(index)] {
            flier.ask(Worked::Navigator.command(command)).unwrap();
        }
        flier.fly(0.2);
        assert_eq!(flier.suite.fms.active_index(), Some(index));
        assert!(flier.suite.fms.guidance.unwrap().across_nm.is_some());
        assert_eq!(!ahead(&flier).is_empty(), has_gates, "{index}");
    }
}

/// Behind a leg without gates the way is not known either.
#[test]
fn the_gates_end_before_the_first_leg_that_has_none() {
    // Straight to the fix the hold is at.
    let flier = on_leg("INTER", "IF", 0, [280.0, 13.0, 90.0]);
    let way = ahead(&flier);
    assert!(
        !way.is_empty() && of_the_leg(&way).len() == way.len(),
        "{way:?}"
    );
}

/// Between two fixes of the final segment there is one descent path.
#[test]
fn the_gates_go_down_the_path_past_a_step_down_fix() {
    let mut flier = on_leg("INTER", "TF", 0, [270.0, 5.6, 90.0]);
    let way = ahead(&flier);
    assert!(
        of_the_leg(&way).len() < way.len(),
        "some lie behind the fix"
    );
    for gate in &way {
        put_in(&mut flier, gate);
        let nav = &flier.suite.nav;
        let (up, right) = (nav.vdi.unwrap().up.unwrap(), nav.cdi.right.unwrap());
        assert!(up.abs() < 0.04 && right.abs() < 0.04, "{up} {right}");
    }
}

#[test]
fn no_gate_stands_behind_the_missed_approach_point_before_it_is_flown() {
    let flier = on_leg("INTER", "TF", 1, [270.0, 2.4, 90.0]);
    let way = ahead(&flier);
    let nearest = way.iter().map(|gate| gate.centre.distance_nm(FIELD));
    let nearest = nearest.fold(f64::INFINITY, f64::min);
    assert!((nearest - 0.5).abs() < 0.05, "{way:?}");
}
