//! A stand-in for X-Plane: its UDP interface, as X-Plane 12.4.4 was seen to behave, with a
//! simple aircraft in it.

mod tests;

use std::collections::BTreeMap;
use std::net::{SocketAddr, UdpSocket};
use std::time::Duration;

/// Far longer than a datagram takes on this computer.
const PATIENCE: Duration = Duration::from_secs(10);
/// What it sends itself, behind what others have sent.
const LAST: &[u8] = b"LAST\0";

/// Knots of airspeed it keeps, indicated and true.
const IAS_KT: f64 = 100.0;
const TAS_KT: f64 = 105.0;
const VARIATION_DEG: f64 = -11.0;
/// It flies level with the nose this far up, degrees.
const LEVEL_DEG: f64 = 2.0;
const FEET_PER_S2: f64 = 32.174;
const FEET_PER_NM: f64 = 6_076.12;
const FEET_PER_M: f64 = 1.0 / 0.3048;

pub(crate) const OVERRIDE: &str = "sim/operation/override/override_autopilot";
pub(crate) const ROLL: &str = "sim/joystick/servo_roll_ratio";
pub(crate) const PITCH: &str = "sim/joystick/servo_pitch_ratio";
/// What the plugin tells of the yoke: 1 for the disconnect, 2 and 4 for the trim switch up and
/// down, 8 for the go-around.
pub(crate) const BUTTONS: &str = "sim3x/yoke/buttons";
/// The setting of the standby altimeter.
pub(crate) const SETTING_2: &str = "sim/cockpit2/gauges/actuators/barometer_setting_in_hg_copilot";
pub(crate) const TRIM: &str = "sim/cockpit2/controls/elevator_trim";

/// X-Plane running, with a Cessna in it that answers its controls as the avionics' servos
/// expect of one, over a windless country at sea level's pressure.
#[derive(Debug)]
pub(crate) struct StandIn {
    /// Those that are not named X-Plane does not have; it sends them as zero.
    pub(crate) datarefs: BTreeMap<String, f32>,
    /// It listens here, and answers from another port.
    listens: UdpSocket,
    answers: UdpSocket,
    /// The datarefs that were asked for by number, and by whom.
    asked: BTreeMap<u32, String>,
    from: Option<SocketAddr>,
    /// Requests it is still to lose.
    pub(crate) loses: usize,
    pub(crate) commands: Vec<String>,
    pub(crate) clock_s: f64,
    pub(crate) altitude_ft: f64,
    pub(crate) latitude_deg: f64,
    pub(crate) longitude_deg: f64,
    /// True heading, degrees.
    pub(crate) heading_deg: f64,
    pub(crate) roll_deg: f64,
    pitch_deg: f64,
    /// How much less the first airspeed indicator shows, with ice in its tube.
    pub(crate) iced_kt: f64,
    /// What its two buses have.
    pub(crate) volts: [f64; 2],
    /// Rates of roll, pitch and turn, degrees per second.
    rates: [f64; 3],
    /// Where the pilot holds the ailerons.
    pub(crate) hand: f64,
}

impl StandIn {
    pub(crate) fn start() -> Self {
        let bound = || {
            let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
            socket.set_read_timeout(Some(PATIENCE)).unwrap();
            socket
        };
        let mut stand_in = Self {
            datarefs: BTreeMap::new(),
            listens: bound(),
            answers: bound(),
            asked: BTreeMap::new(),
            from: None,
            loses: 0,
            commands: Vec::new(),
            clock_s: 40.0,
            altitude_ft: 3_000.0,
            latitude_deg: 39.13,
            longitude_deg: -75.47,
            heading_deg: 45.0,
            roll_deg: 0.0,
            pitch_deg: LEVEL_DEG,
            iced_kt: 0.0,
            volts: [28.0; 2],
            rates: [0.0; 3],
            hand: 0.0,
        };
        // A fifth of the elevator's travel in trim holds it level.
        stand_in.set(TRIM, 0.2 / 1.5);
        stand_in.set(SETTING_2, 29.921_26);
        stand_in.show();
        stand_in
    }

    /// X-Plane is started again: it knows of nobody who asked, and has all its controls.
    pub(crate) fn start_again(&mut self) {
        self.forget();
        self.clock_s = 0.0;
        for path in [OVERRIDE, ROLL, PITCH] {
            self.set(path, 0.0);
        }
        self.show();
    }

    /// It flies on, and knows of nobody who asked.
    pub(crate) fn forget(&mut self) {
        self.asked.clear();
        self.from = None;
    }

    pub(crate) fn address(&self) -> SocketAddr {
        self.listens.local_addr().unwrap()
    }

    pub(crate) fn get(&self, path: &str) -> f32 {
        self.datarefs.get(path).copied().unwrap_or_default()
    }

    pub(crate) fn set(&mut self, path: &str, value: f32) {
        self.datarefs.insert(path.to_owned(), value);
    }

    /// Whether anybody is sent datarefs.
    pub(crate) fn is_asked(&self) -> bool {
        !self.asked.is_empty()
    }

    /// Takes all that was sent until now. A datagram may still be on its way when it has been
    /// sent, but one of its own comes behind it.
    pub(crate) fn take(&mut self) {
        let mut buffer = [0; 1_024];
        self.answers.send_to(LAST, self.address()).unwrap();
        loop {
            let (length, from) = received(&self.listens, &mut buffer);
            let datagram = &buffer[..length];
            if datagram == LAST {
                return;
            }
            let word = |at: usize| -> [u8; 4] { datagram[at..at + 4].try_into().unwrap() };
            match &datagram[..5] {
                b"RREF\0" => {
                    assert_eq!(length, 413);
                    if self.loses > 0 {
                        self.loses -= 1;
                        continue;
                    }
                    let index = u32::from_le_bytes(word(9));
                    self.from = Some(from);
                    if word(5) == [0; 4] {
                        self.asked.remove(&index);
                    } else {
                        self.asked.insert(index, text(&datagram[13..]));
                    }
                }
                b"DREF\0" => {
                    assert_eq!(length, 509);
                    self.set(&text(&datagram[9..]), f32::from_le_bytes(word(5)));
                }
                b"CMND\0" => self.commands.push(text(&datagram[5..])),
                other => panic!("{other:?}"),
            }
        }
    }

    /// Sends what was asked for, all in one datagram, which is there when this returns: one of its
    /// own, sent behind it, has come.
    pub(crate) fn send(&self) {
        let Some(from) = self.from.filter(|_| self.is_asked()) else {
            return;
        };
        let mut datagram = b"RREF,".to_vec();
        for (index, path) in &self.asked {
            datagram.extend(index.to_le_bytes());
            datagram.extend(self.get(path).to_le_bytes());
        }
        self.answers.send_to(&datagram, from).unwrap();
        let own = self.answers.local_addr().unwrap();
        self.answers.send_to(LAST, own).unwrap();
        let mut buffer = [0; LAST.len()];
        while received(&self.answers, &mut buffer) != (LAST.len(), own) {}
    }

    /// What the servos add to the yoke: nothing, unless they are let.
    fn servo(&self, path: &str) -> f64 {
        f64::from(self.get(path) * self.get(OVERRIDE)).clamp(-1.0, 1.0)
    }

    /// Flies for `dt_s` with the controls where they are. Full aileron at 100 knots rolls it
    /// 60 degrees a second.
    pub(crate) fn fly(&mut self, dt_s: f64) {
        let nose_up = self.servo(PITCH) + 1.5 * f64::from(self.get(TRIM)) - 0.2;
        let roll = 60.0 * (self.hand + self.servo(ROLL)).clamp(-1.0, 1.0);
        let pitch = 30.0 * nose_up - 0.4 * (self.pitch_deg - LEVEL_DEG);
        for (rate, (to, lag_s)) in self.rates.iter_mut().zip([(roll, 0.15), (pitch, 0.3)]) {
            *rate += (to - *rate) * (dt_s / lag_s).min(1.0);
        }
        let [roll, pitch, turn] = &mut self.rates;
        let speed = TAS_KT * FEET_PER_NM / 3_600.0;
        *turn = (FEET_PER_S2 * self.roll_deg.to_radians().tan() / speed).to_degrees();
        self.roll_deg += *roll * dt_s;
        self.pitch_deg += *pitch * dt_s;
        self.heading_deg = (self.heading_deg + *turn * dt_s).rem_euclid(360.0);
        self.altitude_ft += self.climb_ft_s() * dt_s;
        let (east, north) = self.heading_deg.to_radians().sin_cos();
        let miles = TAS_KT * dt_s / 3_600.0;
        self.latitude_deg += north * miles / 60.0;
        self.longitude_deg += east * miles / 60.0 / self.latitude_deg.to_radians().cos();
        self.clock_s += dt_s;
        self.show();
    }

    /// Writes down what X-Plane has of the second system, whose altimeter counts a thousand feet
    /// for an inch of mercury.
    fn show_second(&mut self) {
        let set_ft = (f64::from(self.get(SETTING_2)) - 29.921_26) * 1_000.0;
        for (name, value) in [
            ("pitch_AHARS_deg_copilot", self.pitch_deg + 0.3),
            ("roll_AHARS_deg_copilot", self.roll_deg - 0.4),
            (
                "heading_AHARS_deg_mag_copilot",
                (self.heading_deg - VARIATION_DEG + 1.5).rem_euclid(360.0),
            ),
            ("airspeed_kts_copilot", IAS_KT - 1.0),
            ("altitude_ft_copilot", self.altitude_ft + set_ft),
        ] {
            self.set(
                &format!("sim/cockpit2/gauges/indicators/{name}"),
                value as f32,
            );
        }
    }

    fn climb_ft_s(&self) -> f64 {
        let along = TAS_KT * FEET_PER_NM / 3_600.0;
        along * (self.pitch_deg - LEVEL_DEG).to_radians().sin()
    }

    /// Writes down what X-Plane would have of it.
    fn show(&mut self) {
        self.show_second();
        let (pitch, roll) = (self.pitch_deg.to_radians(), self.roll_deg.to_radians());
        let gauges = "sim/cockpit2/gauges/indicators";
        let position = "sim/flightmodel/position";
        let turn = self.rates[2] * pitch.cos();
        for (path, value) in [
            ("sim/time/total_flight_time_sec".to_owned(), self.clock_s),
            ("sim/time/zulu_date_days".to_owned(), 123.0),
            ("sim/time/zulu_time_sec".to_owned(), 43_200.0 + self.clock_s),
            (format!("{gauges}/pitch_AHARS_deg_pilot"), self.pitch_deg),
            (format!("{gauges}/roll_AHARS_deg_pilot"), self.roll_deg),
            (
                format!("{gauges}/heading_AHARS_deg_mag_pilot"),
                (self.heading_deg - VARIATION_DEG).rem_euclid(360.0),
            ),
            (format!("{position}/Q"), turn * roll.sin()),
            (format!("{position}/R"), turn * roll.cos()),
            ("sim/flightmodel/forces/g_nrml".to_owned(), 1.0 / roll.cos()),
            (
                format!("{gauges}/airspeed_kts_pilot"),
                IAS_KT - self.iced_kt,
            ),
            (format!("{gauges}/altitude_ft_stby"), self.altitude_ft),
            (
                "sim/cockpit2/gauges/actuators/barometer_setting_in_hg_stby".to_owned(),
                29.921_26,
            ),
            (format!("{position}/latitude"), self.latitude_deg),
            (format!("{position}/longitude"), self.longitude_deg),
            (
                format!("{position}/elevation"),
                self.altitude_ft / FEET_PER_M,
            ),
            (
                format!("{position}/groundspeed"),
                TAS_KT * 1_852.0 / 3_600.0,
            ),
            (format!("{position}/hpath"), self.heading_deg),
            (
                format!("{position}/local_vy"),
                self.climb_ft_s() / FEET_PER_M,
            ),
            (
                "sim/cockpit2/engine/indicators/engine_speed_rpm[0]".to_owned(),
                2_300.0,
            ),
            (
                "sim/cockpit2/electrical/bus_volts[0]".to_owned(),
                self.volts[0],
            ),
            (
                "sim/cockpit2/electrical/bus_volts[1]".to_owned(),
                self.volts[1],
            ),
            ("sim/cockpit2/fuel/fuel_quantity[0]".to_owned(), 49.0),
            ("sim/cockpit2/fuel/fuel_quantity[1]".to_owned(), 53.0),
        ] {
            self.datarefs.insert(path, value as f32);
        }
    }
}

fn received(socket: &UdpSocket, buffer: &mut [u8]) -> (usize, SocketAddr) {
    loop {
        match socket.recv_from(buffer) {
            // Windows tells here that a host is gone.
            Err(error) if error.kind() == std::io::ErrorKind::ConnectionReset => {}
            other => return other.unwrap(),
        }
    }
}

/// The text up to the first zero.
fn text(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|byte| *byte == 0).unwrap();
    String::from_utf8(bytes[..end].to_vec()).unwrap()
}
