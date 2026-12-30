//! When the switch on the yoke moves the pitch trim, and when the autopilot does by itself.

use super::*;
use crate::sensed::Sensed;

/// A fault, and whether it leaves the switch and the automatic trim dead.
type Case = (fn(&mut Sensed), [bool; 2]);

/// Level on the autopilot, then for a moment with `fault`.
fn flown_with(fault: fn(&mut Sensed)) -> Flier {
    let mut flier = Flier::at(270.0, 20.0, 90.0);
    press(&mut flier, AfcsKey::Autopilot);
    flier.fly(1.0);
    flier.fault = fault;
    flier.fly(0.1);
    flier
}

/// Whether the switch is dead, and the trim that the autopilot runs.
fn dead(flier: &Flier) -> [bool; 2] {
    let asked = flier.suite.afcs.servo_commands();
    [asked.trim_dead, asked.auto_trim_dead]
}

/// 190-02291-02, sections 3 and 7: a failed trim servo trims neither by the switch nor by
/// itself, and the ground only keeps the autopilot from trimming.
#[test]
fn a_failed_servo_stops_both_and_the_ground_only_the_automatic_trim() {
    let faults: [Case; 4] = [
        (|_| {}, [false, false]),
        (|sensed| sensed.servos.trim_failed = true, [true, true]),
        (|sensed| sensed.on_ground = true, [false, true]),
        (|sensed| sensed.attitude = None, [true, true]),
    ];
    for (case, (fault, wanted)) in faults.into_iter().enumerate() {
        let mut flier = flown_with(fault);
        assert_eq!(dead(&flier), wanted, "{case}");
        flier.fault = |_| {};
        flier.fly(0.1);
        assert_eq!(dead(&flier), [false, false], "{case}, and back");
    }
}

/// 190-02291-02, section 3.
#[test]
fn the_autopilot_flies_on_without_the_trim_servo_and_can_be_engaged_again() {
    let mut flier = flown_with(|sensed| sensed.servos.trim_failed = true);
    let flies = |flier: &Flier| {
        let afcs = &flier.suite.afcs;
        afcs.is_engaged() && afcs.servo_commands().follow.is_some()
    };
    assert!(flies(&flier) && flier.suite.afcs.disconnected().is_none());
    // The dead switch still disconnects.
    flier.servos.trim_switch = true;
    flier.fly(0.1);
    assert!(!flies(&flier));
    let told = flier.suite.afcs.disconnected();
    assert!(told.is_some_and(|how| !how.by_itself), "{told:?}");
    flier.servos.trim_switch = false;
    flier.fly(0.1);
    press(&mut flier, AfcsKey::Acknowledge);
    press(&mut flier, AfcsKey::Autopilot);
    flier.fly(0.1);
    assert!(flies(&flier));
    assert_eq!(dead(&flier), [true, true]);
}
