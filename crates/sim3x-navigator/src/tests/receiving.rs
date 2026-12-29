use sim3x_lines::{Guidance, NavFault, NavSignal, Offset, SlopeOffset};

use super::*;

pub(super) fn ident(name: &str) -> StationIdent {
    StationIdent::new(name).unwrap()
}

pub(super) fn localizer(khz: u32, name: &str) -> NavSignal {
    NavSignal {
        channel: nav(khz),
        ident: Some(ident(name)),
        guidance: Guidance::Localizer {
            course: Direction::new(90.0).unwrap(),
            right: Offset::new(0.1).unwrap(),
            up: SlopeOffset::new(0.2).ok(),
        },
        distance: None,
    }
}

/// A unit that receives a localizer and has its receiver selected.
fn receiving() -> Bench {
    let mut bench = Bench::new();
    bench.press(Key::SmallKnob).unwrap();
    bench.inputs.nav_received = Some(localizer(110_300, "IABC"));
    bench.wait(STEP_S);
    bench
}

// NUN-014, NNV-002
#[test]
fn a_brief_press_of_the_volume_knob_lets_the_morse_code_through() {
    let mut bench = receiving();
    let morse = |bench: &Bench| bench.unit.nav_sound().unwrap().ident;
    assert_eq!((morse(&bench), bench.window().has_ident), (None, false));
    bench.press(Key::VolumeKnob).unwrap();
    assert_eq!(morse(&bench), Some(ident("IABC")));
    assert!(bench.window().has_ident && !bench.window().has_open_squelch);
    bench.inputs.nav_received = None;
    bench.wait(STEP_S);
    assert_eq!(morse(&bench), None);
    bench.press(Key::VolumeKnob).unwrap();
    assert!(!bench.window().has_ident);
}

// NNV-003, NNV-005
#[test]
fn the_name_of_a_station_stands_there_once_its_code_was_received() {
    let mut bench = receiving();
    bench.wait(4.75);
    assert_eq!(bench.window().decoded, None);
    let told = bench.unit.state().unwrap().nav.signal.unwrap();
    assert_eq!(told.ident, None);
    bench.wait(STEP_S);
    assert_eq!(bench.window().decoded, Some(ident("IABC")));
    let told = bench.unit.state().unwrap().nav.signal.unwrap();
    assert_eq!(told.ident, Some(ident("IABC")));
    let mut speech = bench;
    speech.press(Key::SmallKnob).unwrap();
    assert_eq!(speech.window().side, Side::Com);
    assert_eq!(speech.window().decoded, None);
    bench.inputs.nav_received = Some(localizer(110_300, "IXYZ"));
    bench.wait(STEP_S);
    assert_eq!(bench.window().decoded, None);
    bench.inputs.nav_received = Some(NavSignal {
        ident: None,
        ..localizer(110_300, "IXYZ")
    });
    bench.wait(20.0);
    assert_eq!(bench.window().decoded, None);
}

#[test]
fn a_signal_from_before_the_receiver_was_tuned_elsewhere_is_not_used() {
    let mut bench = receiving();
    bench.wait(10.0);
    bench.touch(Touch::ActiveWindow).unwrap();
    assert_eq!(bench.unit.state().unwrap().nav.signal, None);
    assert_eq!(bench.window().decoded, None);
}

// NFL-003 to NFL-006
#[test]
fn receivers_fail_one_by_one() {
    let mut bench = receiving();
    bench.inputs.faults.glideslope.is_silent = true;
    bench.wait(STEP_S);
    let state = bench.unit.state().unwrap().nav;
    assert_eq!(state.fault, Some(NavFault::GlideslopeFailed));
    let guidance = state.signal.unwrap().guidance;
    assert!(matches!(guidance, Guidance::Localizer { up: None, .. }));
    bench.touch(Touch::StandbyWindow).unwrap();
    bench.inputs.faults.nav.is_silent = true;
    bench.wait(STEP_S);
    let state = bench.unit.state().unwrap();
    assert_eq!(
        (state.nav.fault, state.nav.signal),
        (Some(NavFault::Failed), None)
    );
    assert!(bench.is_home() && bench.window().is_failed);
    assert_eq!(bench.touch(Touch::StandbyWindow), Err(Refused::UnitFailed));
    assert_eq!(bench.press(Key::VolumeKnob), Err(Refused::UnitFailed));
    assert_eq!(bench.unit.nav_sound(), None);
    assert_eq!(state.com.fault, None);
    assert_eq!(bench.unit.navigation(), Some(Navigation::Working));
}

#[test]
fn a_receiver_that_only_needs_service_goes_on() {
    let mut bench = receiving();
    bench.inputs.faults.glideslope.needs_service = true;
    bench.wait(STEP_S);
    let fault = |bench: &Bench| bench.unit.state().unwrap().nav.fault;
    assert_eq!(fault(&bench), Some(NavFault::GlideslopeNeedsService));
    bench.inputs.faults.nav.needs_service = true;
    bench.wait(STEP_S);
    assert_eq!(fault(&bench), Some(NavFault::NeedsService));
    assert!(bench.unit.state().unwrap().nav.signal.is_some());
}

// NFL-007
#[test]
fn without_satellites_both_radios_go_on() {
    let mut bench = receiving();
    bench.inputs.faults.satellites.is_silent = true;
    bench.wait(STEP_S);
    let state = bench.unit.state().unwrap();
    assert!(state.com.fault.is_none() && state.nav.signal.is_some());
}

// NNV-004, NTN-041 to NTN-044
#[test]
fn the_nearest_station_of_the_database_stands_under_each_frequency() {
    let mut bench = receiving();
    let found = |frequency, name| Found {
        frequency,
        station: ident(name),
        kind: Text::new("TWR").unwrap(),
        has_others: true,
    };
    let [active, standby] = [nav(110_300), nav(113_000)].map(Frequency::Nav);
    let asked = bench.unit.looks_up().unwrap();
    assert!(asked.contains(&active) && asked.contains(&standby));
    bench.inputs.found = [Some(found(active, "KAAA")), None, None, None];
    bench.wait(STEP_S);
    let stations = |bench: &Bench| {
        let shown = bench.window().stations;
        [shown.active, shown.standby].map(|found| found.map(|found| found.station))
    };
    assert_eq!(stations(&bench), [Some(ident("KAAA")), None]);
    assert!(bench.window().stations.active.unwrap().has_others);
    assert_eq!(bench.window().decoded, None, "that comes from the receiver");
    bench.inputs.found = [
        Some(found(active, "KBBB")),
        Some(found(standby, "KCCC")),
        None,
        None,
    ];
    bench.wait(STEP_S);
    assert_eq!(stations(&bench), [Some(ident("KBBB")), Some(ident("KCCC"))]);
    bench.inputs.faults.satellites.is_silent = true;
    bench.wait(STEP_S);
    assert_eq!(stations(&bench), [None, None]);
    assert_eq!(bench.unit.looks_up(), None);
}
