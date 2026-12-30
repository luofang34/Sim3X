//! The key of the simulator's own autopilot, pressed while that of the avionics flies.

use super::*;

impl Bench {
    /// What there is after a second with the simulator's own autopilot on or off: whether ours
    /// flies, whether it alerts, and how often the other was turned off.
    fn after(&mut self, rival: bool) -> (bool, bool, u32) {
        self.rival = rival;
        self.fly(1.0);
        let afcs = &self.host.suite().afcs;
        let alerts = afcs.disconnected().is_some_and(|how| !how.by_itself);
        (afcs.is_engaged(), alerts, self.fake.0.borrow().turned_off)
    }
}

#[test]
fn the_key_disconnects_ours_and_its_next_press_is_the_simulators() {
    let mut bench = Bench::engaged();
    assert_eq!(bench.after(true), (false, true, 1));
    assert_eq!(bench.controls(), [true, false], "the pilot has them");
    assert_eq!(bench.after(false), (false, true, 1));
    let (flies, _, turned_off) = bench.after(true);
    assert_eq!((flies, turned_off), (false, 1), "it stays on");
    assert_eq!(bench.controls(), [true, false]);
}

/// The records of a pause are not flown, so the press is only seen after it.
#[test]
fn a_press_in_a_pause_counts_when_the_flight_goes_on() {
    let mut bench = Bench::engaged();
    for _ in 0..10 {
        bench.hear(Heard::Paused);
    }
    assert!(bench.host.suite().afcs.is_engaged());
    assert_eq!(bench.after(true), (false, true, 1));
}

#[test]
fn a_simulators_autopilot_that_was_on_before_ours_is_no_press() {
    let mut bench = Bench::new();
    bench.rival = true;
    bench.fly(11.0);
    bench.command(Command::Afcs(AfcsKey::Autopilot));
    assert_eq!(bench.after(true), (true, false, 0));
}

/// It cannot take the key of the cockpit, which would else do nothing.
#[test]
fn a_tablet_alone_changes_nothing_of_that() {
    let mut bench = Bench::engaged();
    let address = bench.host.panel_address();
    let station = Station::<Received, CrewAction>::connect_blocking(address, PROTOCOL, AT_LAST);
    let began = Instant::now();
    while !bench.host.link.has_stations() {
        assert!(began.elapsed() < AT_LAST, "the tablet never came");
        bench.host.step_blocking(bench.now).unwrap();
    }
    assert_eq!(bench.after(true), (false, true, 1));
    drop(station.unwrap());
}
