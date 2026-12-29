//! What stands beside the points of the plan and is not in their rows (190-01004-03 Rev. P,
//! sec. 4.3.6).

use sim3x_avionics::navdata::{AltitudeLimit, EmptyNavDb};
use sim3x_avionics::suite::fms::{ListedLeg, PlanLeg};
use sim3x_avionics::suite::safe::SafeAltitudes;
use sim3x_navigator::{ColumnTouch, FieldValue, LegAltitude, LegMore, PlanColumn};

use super::guidance::guided;
use super::*;

impl Planning {
    /// The plan over these points, with these figures beside them.
    fn showing(idents: &[&str], columns: [PlanColumn; 2]) -> Self {
        let mut planning = Self::with(idents);
        let mut kept = planning.bench.stack.kept();
        let memory = kept.navigator.as_mut().unwrap();
        memory.settings.plan_columns = columns;
        let fitting = Fitting {
            navigator: Some(Setup::default()),
            ..Fitting::default()
        };
        let stack = Stack::new(&fitting, &kept, &planning.bench.suite.radios);
        planning.bench.stack = stack.unwrap();
        planning.step();
        planning.touch(Touch::Home(HomeKey::FlightPlan));
        planning
    }

    fn legs(&self) -> Vec<LegMore> {
        let legs = self.bench.told.navigator.legs;
        legs.into_iter().flatten().collect()
    }

    fn fly_at(&mut self, ground_speed_kt: f64) {
        let fix = self.bench.readings.navigator.fix.as_mut().unwrap();
        fix.ground_speed_kt = ground_speed_kt;
        self.step();
        self.step();
    }
}

#[test]
fn a_leg_takes_as_long_as_its_length_at_the_speed_over_the_ground() {
    let columns = [PlanColumn::Enroute, PlanColumn::Arrival];
    let mut planning = Planning::showing(&["KTST", "BRAVO", "ALPHA"], columns);
    let active = planning.flown().active_index().unwrap();
    for ground_kt in [90.0, 180.0] {
        planning.fly_at(ground_kt);
        let listed = planning.flown().listed(&[]);
        let told = planning.legs();
        assert_eq!(told.len(), 3);
        for leg in told {
            let hours = |time: Option<sim3x_lines::Seconds>| time.unwrap().get() / 3_600.0;
            let ListedLeg { nm, total_nm, .. } = listed[leg.place];
            if leg.place < active {
                assert_eq!((leg.enroute, leg.until), (None, None));
                continue;
            }
            assert!((hours(leg.enroute) * ground_kt - nm.unwrap()).abs() < 1e-9);
            assert!((hours(leg.until) * ground_kt - total_nm.unwrap()).abs() < 1e-9);
            if leg.place == active {
                let ete_s = planning.flown().guidance.unwrap().ete_s;
                assert_eq!(leg.enroute.map(sim3x_lines::Seconds::get), ete_s);
            }
        }
    }
    // It is hardly under way.
    planning.fly_at(10.0);
    let is_none = |leg: &LegMore| leg.enroute.is_none() && leg.until.is_none();
    assert!(planning.legs().iter().all(is_none));
}

// Fig. 4-48.
#[test]
fn a_leg_has_the_altitude_that_the_database_wants_at_its_end() {
    let columns = [PlanColumn::Altitude, PlanColumn::Distance];
    let mut planning = Planning::showing(&["ALPHA", "KTST"], columns);
    planning.world.procedures = World::coded().procedures;
    let load = PlanCommand::Load {
        airport: "KTST".into(),
        key: "R09X".into(),
        transition: Some("ASIDE".into()),
        activate: false,
    };
    planning.display(load).unwrap();
    planning.touch(Touch::Drag(-20));
    let mut seen = Vec::new();
    for _ in 0..12 {
        for leg in planning.legs() {
            let limit = planning.flown().plan.legs[leg.place].limit();
            let told = leg.altitude.map(|told| match told {
                LegAltitude::At(ft) => AltitudeLimit::At(ft.get()),
                LegAltitude::AtOrAbove(ft) => AltitudeLimit::AtOrAbove(ft.get()),
                LegAltitude::AtOrBelow(ft) => AltitudeLimit::AtOrBelow(ft.get()),
                LegAltitude::Between(low, high) => AltitudeLimit::Between(low.get(), high.get()),
            });
            assert_eq!(told, limit);
            assert_eq!(leg.safe, None, "nobody wants to see it");
            seen.extend(told);
        }
        planning.touch(Touch::Drag(1));
    }
    // The runway is crossed at a height, and what lies before it above one.
    let is_exact = |limit: &AltitudeLimit| matches!(limit, AltitudeLimit::At(_));
    assert!(seen.iter().any(is_exact) && !seen.iter().all(is_exact));
}

/// Sec. 18.1, for each leg by itself.
#[test]
fn a_leg_has_the_height_that_clears_everything_along_it() {
    let columns = [PlanColumn::DesiredTrack, PlanColumn::SafeAltitude];
    let mut planning = Planning::showing(&["KTST", "CHARL"], columns);
    // The plan ends far in the north, where a mountain stands. The page is opened anew, and the
    // unit asks again.
    planning.touch(Touch::Back);
    let mut end = planning.world.named("KFAR", planning.at()).remove(0);
    end.at = end.at.moved(0.0, 60.0);
    let square = [end.at.lat_deg, end.at.lon_deg].map(|deg| deg.floor() as i16);
    let mut squares = planning.world.grid.iter_mut();
    squares.find(|(corner, _)| *corner == square).unwrap().1 = 9_000.0;
    let insert = PlanCommand::Edit(PlanEdit::Insert(2, end.into()));
    planning.display(insert).unwrap();
    planning.touch(Touch::Home(HomeKey::FlightPlan));
    let active = planning.flown().active_index().unwrap();
    let place = |planning: &Planning, place: usize| {
        let leg = &planning.flown().plan.legs[place];
        PlanLeg::place(leg).unwrap()
    };
    let told = planning.legs();
    assert_eq!(told.len(), 3);
    let mut heights = Vec::new();
    for leg in &told {
        let from = match leg.place {
            nth if nth < active => {
                assert_eq!(leg.safe, None);
                continue;
            }
            nth if nth == active => planning.at(),
            nth => place(&planning, nth - 1),
        };
        let to = place(&planning, leg.place);
        let wanted = SafeAltitudes::from(from, Some(to), &planning.world).route_ft;
        assert_eq!(leg.safe.unwrap().get(), wanted.unwrap());
        assert_eq!(leg.altitude, None, "nobody wants to see it");
        heights.push(wanted.unwrap());
    }
    assert_ne!(
        heights.first(),
        heights.last(),
        "the test sees no difference"
    );
    // They are kept: a database without anything is not asked.
    let again = |planning: &mut Planning| {
        let unit = planning.bench.stack.navigator().unwrap();
        let told = planning
            .stations
            .legs(unit, &planning.bench.suite, &EmptyNavDb);
        told.map(|leg| leg.unwrap().safe)
    };
    let kept: Vec<_> = told.iter().map(|leg| leg.safe).collect();
    assert_eq!(again(&mut planning).to_vec(), kept);
    // The aircraft has flown on.
    let fix = planning.bench.readings.navigator.fix.as_mut().unwrap();
    fix.at = fix.at.moved(90.0, 0.2);
    planning.bench.step();
    let mut without = kept;
    without[active] = None;
    assert_eq!(again(&mut planning).to_vec(), without);
}

/// The way from the page of the unit to the figures of the display's plan and back.
#[test]
fn what_the_crew_chooses_at_the_navigator_stands_beside_the_points() {
    let mut planning = guided();
    planning.bench.told.navigator.clock_utc_s = Some(1_798_200_000.0);
    planning.step();
    // The page Default Navigation has the same two for the leg that is flown.
    let of_guidance = ["ETE", "ETA"].map(|name| planning.value(name).unwrap());
    planning.touch(Touch::Back);
    planning.touch(Touch::Home(HomeKey::FlightPlan));
    planning.plan(PlanTouch::Menu);
    planning.plan(PlanTouch::Key(PlanKey::DataFields));
    for (place, letters) in ["ETE", "ETA"].into_iter().enumerate() {
        planning.plan(PlanTouch::Column(ColumnTouch::Field(place)));
        let mut all = PlanColumn::ALL.iter();
        let nth = all.position(|column| column.letters() == letters);
        planning.touch(Touch::Choice(nth.unwrap()));
    }
    planning.touch(Touch::Back);
    planning.touch(Touch::Back);
    let active = planning.flown().active_index().unwrap();
    let line = planning.lines()[active];
    let [
        PlanValue::Duration(Some(enroute)),
        PlanValue::Time(Some(arrival)),
    ] = line.values
    else {
        panic!("{line:?}");
    };
    let beside = [FieldValue::Duration(enroute), FieldValue::Time(arrival)];
    assert_eq!(beside, of_guidance);
}
