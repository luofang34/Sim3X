//! What of the units reaches the headsets. Their sound has wires of its own, so it goes by what a
//! unit does and not by what the display hears of it.

use sim3x_avionics::sensed::units::{ComFault, NavFault};
use sim3x_avionics::sensed::{NavGuidance, NavSignal, Word};
use sim3x_avionics::suite::radios::AudioSource::{self, Com, Nav};
use sim3x_navigator::{Action as Work, Key as Pressed, Setup};

use super::*;

const COM1: TunerId = TunerId::Com(0);
const NAV1: TunerId = TunerId::Nav(0);

/// Every radio is a unit, all of them are selected on the audio panel, and each receiver for
/// navigation has a station.
fn bench() -> Bench {
    let mut bench = Bench::fitted(&Fitting {
        navigator: Some(Setup::default()),
        ..n642sp()
    });
    for source in [COM1, COM2, NAV1, NAV2] {
        assert_eq!(bench.ask(RadioCommand::Hear(source, true)), Ok(()));
    }
    let nav = &bench.suite.radios.nav;
    let stations = nav.each_ref().map(|tuner| station(tuner.active_khz));
    bench.readings.nav = stations.map(Some);
    bench.readings.com_receiving = [false; 2];
    bench.step();
    bench
}

fn station(khz: u32) -> NavSignal {
    NavSignal {
        khz,
        ident: "ABC".into(),
        guidance: NavGuidance::Vor { radial_deg: 90.0 },
        dme_nm: None,
    }
}

impl Bench {
    /// Whether the pilot hears `source`.
    fn hears(&self, source: AudioSource) -> bool {
        let [pilot, ..] = self.suite.audio_mix().headsets;
        pilot.level(source) > 0.0
    }

    /// Whether the pilot hears the words that are received on the radio `n`.
    fn hears_words(&self, n: u8) -> bool {
        let words = &self.suite.sensed.broadcasts[usize::from(n)];
        self.hears(Com(n)) && !words.active.is_empty()
    }

    /// Somebody speaks on the frequencies that both radios are on.
    fn speak(&mut self) {
        self.readings.com_receiving = [true; 2];
        for words in &mut self.readings.broadcasts {
            words.active = [Word::Letter('A')].to_vec();
        }
        self.step();
    }

    /// The knobs of both units are given to navigation, where a press of the one for the volume
    /// lets the Morse code through or holds it back.
    fn give_knobs_to_navigation(&mut self) {
        self.press_navigator(Pressed::SmallKnob);
        self.press_second_radio(Key::LowerSoft);
    }

    fn turn_first_ident(&mut self) {
        self.press_navigator(Pressed::VolumeKnob);
        self.step();
    }

    fn turn_second_ident(&mut self) {
        self.press_second_radio(Key::DoubleKnob);
        self.step();
    }

    fn press_navigator(&mut self, key: Pressed) {
        let unit = self.stack.navigator_mut().unwrap();
        unit.act(Work::Down(key)).unwrap();
        unit.act(Work::Up(key)).unwrap();
    }

    fn press_second_radio(&mut self, key: Key) {
        self.work(Action::Down(key));
        self.work(Action::Up(key));
    }
}

#[test]
fn a_morse_code_is_heard_only_while_the_unit_lets_it_through() {
    let mut bench = bench();
    assert_eq!([Nav(0), Nav(1)].map(|nav| bench.hears(nav)), [false; 2]);
    bench.give_knobs_to_navigation();
    bench.turn_first_ident();
    assert_eq!([Nav(0), Nav(1)].map(|nav| bench.hears(nav)), [true, false]);
    bench.turn_second_ident();
    assert_eq!([Nav(0), Nav(1)].map(|nav| bench.hears(nav)), [true; 2]);
    bench.turn_first_ident();
    assert_eq!([Nav(0), Nav(1)].map(|nav| bench.hears(nav)), [false, true]);
}

#[test]
fn nothing_is_heard_of_a_unit_without_power_and_the_other_goes_on() {
    let mut bench = bench();
    bench.give_knobs_to_navigation();
    bench.turn_first_ident();
    bench.turn_second_ident();
    bench.speak();
    let heard = |bench: &Bench| {
        let [first, second] = [0, 1].map(|n| (bench.hears_words(n), bench.hears(Nav(n))));
        [first.0, first.1, second.0, second.1]
    };
    assert_eq!(heard(&bench), [true; 4]);
    let feeds = bench.told.feeds;
    bench.told.feeds.second_radio = DEAD;
    bench.wait(1.0);
    assert_eq!(heard(&bench), [true, true, false, false]);
    bench.told.feeds = Feeds {
        navigator: DEAD,
        navigator_com: DEAD,
        ..feeds
    };
    // The second radio is through its start by then.
    bench.wait(10.0);
    assert_eq!(heard(&bench), [false, false, true, false]);
}

/// The navigator's radio for speech has a supply of its own and works without the rest on the
/// emergency frequency, of which the display learns nothing.
#[test]
fn the_radio_of_a_dark_navigator_is_heard_alone() {
    let mut bench = bench();
    bench.speak();
    bench.told.feeds.navigator = DEAD;
    bench.wait(1.0);
    let sensed = &bench.suite.sensed;
    assert_eq!(sensed.units.com[0], Some(ComFault::Silent));
    assert_eq!(
        bench.stack.navigator().unwrap().com_tuned().unwrap().khz(),
        121_500
    );
    assert_eq!(
        [Com(0), Nav(0)].map(|from| bench.hears(from)),
        [true, false]
    );
}

/// A line that is broken takes from the display what it knows, and from the crew's ears nothing.
#[test]
fn a_unit_whose_line_is_broken_is_heard_as_it_is_set_itself() {
    let mut bench = bench();
    bench.give_knobs_to_navigation();
    bench.turn_second_ident();
    bench.speak();
    bench.failures.fail(Failure::RadioLine(2));
    bench.step();
    assert_eq!(bench.suite.sensed.units.nav[1], Some(NavFault::Silent));
    assert_eq!((bench.hears_words(1), bench.hears(Nav(1))), (true, true));
    bench.turn_second_ident();
    assert!(!bench.hears(Nav(1)));
}

/// Nobody else tells what a radio gives that the display has within itself.
#[test]
fn without_units_the_display_is_all_that_is_known() {
    let mut bench = Bench::fitted(&Fitting::default());
    for failure in [
        None,
        Some(Failure::RadioLine(2)),
        Some(Failure::Com(1, ComFault::Silent)),
    ] {
        failure
            .into_iter()
            .for_each(|failure| bench.failures.fail(failure));
        bench.step();
        assert_eq!(bench.suite.sensed.audio, [None, None]);
    }
}
