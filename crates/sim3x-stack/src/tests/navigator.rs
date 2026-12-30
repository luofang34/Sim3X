//! The navigator with the first radio, and the display.

use alloc::vec::Vec;

use sim3x_avionics::sensed::failures::NavigatorFailure;
use sim3x_avionics::sensed::units::{ComFault, NavFault};
use sim3x_avionics::sensed::{NavigatorLink, Reception, Satellite};
use sim3x_lines::{Latitude, Longitude, Seconds};
use sim3x_navigator::{Action as Work, Key as Pressed, Knob, Setup, SkyAsked, Touch};

use super::*;
use crate::ToNavigator;

const COM1: TunerId = TunerId::Com(0);
const NAV1: TunerId = TunerId::Nav(0);
const GUARD_KHZ: u32 = 121_500;

/// An aircraft whose navigator is a unit too.
fn bench() -> Bench {
    Bench::fitted(&Fitting {
        navigator: Some(Setup::default()),
        ..n642sp()
    })
}

impl Bench {
    /// The hand works the navigator.
    fn steer(&mut self, action: Work) {
        self.stack.navigator_mut().unwrap().act(action).unwrap();
    }

    /// The small knob is pressed briefly, by which the other radio gets the knobs.
    fn take_other_radio(&mut self) {
        self.steer(Work::Down(Pressed::SmallKnob));
        self.steer(Work::Up(Pressed::SmallKnob));
    }

    /// The crew goes through the start pages of the navigator.
    fn go_on(&mut self) {
        for touch in [Touch::Anywhere, Touch::Continue, Touch::Continue] {
            self.steer(Work::Touch(touch));
        }
    }

    /// What the display has in use and waiting on the first radio.
    fn first(&self) -> [u32; 4] {
        let ([com, _], [nav, _]) = (&self.suite.radios.com, &self.suite.radios.nav);
        [
            com.active_khz,
            com.standby_khz,
            nav.active_khz,
            nav.standby_khz,
        ]
    }

    /// What it is on itself.
    fn aboard(&self) -> [u32; 4] {
        let radios = self.stack.navigator().unwrap().memory().radios;
        let (com, nav) = (radios.com.channels, radios.nav.channels);
        [
            com.active.khz(),
            com.standby.khz(),
            nav.active.khz(),
            nav.standby.khz(),
        ]
    }

    fn first_listens(&self) -> Listening {
        self.stack.listening(Radio::First, &self.suite.radios)
    }
}

#[test]
fn what_is_tuned_on_the_navigator_stands_on_the_display_after_the_same_step() {
    let mut bench = bench();
    let before = bench.first();
    assert_eq!(bench.aboard(), before);
    bench.steer(Work::Turn(Knob::Large, 2));
    bench.take_other_radio();
    bench.steer(Work::Turn(Knob::Large, 1));
    bench.step();
    let after = bench.first();
    assert_eq!(after, bench.aboard());
    assert_eq!([after[0], after[2]], [before[0], before[2]]);
    assert!(after[1] != before[1] && after[3] != before[3]);
    bench.steer(Work::Touch(Touch::ActiveWindow));
    bench.step();
    assert_eq!(bench.first()[2], after[3]);
    assert_eq!(bench.first_listens().nav_khz, after[3]);
    assert_eq!(bench.shown(), bench.tuned(), "the second is left alone");
}

#[test]
fn what_is_asked_at_the_display_the_navigator_does() {
    let mut bench = bench();
    let second = bench.tuned();
    for command in [
        RadioCommand::Active(COM1, 124_700),
        RadioCommand::Standby(NAV1, 111_700),
        RadioCommand::Swap(NAV1),
        RadioCommand::Volume(COM1, 0.25),
    ] {
        assert_eq!(bench.ask(command), Ok(()));
        assert_eq!(bench.first(), bench.aboard(), "without a step in between");
    }
    assert_eq!([bench.first()[0], bench.first()[2]], [124_700, 111_700]);
    assert_eq!(bench.first_listens().com_khz, 124_700);
    bench.step();
    let radios = bench.stack.navigator().unwrap().memory().radios;
    assert_eq!(radios.com.volume.get(), 0.25);
    assert_eq!(bench.suite.radios.com[0].volume, 0.25);
    assert_eq!(bench.tuned(), second);
}

/// Its box is there from the beginning and crossed out: the display is set up for a navigator,
/// whether it speaks or not.
#[test]
fn a_dark_navigator_takes_its_radios_its_guidance_and_its_position_away() {
    for by_failure in [false, true] {
        let mut bench = bench();
        let before = bench.first();
        if by_failure {
            let lost = Failure::Navigator(NavigatorFailure::Lost);
            bench.failures.fail(lost);
        } else {
            bench.told.feeds.navigator = DEAD;
        }
        bench.wait(1.0);
        let sensed = &bench.suite.sensed;
        assert_eq!(sensed.units.com, [Some(ComFault::Silent), None]);
        assert_eq!(sensed.units.nav, [Some(NavFault::Silent), None]);
        assert_eq!(sensed.navigator.link, NavigatorLink::Silent);
        assert_eq!(sensed.navigator.fix, None);
        assert!(
            sensed.gps.is_some(),
            "the display has a receiver of its own"
        );
        assert!(bench.stack.navigator().unwrap().screen().is_none());
        let swap = RadioCommand::Swap(COM1);
        assert_eq!(bench.ask(swap), Err(Refusal::UnitSilent));
        assert_eq!(bench.first(), before);
        // Its radio for speech has a supply of its own and goes to the emergency frequency.
        assert_eq!(bench.first_listens().com_khz, GUARD_KHZ);
    }
}

#[test]
fn a_navigator_that_is_dark_from_the_beginning_is_crossed_out_too() {
    let mut bench = bench();
    bench.go_dark(1.0);
    bench.told.feeds.navigator = DEAD;
    bench.told.feeds.navigator_com = DEAD;
    bench.step();
    let units = &bench.suite.sensed.units;
    assert_eq!(units.com[0], Some(ComFault::Silent));
    assert_eq!(units.nav[0], Some(NavFault::Silent));
}

#[test]
fn the_radio_for_speech_fails_alone_behind_its_own_breaker() {
    for by_failure in [false, true] {
        let mut bench = bench();
        let before = bench.first();
        if by_failure {
            bench.failures.fail(Failure::Com(1, ComFault::Silent));
        } else {
            bench.told.feeds.navigator_com = DEAD;
        }
        bench.wait(1.0);
        let sensed = &bench.suite.sensed;
        assert_eq!(sensed.units.com[0], Some(ComFault::Silent));
        assert_eq!(sensed.units.nav[0], None);
        assert_eq!(sensed.navigator.link, NavigatorLink::Working);
        // The receiver for navigation is still heard, and still does what it is asked.
        assert_eq!(bench.ask(RadioCommand::Active(NAV1, 111_700)), Ok(()));
        bench.take_other_radio();
        bench.steer(Work::Turn(Knob::Large, 1));
        bench.step();
        let after = bench.first();
        assert_eq!((after[2], after[3]), (111_700, bench.aboard()[3]));
        assert_eq!([after[0], after[1]], [before[0], before[1]]);
    }
}

#[test]
fn a_broken_line_leaves_each_with_what_it_has_and_the_receivers_with_the_navigator() {
    let mut bench = bench();
    let before = bench.first();
    bench.failures.fail(Failure::RadioLine(1));
    bench.step();
    bench.steer(Work::Touch(Touch::ActiveWindow));
    bench.step();
    assert_eq!(bench.first(), before);
    assert_eq!(bench.aboard()[0], before[1]);
    assert_eq!(bench.first_listens().com_khz, before[1]);
    bench.failures.repair_all();
    bench.step();
    assert_eq!(bench.first(), bench.aboard());
}

/// A flight that begins in the air has a navigator that has long been on.
#[test]
fn a_navigator_with_power_from_the_beginning_has_no_start_pages() {
    let bench = bench();
    assert!(bench.stack.navigator().unwrap().is_started());
    let navigator = &bench.suite.sensed.navigator;
    assert_eq!(navigator.link, NavigatorLink::Working);
    assert_eq!(navigator.fix, bench.readings.navigator.fix);
    assert!(!navigator.message);
}

#[test]
fn a_navigator_that_starts_gives_nothing_to_fly_by_until_its_start_pages_are_over() {
    let mut bench = bench();
    assert_eq!(bench.ask(RadioCommand::Active(COM1, 124_700)), Ok(()));
    let before = bench.first();
    bench.told.feeds = Feeds::all(DEAD);
    bench.wait(1.0);
    bench.told.feeds = Feeds::all(LIVE);
    bench.wait(30.0);
    let sensed = &bench.suite.sensed;
    assert_eq!(sensed.navigator.link, NavigatorLink::Silent);
    assert!(sensed.navigator.fix.is_some(), "the transponder has it");
    assert_eq!([sensed.units.com[0], sensed.units.com[1]], [None; 2]);
    assert_eq!(bench.first(), before);
    bench.go_on();
    bench.step();
    let navigator = &bench.suite.sensed.navigator;
    assert_eq!(navigator.link, NavigatorLink::Working);
}

#[test]
fn the_first_radio_sends_with_the_talk_keys_that_lead_to_it() {
    let mut bench = bench();
    bench.told.talk[0] = [false, true];
    bench.step();
    assert_eq!(bench.suite.sensed.com_transmitting, [true, false]);
    bench.wait(36.0);
    let sensed = &bench.suite.sensed;
    assert_eq!(sensed.com_transmitting, [false; 2]);
    assert_eq!(sensed.units.com[0], Some(ComFault::PilotKeyStuck));
}

#[test]
fn a_message_that_nobody_has_read_is_told_to_the_display_until_it_is() {
    let mut bench = bench();
    bench.failures.fail(Failure::Nav(1, NavFault::Failed));
    bench.wait(1.0);
    assert!(bench.suite.sensed.navigator.message);
    bench.steer(Work::Touch(Touch::Messages));
    bench.step();
    assert!(!bench.suite.sensed.navigator.message);
}

#[test]
fn a_copy_of_the_navigator_goes_on_as_the_original_does() {
    let mut bench = bench();
    bench.steer(Work::Turn(Knob::Large, 2));
    bench.steer(Work::Down(Pressed::VolumeKnob));
    bench.wait(0.5);
    let mut copy = bench.clone();
    for bench in [&mut bench, &mut copy] {
        // It is held for long enough to tune the emergency frequency.
        bench.wait(2.0);
        bench.steer(Work::Up(Pressed::VolumeKnob));
        bench.step();
    }
    assert_eq!(bench.first()[0], GUARD_KHZ);
    assert_eq!(bench.stack, copy.stack);
    assert_eq!(bench.suite, copy.suite);
    assert_eq!(bench.stack.kept().navigator, copy.stack.kept().navigator);
}

/// A host may set the radios before the aircraft flies.
#[test]
fn a_command_before_the_first_step_is_done() {
    let suite = Suite::new(c172s("N12345"));
    let fitting = Fitting {
        navigator: Some(Setup::default()),
        ..n642sp()
    };
    let mut stack = Stack::new(&fitting, &Kept::default(), &suite.radios).unwrap();
    let mut suite = suite;
    for command in [
        RadioCommand::Active(NAV1, 111_700),
        RadioCommand::Active(COM1, 124_700),
        RadioCommand::Active(COM2, 124_800),
    ] {
        let command = Command::Radio(command);
        assert_eq!(
            suite.command_with(command, &World::default(), &mut stack),
            Ok(())
        );
    }
    let radios = stack.navigator().unwrap().memory().radios;
    assert_eq!(radios.nav.channels.active.khz(), 111_700);
    assert_eq!(radios.com.channels.active.khz(), 124_700);
    assert_eq!(suite.radios.nav[0].active_khz, 111_700);
}

/// Of the satellites over the place for which it asks, the unit is told where those stand from which
/// a receiver there would find its place.
#[test]
fn the_navigator_is_told_the_sky_for_which_it_asks() {
    let asked = SkyAsked {
        latitude: Latitude::new(10.0).unwrap(),
        longitude: Longitude::new(20.0).unwrap(),
        utc: Seconds::new(1e9).unwrap(),
    };
    let there = [
        (3, 80.0, Reception::Used),
        (5, 4.0, Reception::Ready),
        (9, 30.0, Reception::Used),
        (46, 40.0, Reception::Used),
    ];
    let there = there.map(|(prn, elevation_deg, reception)| Satellite {
        prn,
        elevation_deg,
        azimuth_deg: f32::from(prn) * 10.0,
        reception,
        ..Satellite::default()
    });
    let told = ToNavigator::default().predicting(asked, &there);
    let told = told.predicted.unwrap();
    assert_eq!(told.asked, asked);
    let seen = told.seen.into_iter().flatten();
    let seen: Vec<_> = seen.map(|at| [at.azimuth_deg, at.elevation_deg]).collect();
    assert_eq!(seen, [[30.0, 80.0], [90.0, 30.0]]);
}

#[test]
fn dead_reckoning_is_reported_to_the_display() {
    use sim3x_navigator::{Guidance, Leg, LegBegin, LegPoint, Sequence, Stop, Text, ToFrom};
    let name = |s: &str| Text::new(s).unwrap();
    let leg = Leg {
        begin: LegBegin::At(name("KSLE")),
        to: LegPoint {
            ident: name("KPDX"),
            fix: None,
            course: None,
        },
        next: None,
        sequence: Sequence::Runs(Some(Stop::Course)),
        guidance: Some(Guidance {
            phase: Text::new("ENR").unwrap(),
            track: sim3x_lines::Direction::new(360.0).unwrap(),
            needle: Some(0.0),
            across_nm: Some(0.0),
            to_from: Some(ToFrom::To),
            bearing: sim3x_lines::Direction::new(360.0).ok(),
            distance: sim3x_lines::Miles::new(25.0).ok(),
            enroute: sim3x_lines::Seconds::new(900.0).ok(),
            destination: None,
        }),
        hold: None,
    };
    let mut bench = bench();
    bench.told.navigator.leg = Some(leg);
    bench.step();
    assert!(!bench.suite.sensed.navigator.dead_reckoning);

    // Drop the GPS fix for >5 seconds while on the ENR leg.
    bench.readings.navigator.fix = None;
    bench.told.navigator.leg = Some(Leg {
        guidance: None,
        ..leg
    });
    bench.wait(6.0);
    assert!(bench.stack.navigator().unwrap().is_dead_reckoning());
    assert!(bench.suite.sensed.navigator.dead_reckoning);

    // Turning off power clears dead_reckoning on the display's readings.
    bench.told.feeds.navigator = DEAD;
    bench.wait(1.0);
    assert!(!bench.suite.sensed.navigator.dead_reckoning);
}
