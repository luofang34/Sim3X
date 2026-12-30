//! Where the legs of a real cycle lead. A fix or a station that shares its name with one
//! elsewhere is easily taken for that.

use sim3x_avionics::command::Command;
use sim3x_avionics::demo::{Flier, Procedure, STEP_S, World};
use sim3x_avionics::suite::afcs::AfcsKey;
use sim3x_avionics::suite::fms::{NavigatorCommand, PlanCommand};

use super::*;

/// Farther than this from its airport no leg leads, nautical miles: of an approach, and of a
/// departure or an arrival, which reach to the next airway.
const APPROACH_NM: f64 = 200.0;
const ENROUTE_NM: f64 = 600.0;

#[test]
#[ignore = "needs a cycle of compiled navigation data; see SIM3X_NAVDATA_DIRS"]
fn no_leg_leads_far_from_its_airport() {
    let db = open();
    let (mut looked_at, mut far) = (0_u32, BTreeSet::new());
    for airport in db.airports.records() {
        let ident = airport.ids.primary.to_string();
        let Some(at) = db.airport(&ident).map(|airport| airport.point.at) else {
            continue;
        };
        for head in db.procedures(&ident) {
            let reach_nm = match head.kind {
                ProcedureKind::Approach => APPROACH_NM,
                ProcedureKind::Departure | ProcedureKind::Arrival => ENROUTE_NM,
            };
            let ways_in = head.transitions.iter().map(|name| Some(name.as_str()));
            for transition in ways_in.chain([None]) {
                let published = db.legs(&ident, &head.key, transition).unwrap_or_default();
                let row = db.row_of_fixes(&ident, &head.key, transition);
                for (source, legs) in [("legs", published), ("pack", row)] {
                    for point in points(&legs) {
                        looked_at = looked_at.wrapping_add(1);
                        let away_nm = at.distance_nm(point.at);
                        if away_nm > reach_nm {
                            let what = format!("{ident} {} {} {source}", head.key, point.ident);
                            far.insert(format!("{what} {away_nm:.0} NM"));
                        }
                    }
                }
            }
        }
    }
    tracing::info!(looked_at, "places");
    assert!(looked_at > 100_000);
    assert!(far.is_empty(), "{far:#?}");
}

/// The missed approach of this one ends in a hold at a beacon whose name another one three
/// hundred and fifty miles away has as well.
#[test]
#[ignore = "needs a cycle of compiled navigation data; see SIM3X_NAVDATA_DIRS"]
fn a_real_missed_approach_is_flown_into_its_hold() {
    let db = open();
    let airport = db.airport("KBRD").expect("Brainerd");
    let (at, way_in) = (airport.point.at, Some("LAREW".to_owned()));
    let heads = db.procedures("KBRD");
    let head = heads.into_iter().find(|head| head.key == "I34");
    let head = head.expect("its approach");
    let legs = db.legs("KBRD", &head.key, way_in.as_deref());
    let legs = legs.expect("they are readable");
    let (first, hold) = (points(&legs)[0].at, points(&legs).pop().expect("a hold").at);
    let mut flier = Flier::at(0.0, 0.0, first.course_deg(at));
    flier.at = first.moved(at.course_deg(first), 5.0);
    flier.altitude_ft = 4_000.0;
    flier.world = World {
        fields: vec![airport],
        procedures: vec![Procedure {
            airport: "KBRD".to_owned(),
            ways: vec![(way_in.clone(), legs)],
            head,
        }],
        ..World::default()
    };
    // The avionics have to know where it was set down.
    flier.fly(1.0);
    let plan = |command| Command::Navigator(NavigatorCommand::Plan(command));
    let load = PlanCommand::Load {
        airport: "KBRD".to_owned(),
        key: "I34".to_owned(),
        transition: way_in,
        activate: true,
    };
    flier.ask(plan(load)).expect("it is loaded");
    for key in [AfcsKey::Autopilot, AfcsKey::Altitude, AfcsKey::Navigation] {
        flier.ask(Command::Afcs(key)).expect("it is engaged");
        flier.fly(1.0);
    }
    let at_role = |flier: &Flier, role| {
        let fms = &flier.suite.fms;
        fms.leg.as_ref().is_some_and(|leg| leg.to.role() == role) && fms.is_suspended()
    };
    let missed_point = |flier: &Flier| at_role(flier, FixRole::MissedApproachPoint);
    assert!(flier.fly_until(2_500.0, missed_point));
    flier.fly(5.0);
    flier.ask(plan(PlanCommand::Resume)).expect("it goes on");
    let holds = |flier: &Flier| {
        let lines = flier.suite.plan_lines();
        at_role(flier, FixRole::Missed) && lines.iter().last().is_some_and(|line| line.is_active)
    };
    assert!(flier.fly_until(2_000.0, holds));
    let mut farthest_nm = 0.0_f64;
    for _ in 0..(600.0 / STEP_S) as u32 {
        flier.fly(STEP_S);
        farthest_nm = farthest_nm.max(flier.at.distance_nm(hold));
    }
    let away_nm = at.distance_nm(hold);
    tracing::info!(?hold, away_nm, farthest_nm, "the hold");
    assert!(
        away_nm < 10.0 && farthest_nm < 6.0,
        "{away_nm} {farthest_nm}"
    );
}
