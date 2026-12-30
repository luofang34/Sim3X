//! The key of the simulator's own autopilot, which no panel in the cockpit has taken.

use super::*;

const MASTER: &str = "AUTOPILOT MASTER";

impl Together {
    fn press_own_key(&mut self) {
        self.msfs.variables.insert(MASTER.to_owned(), 1.0);
    }

    fn turned_off(&self) -> usize {
        let keys = self.msfs.keys.iter();
        keys.filter(|(name, _)| name == "AUTOPILOT_OFF").count()
    }
}

/// The device is a tablet: it shows the panel, and has nothing of the cockpit.
#[test]
fn the_key_takes_ours_off_and_then_belongs_to_the_simulator() {
    let mut together = Together::with_the_autopilot();
    together.press_own_key();
    together.fly(0.2);
    together.attend_until(|msfs| msfs.variables[MASTER] == 0.0);
    let afcs = &together.host.suite().afcs;
    assert!(
        !afcs.is_engaged() && afcs.disconnected().is_some(),
        "it alerts"
    );
    together.attend_until(|msfs| msfs.variables["AILERON POSITION"] == 0.0);

    let set = together.msfs.set;
    together.press_own_key();
    together.fly(2.0);
    assert_eq!(together.is(MASTER), 1.0, "it is the simulator's now");
    assert_eq!((together.turned_off(), together.msfs.set), (1, set));
}
