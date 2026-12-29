mod controls;

use sim3x_lines::{
    Direction, Guidance, Miles, NavFault, NavRequest, NavSignal, NavState, Offset, Radio,
    RadioRequest, SlopeOffset, StationIdent,
};

use super::*;

fn state(bench: &Bench) -> NavState {
    bench.radio.state().unwrap().nav
}

fn ident(name: &str) -> StationIdent {
    StationIdent::new(name).unwrap()
}

/// A range on `khz` that calls itself UBG, with the aircraft on `radial`.
fn range(khz: u32, radial: f64) -> NavSignal {
    NavSignal {
        channel: nav(khz),
        ident: Some(ident("UBG")),
        guidance: Guidance::Vor {
            radial: Direction::new(radial).unwrap(),
        },
        distance: None,
    }
}

/// A localizer on `khz` with the aircraft on its beam and on its glide slope.
fn localizer(khz: u32) -> NavSignal {
    NavSignal {
        channel: nav(khz),
        ident: Some(ident("ISLE")),
        guidance: Guidance::Localizer {
            course: Direction::new(312.0).unwrap(),
            right: Offset::new(0.0).unwrap(),
            up: SlopeOffset::new(0.0).ok(),
        },
        distance: None,
    }
}

/// The station on `khz` by database and position, 26.6 miles away.
fn known(khz: u32) -> KnownStation {
    KnownStation {
        channel: nav(khz),
        distance: Miles::new(26.6).unwrap(),
    }
}

/// Tells the unit of that station.
fn tell(bench: &mut Bench, khz: u32) {
    bench.inputs.known = Some(known(khz));
    bench.inputs.has_position = true;
    let [active, _] = &mut bench.inputs.labels.nav;
    *active = Some(Named {
        channel: nav(khz),
        label: called("CVO VOR"),
    });
    bench.wait(STEP_S);
}

fn called(name: &str) -> Text<LABEL> {
    Text::new(name).unwrap()
}

/// A unit that shows `vor_info`, with these channels for navigation, on the display's line.
fn tuned(active: u32, standby: u32, vor_info: VorInfo) -> Bench {
    let mut memory = Memory { vor_info, ..kept() };
    memory.nav.channels = pair(nav(active), nav(standby));
    let setup = Setup {
        hears_display: true,
        ..Setup::default()
    };
    Bench::of(memory, setup)
}

/// The same with a station on the active channel.
fn receiving(signal: NavSignal, vor_info: VorInfo) -> Bench {
    let mut bench = tuned(signal.channel.khz(), 115_400, vor_info);
    bench.inputs.nav_active = Some(signal);
    bench.wait(STEP_S);
    bench
}

/// What stands beside the active channel: degrees, colour and mark.
fn bearing(bench: &Bench) -> (Option<u16>, Ink, &'static str) {
    let shown = bench.nav_view().bearing.unwrap();
    (shown.degrees, shown.ink, shown.mark)
}

/// The name of the station on the screen, with its colour.
fn name(bench: &Bench) -> Option<(Text<LABEL>, Ink)> {
    bench.nav_view().name.map(|name| (name.value, name.ink))
}

/// Gives the knob to navigation.
fn select(bench: &mut Bench) {
    bench.press(Key::DoubleKnob).unwrap();
    assert_eq!(bench.names(), ["Find NAV", "NAV VOL"]);
}

/// Opens the volume for navigation.
fn open_volume(bench: &mut Bench) {
    bench.press(Key::LowerSoft).unwrap();
    assert_eq!(bench.double(), ["NAV VOL", "", "Push ID"]);
}

// RNV-011, RNV-033
#[test]
fn a_range_and_a_localizer_with_its_glide_slope_go_to_the_display() {
    for signal in [range(117_400, 0.0), localizer(110_300)] {
        let bench = receiving(signal, VorInfo::Off);
        let given = state(&bench).signal.unwrap();
        assert_eq!(
            (given.channel, given.guidance),
            (signal.channel, signal.guidance)
        );
    }
    let bench = tuned(117_400, 115_400, VorInfo::Off);
    assert_eq!(
        state(&bench).signal,
        None,
        "nothing received is no needle in the middle"
    );
}

// RNV-012, RNV-013, RNV-015, RSC-010
#[test]
fn the_name_of_the_station_is_there_when_it_was_sent_once() {
    let mut bench = receiving(range(117_400, 10.0), VorInfo::Off);
    bench.wait(4.75);
    assert_eq!(
        (name(&bench), state(&bench).signal.unwrap().ident),
        (None, None)
    );
    bench.wait(STEP_S);
    assert_eq!(name(&bench), Some((called("UBG"), Ink::Green)));
    assert_eq!(state(&bench).signal.unwrap().ident, Some(ident("UBG")));
    // Without the station it is gone, and then it takes as long again.
    bench.inputs.nav_active = None;
    bench.wait(STEP_S);
    assert_eq!(name(&bench), None);
    bench.inputs.nav_active = Some(range(117_400, 10.0));
    bench.wait(5.0);
    assert_eq!(name(&bench), None);
    bench.wait(STEP_S);
    assert_eq!(name(&bench), Some((called("UBG"), Ink::Green)));
}

// RNV-013
#[test]
fn another_station_on_the_same_channel_is_decoded_anew() {
    let mut bench = receiving(range(117_400, 10.0), VorInfo::Off);
    bench.wait(5.0);
    let other = NavSignal {
        ident: Some(ident("ABC")),
        ..range(117_400, 10.0)
    };
    bench.inputs.nav_active = Some(other);
    bench.wait(5.0);
    assert_eq!(name(&bench), None);
    bench.wait(STEP_S);
    assert_eq!(name(&bench), Some((called("ABC"), Ink::Green)));
}

// RNV-014, RNV-015, RNV-017, RSC-011
#[test]
fn a_decoded_name_goes_before_the_white_one_of_the_database() {
    let mut bench = receiving(range(117_400, 10.0), VorInfo::Off);
    assert_eq!(name(&bench), None, "without position and database");
    tell(&mut bench, 117_400);
    assert_eq!(name(&bench), Some((called("CVO VOR"), Ink::White)));
    bench.wait(5.0);
    assert_eq!(name(&bench), Some((called("UBG"), Ink::Green)));
}

#[test]
fn what_belongs_to_another_channel_is_not_shown_for_the_new_one() {
    let mut bench = receiving(range(117_400, 10.0), VorInfo::To);
    tell(&mut bench, 117_400);
    bench.wait(5.0);
    select(&mut bench);
    bench.press(Key::Transfer).unwrap();
    let view = bench.nav_view();
    assert_eq!((view.name, view.distance), (None, None));
    assert_eq!(bearing(&bench).0, None);
    assert_eq!(state(&bench).signal, None);
}

/// A unit that listens to the range in its standby as well.
fn monitoring() -> Bench {
    let mut bench = receiving(range(117_400, 341.0), VorInfo::From);
    bench.inputs.nav_standby = Some(range(115_400, 9.0));
    bench.wait(5.0);
    select(&mut bench);
    bench.press(Key::Monitor).unwrap();
    bench
}

fn standby_radial(bench: &Bench) -> Option<Bearing> {
    match bench.nav_view().lower {
        Lower::Standby { radial, .. } => radial,
        other => panic!("{other:?}"),
    }
}

// RNV-018, RNV-019
#[test]
fn a_range_in_the_standby_is_listened_to_and_its_radial_is_shown() {
    let mut bench = monitoring();
    assert_eq!(
        bench.radio.tuning().unwrap().nav_standby,
        Some(nav(115_400))
    );
    let radial = standby_radial(&bench).unwrap();
    assert_eq!(
        (radial.degrees, radial.mark, radial.ink),
        (Some(9), "FR", Ink::Green)
    );
    assert!(!bench.radio.state().unwrap().com.monitoring);
    assert!(state(&bench).monitoring);
    bench.inputs.nav_standby = None;
    bench.wait(STEP_S);
    let radial = standby_radial(&bench).unwrap();
    assert_eq!((radial.degrees, radial.ink), (None, Ink::Grey));
    bench.press(Key::Monitor).unwrap();
    assert_eq!(standby_radial(&bench), None);
    assert_eq!(bench.radio.tuning().unwrap().nav_standby, None);
    assert!(!state(&bench).monitoring);
}

// RNV-020, RSC-015
#[test]
fn meanwhile_the_active_station_has_no_name_and_the_sign_is_grey_and_struck() {
    let mut bench = receiving(range(117_400, 341.0), VorInfo::From);
    bench.wait(5.0);
    assert_eq!(name(&bench), Some((called("UBG"), Ink::Green)));
    bench = monitoring();
    let sign = bench.nav_view().ident_sign.unwrap();
    assert_eq!(
        (sign.letters, sign.ink, sign.is_struck),
        ("ID", Ink::Grey, true)
    );
    assert_eq!(
        (name(&bench), state(&bench).signal.unwrap().ident),
        (None, None)
    );
    bench.press(Key::Monitor).unwrap();
    assert_eq!(bench.nav_view().ident_sign, None);
}

// RNV-021
#[test]
fn a_localizer_in_the_standby_is_not_listened_to() {
    let mut bench = tuned(117_400, 110_300, VorInfo::Off);
    select(&mut bench);
    let before = bench.radio.view();
    assert_eq!(bench.press(Key::Monitor), Err(Refused::KeyInhibited));
    assert_eq!(bench.radio.view(), before);
    // Nor when it comes there afterwards, by the knob, the key or the line.
    let localizer = NavRequest::Standby(nav(111_950));
    let ways = [
        Action::Outer(-5),
        Action::Ask(RadioRequest::Nav(Radio::Second, localizer)),
    ];
    for way in ways {
        let mut bench = tuned(110_300, 115_300, VorInfo::Off);
        select(&mut bench);
        bench.press(Key::Monitor).unwrap();
        assert!(standby_radial(&bench).is_some());
        bench.act(way).unwrap();
        assert_eq!(standby_radial(&bench), None, "{way:?}");
    }
    let mut bench = tuned(110_300, 115_300, VorInfo::Off);
    select(&mut bench);
    bench.press(Key::Monitor).unwrap();
    bench.press(Key::Transfer).unwrap();
    assert_eq!(standby_radial(&bench), None);
}

// RNV-022
#[test]
fn meanwhile_the_guidance_of_the_active_station_goes_on() {
    let bench = monitoring();
    let guidance = state(&bench).signal.unwrap().guidance;
    assert_eq!(guidance, range(117_400, 341.0).guidance);
    assert_eq!(bearing(&bench), (Some(341), Ink::Green, "FR"));
    let mut bench = tuned(110_300, 115_400, VorInfo::Off);
    bench.inputs.nav_active = Some(localizer(110_300));
    bench.wait(STEP_S);
    select(&mut bench);
    bench.press(Key::Monitor).unwrap();
    let guidance = state(&bench).signal.unwrap().guidance;
    assert_eq!(
        guidance,
        localizer(110_300).guidance,
        "with its glide slope"
    );
}

// RNV-023, RNV-024, RSC-010
#[test]
fn the_radial_or_the_bearing_against_it_stands_beside_the_active_channel() {
    for (radial, from, to) in [
        (3.0, 3, 183),
        (0.0, 360, 180),
        (360.0, 360, 180),
        (180.0, 180, 360),
        (359.6, 360, 180),
        (0.6, 1, 181),
        (270.4, 270, 90),
    ] {
        let shown = [VorInfo::From, VorInfo::To]
            .map(|info| bearing(&receiving(range(117_400, radial), info)));
        let expected = [(Some(from), Ink::Green, "FR"), (Some(to), Ink::Green, "TO")];
        assert_eq!(shown, expected, "{radial}");
    }
    let off = receiving(range(117_400, 3.0), VorInfo::Off).nav_view();
    assert_eq!((off.bearing, off.distance), (None, None));
}

// RNV-025, RGP-003, RGP-005
#[test]
fn without_a_position_radial_and_name_come_from_the_receiver_and_there_is_no_distance() {
    let mut bench = receiving(range(117_400, 3.0), VorInfo::From);
    bench.wait(5.0);
    assert_eq!(bearing(&bench).0, Some(3));
    assert_eq!(name(&bench), Some((called("UBG"), Ink::Green)));
    assert_eq!(bench.nav_view().distance, None);
}

// RNV-026, RSC-012
#[test]
fn the_distance_of_the_database_stands_there_in_magenta_and_zero_is_one() {
    let mut bench = receiving(range(117_400, 3.0), VorInfo::To);
    for miles in [26.6, 0.0] {
        bench.inputs.known = Some(KnownStation {
            distance: Miles::new(miles).unwrap(),
            ..known(117_400)
        });
        bench.wait(STEP_S);
        let distance = bench.nav_view().distance.unwrap();
        assert_eq!((distance.value.number, distance.ink), (miles, Ink::Magenta));
    }
}

// RNV-027
#[test]
fn a_localizer_has_no_distance() {
    let mut bench = receiving(localizer(110_300), VorInfo::To);
    tell(&mut bench, 110_300);
    assert_eq!(bench.nav_view().distance, None);
    assert_eq!(name(&bench), Some((called("CVO VOR"), Ink::White)));
}

// RNV-028, RSC-015
#[test]
fn without_a_signal_there_are_grey_dashes_and_not_a_radial_of_zero() {
    let mut bench = receiving(range(117_400, 0.0), VorInfo::To);
    assert_eq!(bearing(&bench), (Some(180), Ink::Green, "TO"));
    bench.inputs.nav_active = None;
    bench.wait(STEP_S);
    assert_eq!(bearing(&bench), (None, Ink::Grey, "TO"));
}

// RNV-029, RNV-030
#[test]
fn the_controls_of_a_failed_receiver_do_nothing_and_speech_goes_on() {
    let mut bench = receiving(range(117_400, 3.0), VorInfo::To);
    bench.wait(5.0);
    bench.inputs.nav_failed = true;
    bench.wait(STEP_S);
    let before = bench.radio.memory();
    assert_eq!(
        (state(&bench).signal, state(&bench).fault),
        (None, Some(NavFault::Failed))
    );
    assert_eq!(bench.radio.nav_sound(), None);
    assert_eq!((bearing(&bench).0, name(&bench)), (None, None));
    select(&mut bench);
    let refused = Err(Refused::UnitFailed);
    for action in [Action::Outer(1), Action::Inner(1)] {
        assert_eq!(bench.act(action), refused, "{action:?}");
    }
    for key in [Key::Transfer, Key::Monitor] {
        assert_eq!(bench.press(key), refused, "{key:?}");
    }
    let swap = RadioRequest::Nav(Radio::Second, NavRequest::Swap);
    assert_eq!(bench.act(Action::Ask(swap)), refused);
    open_volume(&mut bench);
    assert_eq!(bench.act(Action::Inner(1)), refused);
    assert_eq!(bench.press(Key::DoubleKnob), refused);
    assert_eq!(bench.radio.memory(), before);
    bench.press(Key::LowerSoft).unwrap();
    bench.press(Key::Transfer).unwrap();
    assert_eq!(bench.com(), [121_900, 119_100]);
    assert_eq!(bench.radio.state().unwrap().com.fault, None);
}

// RNV-031
#[test]
fn a_unit_for_distances_is_tuned_along_only_where_there_is_one() {
    assert_eq!(Bench::new().radio.tuning().unwrap().distance, None);
    let setup = Setup {
        tunes_distance: true,
        ..Setup::default()
    };
    let mut bench = Bench::of(kept(), setup);
    let distance = |bench: &Bench| bench.radio.tuning().unwrap().distance;
    assert_eq!(distance(&bench), Some(nav(117_400)));
    select(&mut bench);
    bench.press(Key::Transfer).unwrap();
    assert_eq!(distance(&bench), Some(nav(115_400)));
}

// RNV-032, for navigation
#[test]
fn the_display_can_tune_navigation_over_the_line() {
    let mut bench = Bench::on_line();
    let quiet = Volume::new(0.1).unwrap();
    for request in [
        NavRequest::Active(nav(108_000)),
        NavRequest::Standby(nav(117_950)),
        NavRequest::Volume(quiet),
    ] {
        let ask = RadioRequest::Nav(Radio::Second, request);
        assert_eq!(bench.act(Action::Ask(ask)), Ok(()), "{request:?}");
    }
    assert_eq!(bench.nav(), [108_000, 117_950]);
    assert_eq!(state(&bench).volume, quiet);
    let swap = RadioRequest::Nav(Radio::Second, NavRequest::Swap);
    bench.act(Action::Ask(swap)).unwrap();
    assert_eq!(bench.nav(), [117_950, 108_000]);
    assert_eq!(bench.com(), [119_100, 121_900]);
}

// RME-008 and what is not kept
#[test]
fn after_a_start_the_volume_is_as_it_was_and_the_morse_code_is_off() {
    let mut bench = receiving(range(117_400, 3.0), VorInfo::To);
    open_volume(&mut bench);
    bench.act(Action::Outer(3)).unwrap();
    bench.press(Key::DoubleKnob).unwrap();
    bench.lose_supply(1.0);
    assert_eq!(state(&bench).volume, Volume::new(0.7).unwrap());
    assert_eq!(bench.nav_view().ident_sign, None);
    assert_eq!(name(&bench), None, "it is decoded anew");
}
