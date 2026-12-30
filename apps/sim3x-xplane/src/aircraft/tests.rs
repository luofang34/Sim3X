//! Flights with records that follow each other more closely than 60 a second, by a clock that
//! tells the time between them no better than X-Plane's own.

use std::time::{Duration, Instant};

use sim3x_avionics::command::{Command, NavCommand, RadioCommand, Select, TunerId};
use sim3x_avionics::demo::{FIELD, FIELD_FT, LOCALIZER_KHZ, VARIATION_DEG, World};
use sim3x_avionics::earth::{FEET_PER_NM, LatLon, wrap_180, wrap_360};
use sim3x_avionics::sensed::Yoke;
use sim3x_avionics::suite::Reversion;
use sim3x_avionics::suite::afcs::{AfcsKey, Lateral, Vertical};
use sim3x_avionics::suite::nav::NavSource;
use sim3x_beside::{Deck, Heard};
use sim3x_panel::CrewAction;
use sim3x_xplane::{Controls, Record, requests};

use super::Aircraft;
use crate::stand_in::{BUTTONS, StandIn, TRIM};
use crate::standstill::Standstill;

/// The times between two records in turn, seconds, as X-Plane sends them.
const GAPS_S: [&[f64]; 4] = [
    // At 60 to 90 frames a second.
    &[0.010, 0.017, 0.012, 0.015, 0.010, 0.016],
    // At some 200, of which it sends every second one or so.
    &[0.006, 0.009, 0.007, 0.008, 0.006, 0.009],
    // Closer than they are asked for.
    &[0.004, 0.005, 0.0045],
    // With a frame now and then that is late or lost.
    &[0.007, 0.033, 0.011, 0.005, 0.017, 0.009, 0.007],
];
/// X-Plane's clock as a flight begins, and later, seconds. It is a number of four bytes: from
/// 16,384 seconds on, or 5 hours, it has steps of 2 ms, and with every doubling twice as long
/// ones. In the last two of these they are 7.8 and 15.6 ms, and records share a time.
const CLOCKS_S: [f64; 5] = [40.0, 17_000.0, 33_000.0, 66_000.0, 132_000.0];
/// A day on which the database is in force, seconds from 1970.
const TODAY_S: f64 = 1.8e9;
/// The servos test themselves for a while after the power comes on.
const TEST_S: f64 = 11.0;

/// The avionics and X-Plane's aircraft, with nothing between them that takes time.
struct Flight {
    gaps_s: &'static [f64],
    deck: Deck<Aircraft>,
    standstill: Standstill,
    /// How often the servos let go of the controls.
    let_go: u32,
    xplane: StandIn,
    /// The paths that are asked for, in the order of their numbers.
    paths: Vec<String>,
    now: Instant,
    gap: usize,
    /// X-Plane has the localizer of the demonstration's airport.
    hears_localizer: bool,
}

impl Flight {
    /// Straight and level with the servos' test over, `clock_s` into X-Plane's flight, with
    /// records `gaps_s` apart in turn.
    fn at(clock_s: f64, gaps_s: &'static [f64], place: impl FnOnce(&mut StandIn)) -> Self {
        let now = Instant::now();
        let world = Box::new(World::default());
        let mut xplane = StandIn::start();
        xplane.clock_s = clock_s;
        place(&mut xplane);
        let paths = requests().iter().map(|asked| text(&asked[13..])).collect();
        let mut flight = Self {
            gaps_s,
            deck: Deck::new("X-Plane", None, world, &[], now),
            standstill: Standstill::default(),
            let_go: 0,
            xplane,
            paths,
            now,
            gap: 0,
            hears_localizer: false,
        };
        flight.fly(TEST_S);
        flight
    }

    fn press(&mut self, commands: &[Command]) {
        for command in commands {
            self.deck.command(command.clone());
        }
    }

    fn record(&self) -> Record {
        let mut datagram = b"RREF,".to_vec();
        for (index, path) in (0_u32..).zip(&self.paths) {
            datagram.extend(index.to_le_bytes());
            datagram.extend(self.xplane.get(path).to_le_bytes());
        }
        Record::read(&datagram, TODAY_S).unwrap()
    }

    /// Flies on to the next record.
    fn step(&mut self) {
        let gap_s = self.gaps_s[self.gap % self.gaps_s.len()];
        self.gap = self.gap.wrapping_add(1);
        self.now += Duration::from_secs_f64(gap_s);
        self.xplane.fly(gap_s);
        if self.hears_localizer {
            self.tell_localizer();
        }
        self.hear();
    }

    /// Has the avionics hear what X-Plane tells now.
    fn hear(&mut self) {
        let had_controls = self.deck.has_controls();
        let deaf = self.deck.is_deaf(self.now);
        let controls = match self.standstill.hear(self.record(), deaf) {
            Heard::Record(record) => self.deck.hear(&record, self.now),
            Heard::Paused | Heard::Silent => {
                self.deck.pause(self.now);
                None
            }
            Heard::Nothing => {
                self.deck.go_on(self.now);
                None
            }
        };
        if let Some(controls) = controls {
            self.take(controls);
        }
        if had_controls && !self.deck.has_controls() {
            self.let_go = self.let_go.wrapping_add(1);
        }
    }

    fn take(&mut self, controls: Controls) {
        for datagram in controls.datagrams() {
            assert_eq!(&datagram[..5], b"DREF\0");
            let value = f32::from_le_bytes(datagram[5..9].try_into().unwrap());
            self.xplane.set(&text(&datagram[9..]), value);
        }
    }

    fn fly(&mut self, seconds: f64) {
        let until_s = self.xplane.clock_s + seconds;
        while self.xplane.clock_s < until_s {
            self.step();
        }
    }

    /// Flies for at most `seconds` until it is `as_wanted`.
    fn until(&mut self, seconds: f64, as_wanted: impl Fn(&Self) -> bool) {
        let until_s = self.xplane.clock_s + seconds;
        while !as_wanted(self) {
            assert!(self.xplane.clock_s < until_s, "never: {:?}", self.told());
            self.step();
        }
    }

    fn told(&self) -> (Option<Lateral>, Option<Vertical>, &StandIn) {
        let afcs = &self.deck.suite().afcs;
        (afcs.lateral(), afcs.vertical(), &self.xplane)
    }

    /// What the first receiver has of the localizer and the glide slope toward the east.
    fn tell_localizer(&mut self) {
        let xplane = &mut self.xplane;
        let at = LatLon::new(xplane.latitude_deg, xplane.longitude_deg);
        let (ident, antenna) = World::default().localizers.swap_remove(0);
        let threshold = FIELD.moved(270.0, 0.5);
        let out_ft = at.distance_nm(threshold).max(0.05) * FEET_PER_NM;
        let above_deg = ((xplane.altitude_ft - FIELD_FT - 50.0) / out_ft)
            .atan()
            .to_degrees();
        let of = "sim/cockpit2/radios/indicators/nav1";
        for (path, value) in [
            (
                "sim/cockpit2/radios/actuators/nav1_frequency_hz".to_owned(),
                f64::from(LOCALIZER_KHZ / 10),
            ),
            (
                "sim/cockpit/radios/nav1_course_degm".to_owned(),
                90.0 - VARIATION_DEG,
            ),
            // With a glide slope, which is received.
            (format!("{of}_type"), 40.0),
            (
                format!("{of}_bearing_deg_mag"),
                wrap_360(at.course_deg(antenna) - VARIATION_DEG),
            ),
            (format!("{of}_vdef_dots_pilot"), (above_deg - 3.0) / 0.28),
        ] {
            xplane.set(&path, value as f32);
        }
        for (index, letter) in ident.bytes().enumerate() {
            xplane.set(&format!("{of}_nav_id[{index}]"), f32::from(letter));
        }
    }
}

/// Every way that records may follow each other, by each of the clocks.
fn cases() -> impl Iterator<Item = (f64, &'static [f64])> {
    CLOCKS_S
        .into_iter()
        .flat_map(|clock_s| GAPS_S.map(|gaps_s| (clock_s, gaps_s)))
}

/// The text up to the first zero.
fn text(bytes: &[u8]) -> String {
    let text = bytes.split(|byte| *byte == 0).next().unwrap();
    String::from_utf8(text.to_vec()).unwrap()
}

#[test]
fn heading_and_altitude_are_reached_and_held() {
    for (clock_s, gaps_s) in cases() {
        let mut flight = Flight::at(clock_s, gaps_s, |_| {});
        flight.press(&[
            Command::Select(Select::HeadingToCurrent),
            Command::Select(Select::Altitude(3_400.0)),
            Command::Afcs(AfcsKey::Autopilot),
            Command::Afcs(AfcsKey::Heading),
            Command::Afcs(AfcsKey::VerticalSpeed),
            Command::Afcs(AfcsKey::Wheel(7)),
            Command::Select(Select::Heading(130.0)),
        ]);
        flight.until(120.0, |flight| flight.told().1 == Some(Vertical::Altitude));
        flight.fly(60.0);
        // From here on it only holds what it has.
        let until_s = flight.xplane.clock_s + 60.0;
        while flight.xplane.clock_s < until_s {
            flight.step();
            let xplane = &flight.xplane;
            let heading_deg = xplane.heading_deg - VARIATION_DEG;
            assert!(
                wrap_180(heading_deg - 130.0).abs() < 1.5,
                "{gaps_s:?} {xplane:?}"
            );
            assert!(
                (xplane.altitude_ft - 3_400.0).abs() < 30.0,
                "{gaps_s:?} {xplane:?}"
            );
            assert!(xplane.roll_deg.abs() < 2.0, "{gaps_s:?} {xplane:?}");
        }
        assert_eq!(flight.let_go, 0, "{clock_s} {gaps_s:?}");
        assert!(flight.deck.has_controls(), "{clock_s} {gaps_s:?}");
    }
}

#[test]
fn an_instrument_approach_is_flown_down_to_the_runway() {
    for (clock_s, gaps_s) in cases() {
        let begin = FIELD.moved(276.0, 10.5);
        let mut flight = Flight::at(clock_s, gaps_s, |xplane| {
            xplane.latitude_deg = begin.lat_deg;
            xplane.longitude_deg = begin.lon_deg;
            xplane.heading_deg = 124.0;
            xplane.altitude_ft = 2_000.0;
        });
        flight.hears_localizer = true;
        flight.press(&[
            Command::Radio(RadioCommand::Active(TunerId::Nav(0), LOCALIZER_KHZ)),
            Command::Nav(NavCommand::Source(NavSource::Vloc(0))),
            Command::Select(Select::HeadingToCurrent),
            Command::Select(Select::AltitudeToCurrent),
        ]);
        // The needles take a while to another station.
        flight.fly(4.0);
        flight.press(&[
            Command::Afcs(AfcsKey::Autopilot),
            Command::Afcs(AfcsKey::Heading),
            Command::Afcs(AfcsKey::Altitude),
            Command::Afcs(AfcsKey::Approach),
        ]);
        let on_path = (Some(Lateral::Localizer), Some(Vertical::Glideslope));
        flight.until(240.0, |flight| {
            let (lateral, vertical, _) = flight.told();
            (lateral, vertical) == on_path
        });
        flight.until(300.0, |flight| flight.xplane.altitude_ft < FIELD_FT + 300.0);
        let nav = &flight.deck.suite().nav;
        let (right, up) = (nav.cdi.right.unwrap(), nav.vdi.unwrap().up.unwrap());
        assert!(right.abs() < 0.15, "{clock_s} {gaps_s:?}: lateral {right}");
        assert!(up.abs() < 0.4, "{clock_s} {gaps_s:?}: vertical {up}");
        assert!(flight.xplane.roll_deg.abs() < 3.0, "{:?}", flight.xplane);
        assert_eq!(flight.let_go, 0, "{clock_s} {gaps_s:?}");
    }
}

#[test]
fn the_servos_let_go_with_the_first_record_of_a_pause_by_any_clock() {
    for (clock_s, gaps_s) in cases() {
        let mut flight = Flight::at(clock_s, gaps_s, |_| {});
        flight.press(&[Command::Afcs(AfcsKey::Autopilot)]);
        flight.fly(2.0);
        assert!(flight.deck.has_controls(), "{clock_s} {gaps_s:?}");
        // It begins some time after the last record, so that the clock has gone on.
        flight.xplane.fly(0.02);
        flight.xplane.set("sim/time/paused", 1.0);
        flight.hear();
        assert!(!flight.deck.has_controls(), "{clock_s} {gaps_s:?}");
        assert_eq!(flight.let_go, 1, "{clock_s} {gaps_s:?}");
        flight.xplane.set("sim/time/paused", 0.0);
        flight.fly(1.0);
        assert!(flight.deck.has_controls(), "{clock_s} {gaps_s:?}");
    }
}

#[test]
fn the_disconnect_on_the_yoke_works_without_a_panel() {
    for (clock_s, gaps_s) in cases() {
        let mut flight = Flight::at(clock_s, gaps_s, |_| {});
        flight.press(&[Command::Afcs(AfcsKey::Autopilot)]);
        flight.fly(2.0);
        assert!(flight.deck.has_controls(), "{clock_s} {gaps_s:?}");
        flight.xplane.set(BUTTONS, 1.0);
        flight.fly(0.1);
        assert!(!flight.deck.has_controls(), "{clock_s} {gaps_s:?}");
        flight.xplane.set(BUTTONS, 0.0);
        flight.fly(1.0);
        let afcs = &flight.deck.suite().afcs;
        assert!(!afcs.is_engaged() && afcs.disconnected().is_some());
        // The key silences the alert first, and engages when it is pushed once more.
        for engages in [false, true] {
            flight.press(&[Command::Afcs(AfcsKey::Autopilot)]);
            flight.fly(1.0);
            assert!(flight.deck.suite().afcs.disconnected().is_none());
            assert_eq!(flight.deck.has_controls(), engages, "{clock_s} {gaps_s:?}");
        }
    }
}

#[test]
fn the_next_press_of_the_disconnect_on_the_yoke_silences_the_alert() {
    for (clock_s, gaps_s) in cases() {
        let mut flight = Flight::at(clock_s, gaps_s, |_| {});
        flight.press(&[Command::Afcs(AfcsKey::Autopilot)]);
        flight.fly(2.0);
        for (number, alerts) in [(1.0, true), (0.0, true), (1.0, false)] {
            flight.xplane.set(BUTTONS, number);
            flight.fly(1.0);
            let afcs = &flight.deck.suite().afcs;
            assert!(!afcs.is_engaged(), "{clock_s} {gaps_s:?}");
            assert_eq!(
                afcs.disconnected().is_some(),
                alerts,
                "{clock_s} {gaps_s:?}"
            );
        }
    }
}

#[test]
fn the_trim_switch_on_the_yoke_disconnects_and_x_plane_alone_moves_the_trim() {
    for (number, trim) in [(2.0, 1), (4.0, -1)] {
        let mut flight = Flight::at(40.0, GAPS_S[0], |_| {});
        flight.press(&[Command::Afcs(AfcsKey::Autopilot)]);
        flight.fly(2.0);
        flight.xplane.set(BUTTONS, number);
        flight.fly(0.1);
        assert!(!flight.deck.suite().afcs.is_engaged());
        let stood = flight.xplane.get(TRIM);
        flight.fly(1.0);
        assert!(flight.deck.suite().sensed.servos.trim_switch);
        assert_eq!(flight.xplane.get(TRIM), stood);
        // The switch at the panel is the servos' own, and X-Plane knows nothing of it.
        flight.xplane.set(BUTTONS, 0.0);
        flight.deck.work(CrewAction::Hold(Yoke {
            disconnect: false,
            trim,
        }));
        flight.fly(1.0);
        let moved = (flight.xplane.get(TRIM) - stood) * f32::from(trim);
        assert!(moved > 0.03, "{moved}");
    }
}

#[test]
fn the_go_around_button_of_the_aircraft_works_without_a_panel_and_once_a_press() {
    for (clock_s, gaps_s) in cases() {
        let mut flight = Flight::at(clock_s, gaps_s, |_| {});
        flight.press(&[Command::Afcs(AfcsKey::Autopilot)]);
        flight.fly(2.0);
        flight.xplane.set(BUTTONS, 8.0);
        flight.fly(0.5);
        let goes_around = (Some(Lateral::GoAround), Some(Vertical::GoAround));
        let told = flight.told();
        assert_eq!((told.0, told.1), goes_around, "{clock_s} {gaps_s:?}");
        assert!(flight.deck.has_controls(), "{clock_s} {gaps_s:?}");
        // The button is still held as the pilot goes on to something else.
        flight.press(&[Command::Afcs(AfcsKey::Heading)]);
        flight.fly(1.0);
        let lateral = flight.told().0;
        assert_eq!(lateral, Some(Lateral::Heading), "{clock_s} {gaps_s:?}");
        flight.xplane.set(BUTTONS, 0.0);
        flight.fly(0.5);
        flight.xplane.set(BUTTONS, 8.0);
        flight.fly(0.5);
        let lateral = flight.told().0;
        assert_eq!(lateral, Some(Lateral::GoAround), "{clock_s} {gaps_s:?}");
    }
}

#[test]
fn the_second_system_stands_in_for_what_fails_in_x_plane() {
    let mut flight = Flight::at(40.0, GAPS_S[0], |_| {});
    let status = &flight.deck.suite().status;
    assert!(status.miscompares.is_empty(), "{:?}", status.miscompares);
    assert!(status.uncompared.is_empty(), "{:?}", status.uncompared);
    for name in ["rel_g_arthorz", "rel_adc_comp"] {
        let path = format!("sim/operation/failures/{name}");
        flight.xplane.set(&path, 6.0);
        flight.fly(1.0);
        let suite = flight.deck.suite();
        let stands_in = [suite.status.attitude, suite.status.air];
        let expected = match name {
            "rel_adc_comp" => [Reversion::Primary, Reversion::Standby],
            _ => [Reversion::Standby, Reversion::Primary],
        };
        assert_eq!(stands_in, expected, "{name}");
        assert!(suite.sensed.attitude.is_some() && suite.sensed.air.is_some());
        flight.xplane.set(&path, 0.0);
    }
}

#[test]
fn ice_in_one_tube_is_told_by_the_other() {
    let mut flight = Flight::at(40.0, GAPS_S[0], |_| {});
    flight.xplane.iced_kt = 30.0;
    flight.fly(1.0);
    assert_eq!(flight.deck.suite().status.miscompares, ["IAS"]);
    flight.xplane.iced_kt = 0.0;
    flight.fly(1.0);
    assert!(flight.deck.suite().status.miscompares.is_empty());
}
