//! Holds beside those of another navigator. It watches the same flight and says for itself how
//! the hold is entered, when the turn inbound begins and when the hold is over.

use navigate_contract::{
    CourseReference, Ellipsoid, FlightPlan, GeodeticPosition, HoldGeometry, HoldLegLength, Ident,
    LegPath, PlanRole, TurnDirection, Waypoint,
};
use navigate_route::{
    ExecutionConfig, HoldEntry, HoldStage, PlanExecution, SequenceEvent, SequenceReason,
};

use crate::earth::{LatLon, METRES_PER_NM};
use crate::legs::trial::{Tour, Trial};
use crate::legs::{Code, Entry, Leg, Path, Side};

use super::holds::{INBOUND_DEG, SIDES, TRACKS_DEG, approach};
use super::{PLACES, SPEEDS_KT, TURNING, WINDS};

/// The other navigator takes a fix as reached this far from it, metres.
const REACHED_M: f64 = 60.0;

/// What happened in a hold, and the seconds after the start.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Told {
    entry: Option<HoldEntry>,
    turned_back_s: f64,
    over_s: f64,
}

fn position(at: LatLon) -> GeodeticPosition {
    GeodeticPosition::new(at.lat_deg.to_radians(), at.lon_deg.to_radians(), 0.0)
}

const fn same(entry: Entry) -> HoldEntry {
    match entry {
        Entry::Direct => HoldEntry::Direct,
        Entry::Parallel => HoldEntry::Parallel,
        Entry::Teardrop => HoldEntry::Teardrop,
    }
}

/// The plan of the other navigator: from `from` to the fix, then the hold, flown once.
fn plan(from: LatLon, leg: &Leg) -> [Waypoint; 3] {
    let Path::Hold {
        inbound_deg, turn, ..
    } = *leg.path()
    else {
        panic!("not a hold: {leg:?}");
    };
    let at = position(leg.fix().expect("a fix").at);
    let named = |name, at| Waypoint::new(Ident::try_new(name).expect("a name"), at);
    let hold = HoldGeometry::new(
        inbound_deg.to_radians(),
        CourseReference::True,
        match turn {
            Side::Left => TurnDirection::Left,
            Side::Right => TurnDirection::Right,
        },
        HoldLegLength::Time { seconds: 60.0 },
    );
    [
        named("FROM", position(from)),
        named("FIX", at),
        named("HOLD", at).with_path(LegPath::HoldToFix { hold }),
    ]
}

/// Flies `legs` to the end of the hold, and what both navigators say of it.
fn both(legs: &[Leg], from: LatLon, mut aircraft: Trial) -> (Told, Told) {
    const DT_S: f64 = 0.25;
    let waypoints = plan(from, &legs[1]);
    let name = Ident::try_new("PLAN").expect("a name");
    let plan = FlightPlan::new(name, PlanRole::Mission, Ellipsoid::WGS84, &waypoints);
    let mut other =
        PlanExecution::new(plan, ExecutionConfig::new(REACHED_M)).expect("a sound plan");
    let mut flown = Tour::from_here(legs, 0, &aircraft.moving(TURNING)).expect("a leg");
    // It makes a timed hold as long as the speed it is told: that of the way inbound.
    let inbound_mps =
        aircraft.moving(TURNING).pace.ground_kt(INBOUND_DEG) * METRES_PER_NM / 3_600.0;
    let (mut ours, mut theirs) = (Told::default(), Told::default());
    let mut time_s = 0.0;
    while ours.over_s == 0.0 || theirs.over_s == 0.0 {
        let moving = aircraft.moving(TURNING);
        flown.step(legs, &moving);
        if flown.is_holding() {
            let round = flown.row().round.expect("a hold goes round");
            ours.entry = ours.entry.or(Some(same(round.entry)));
            if flown.is_turning_back() && ours.turned_back_s == 0.0 {
                ours.turned_back_s = time_s;
            }
        } else if flown.leg() == 2 && ours.over_s == 0.0 {
            ours.over_s = time_s;
        }
        let event = other.advance(&position(aircraft.at), inbound_mps);
        if let Some(status) = other.hold_status() {
            theirs.entry = theirs.entry.or(status.entry);
            if status.stage == HoldStage::Inbound && theirs.turned_back_s == 0.0 {
                theirs.turned_back_s = time_s;
            }
        }
        if let SequenceEvent::PlanComplete { reason, .. } = event {
            assert_eq!(reason, SequenceReason::HoldCircuitComplete);
            theirs.over_s = time_s;
        }
        aircraft.steer(flown.steer(legs, aircraft.at).expect("a line"), DT_S);
        time_s += DT_S;
        assert!(time_s < 3_600.0, "{ours:?} {theirs:?}");
    }
    (ours, theirs)
}

#[test]
fn another_navigator_sees_the_same_hold() {
    for airspeed_kt in SPEEDS_KT {
        for wind in WINDS {
            for side in SIDES {
                for off_deg in TRACKS_DEG {
                    let (legs, from, track_deg) = approach(Code::Hf, PLACES[0], side, off_deg);
                    let aircraft = Trial::new(from, track_deg, airspeed_kt, wind);
                    let (ours, theirs) = both(&legs, from, aircraft);
                    assert_eq!(ours.entry, theirs.entry, "{off_deg}");
                    let apart_s = ours.turned_back_s - theirs.turned_back_s;
                    assert!(apart_s.abs() < 0.6, "{off_deg}: {ours:?} {theirs:?}");
                    // It takes the fix as reached a little before it.
                    let slowest_mps = (airspeed_kt - wind.kt) * METRES_PER_NM / 3_600.0;
                    let early_s = REACHED_M / slowest_mps + 0.5;
                    let apart_s = ours.over_s - theirs.over_s;
                    assert!((-0.5..early_s).contains(&apart_s), "{off_deg}: {apart_s}");
                }
            }
        }
    }
}
