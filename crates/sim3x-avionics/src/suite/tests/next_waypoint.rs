//! The alarm of the next waypoint by time.

use super::*;
use crate::command::Setting;
use crate::suite::fms::PlanEdit;
use crate::suite::settings::NextWaypointAlarm;
use alloc::boxed::Box;

#[test]
fn the_next_waypoint_is_told_of_as_many_seconds_before_it_as_were_chosen() {
    for seconds in [30_u16, 60] {
        let mut flier = Flier::at(270.0, 25.0, 90.0);
        let near = |ident, course, nm| point(ident, PointKind::Fix, course, nm);
        for (index, at) in [near("BRAVO", 270.0, 20.0), near("NORTH", 0.0, 20.0)]
            .into_iter()
            .enumerate()
        {
            let insert = PlanEdit::Insert(index, Box::new(at));
            flier.send(Command::Plan(PlanCommand::Edit(insert)));
        }
        flier.send(Command::Plan(PlanCommand::ActivateLeg(0)));
        let mut alarms = flier.suite.settings.alarms;
        alarms.next_waypoint = NextWaypointAlarm::Time(seconds);
        flier.send(Command::Set(Setting::Alarms(alarms)));
        assert!(flier.fly_until(300.0, |f| told(&f.suite, "Next DTK")));
        let knots = flier.suite.sensed.gps.unwrap().ground_speed_kt;
        let miles = flier.at.distance_nm(FIELD.moved(270.0, 20.0));
        let before_s = miles / knots * 3_600.0;
        assert!((before_s - f64::from(seconds)).abs() < 0.5, "{before_s}");
    }
}
