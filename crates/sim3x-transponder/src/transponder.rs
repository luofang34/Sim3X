//! The unit itself.

use sim3x_lines::{
    Code, DataLinkState, Passes, PositionReport, PressureAltitude, ReceiverState, Refused, Seconds,
    TransponderMode, TransponderRequest, TransponderState,
};

use crate::entry::CodeEntry;
use crate::page::Way;
use crate::paging::Paging;
use crate::{Figures, Inputs, Key, Memory, Order, Place, Screen, Setup};

/// The transponder: all that it remembers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transponder {
    pub(crate) setup: Setup,
    pub(crate) kept: Memory,
    is_fed: bool,
    is_on: bool,
    pub(crate) entry: Option<CodeEntry>,
    /// How long the key that takes figures back has been down since it was pressed.
    pub(crate) clear_s: Option<f64>,
    /// How long the identification pulse goes on.
    ident_s: f64,
    /// How long the sign of an answer stays lit.
    sign_s: f64,
    /// Where the aircraft was when that was known last.
    was_at: Option<Place>,
    pub(crate) heard: Heard,
    pub(crate) paging: Paging,
}

/// What the lines brought in the last step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Heard {
    pub(crate) altitude: Option<PressureAltitude>,
    pub(crate) outside_air_c: Option<f64>,
    pub(crate) position: Option<PositionReport>,
    pub(crate) place: Option<Place>,
    hears_station: bool,
}

impl Heard {
    const NOTHING: Self = Self {
        altitude: None,
        outside_air_c: None,
        position: None,
        place: None,
        hears_station: false,
    };
}

impl Transponder {
    /// The unit with its installer's `setup` and what it has `kept`. Until it is told of its
    /// supply it is taken to have it, and to have been working all along, unless its own key
    /// had switched it off.
    pub const fn new(setup: Setup, kept: Memory) -> Self {
        Self {
            setup,
            kept,
            is_fed: true,
            is_on: !kept.is_off_by_key,
            entry: None,
            clear_s: None,
            ident_s: 0.0,
            sign_s: 0.0,
            was_at: None,
            heard: Heard::NOTHING,
            paging: Paging::new(&kept, setup.pages.restores_last_page),
        }
    }

    /// Whether it is on.
    pub const fn is_on(&self) -> bool {
        self.is_on
    }

    /// What it keeps without its supply.
    pub const fn memory(&self) -> Memory {
        self.kept
    }

    /// Takes what its lines carry now, `dt_s` seconds after the last time. A time that is
    /// negative or not finite counts as none.
    pub fn step(&mut self, inputs: &Inputs, dt_s: f64) {
        self.follow_supply(inputs.is_fed);
        if !self.is_on {
            return;
        }
        let was_at = self.was_at;
        self.hear(inputs);
        let dt_s = if dt_s.is_finite() { dt_s.max(0.0) } else { 0.0 };
        self.ident_s = (self.ident_s - dt_s).max(0.0);
        self.sign_s = (self.sign_s - dt_s).max(0.0);
        if self.kept.mode == TransponderMode::Standby {
            self.sign_s = 0.0;
        } else if inputs.has_answered {
            self.sign_s = self.setup.limits.sign_s;
        }
        self.hold_clear(inputs.clear_is_down, dt_s);
        self.page_on(was_at, inputs.cockpit_light, dt_s);
    }

    /// Does `order`. The unit and the display thereby always have one code and one mode,
    /// whichever was used last (XRM-003).
    ///
    /// # Errors
    ///
    /// Returns why not, and has changed nothing. A unit that is off is silent for the display.
    pub fn work(&mut self, order: Order) -> Result<(), Refused> {
        match order {
            Order::Key(key) => self.press(key),
            Order::Line(request) => self.obey(request),
        }
    }

    /// What it tells the display of itself. While it is off nothing is on that line.
    pub fn state(&self) -> Option<TransponderState> {
        self.is_on.then(|| TransponderState {
            code: self.kept.code,
            mode: self.kept.mode,
            replied: self.sign_s > 0.0,
            ident_left: Seconds::new(self.ident_s).unwrap_or(Seconds::ZERO),
            // The unit has no failures of its own yet.
            fault: None,
            broadcast_failed: false,
            flight_id: self.kept.flight_id,
            broadcasts: self.kept.broadcasts,
        })
    }

    /// What it tells the display of its receivers, on a line apart from the other (XIN-008).
    /// They work in every mode, and without a position they give no traffic.
    pub fn data_link(&self) -> Option<DataLinkState> {
        let has_position = self.heard.position.is_some();
        self.is_on.then_some(DataLinkState {
            state: if has_position {
                ReceiverState::Operating
            } else {
                ReceiverState::Unavailable
            },
            uplink: self.heard.hears_station,
            // Not in standby (XMD-007); that it takes a broadcast is assumed.
            served_by_radar: self.broadcast().is_some(),
            passes: Passes {
                traffic_978: has_position,
                traffic_1090: has_position,
                // The unit is not told of airports yet.
                ground_traffic: false,
                weather: true,
                stations: true,
            },
        })
    }

    /// What its own screen shows. While it is off that is dark.
    pub fn screen(&self) -> Option<Screen> {
        self.is_on.then(|| Screen {
            mode: self.kept.mode,
            figures: self.entry.map_or(Figures::InUse(self.kept.code), |entry| {
                Figures::Entry(entry.places())
            }),
            is_identifying: self.is_identifying(),
            has_replied: self.sign_s > 0.0,
            has_message: self.shows_message(),
            is_silent: self.is_silent(),
            contrast_pct: self.contrast_pct(),
            page: self.page(),
            place: self.place_of_page(),
        })
    }

    /// Whether the altitude monitor is currently displaying its leaving-altitude alert.
    pub const fn is_leaving_altitude(&self) -> bool {
        self.paging.is_leaving_altitude()
    }

    /// Consumes the one-shot leaving-altitude voice-alert edge raised when the monitor trips
    /// (190-01499-00 Rev. H, sec. 3.3).
    pub const fn took_leaving_alert(&mut self) -> bool {
        self.paging.took_leaving_alert()
    }

    /// Whether the identification pulse is being sent.
    pub(crate) fn is_identifying(&self) -> bool {
        self.ident_s > 0.0
    }

    fn follow_supply(&mut self, is_fed: bool) {
        if !is_fed {
            self.go_dark();
        } else if !self.is_fed {
            // XPW-016, XPW-017. That its own key's OFF outlasts the supply is assumed.
            self.is_on = self.setup.starts_with_supply && !self.kept.is_off_by_key;
        }
        self.is_fed = is_fed;
    }

    /// Ends all that the unit does not keep.
    fn go_dark(&mut self) {
        *self = Self {
            is_fed: self.is_fed,
            is_on: false,
            ..Self::new(self.setup, self.kept)
        };
    }

    fn hear(&mut self, inputs: &Inputs) {
        let speed = inputs.position.and_then(|position| position.ground_speed);
        let place = inputs.flight.place(speed, &self.setup.flight);
        self.heard = Heard {
            altitude: inputs.display.and_then(|line| line.pressure_altitude),
            outside_air_c: inputs.outside_air_c.filter(|t| t.is_finite()),
            position: inputs.position,
            place,
            hears_station: inputs.hears_station,
        };
        // Assumed: only an aircraft that is known to fly has left the ground. One of which
        // nothing is known counts as flying, but that is no reason to begin to send.
        let has_left = self.was_at == Some(Place::Ground) && place == Some(Place::Air);
        let is_waiting = self.kept.mode == TransponderMode::Standby;
        if has_left && is_waiting && self.setup.leaves_standby_in_flight {
            self.kept.mode = TransponderMode::Altitude;
        }
        self.was_at = place.or(self.was_at);
    }

    /// Goes to the first place once the key has been held long enough after a press.
    fn hold_clear(&mut self, is_down: bool, dt_s: f64) {
        self.clear_s = self.clear_s.filter(|_| is_down).map(|held| held + dt_s);
        if self
            .clear_s
            .is_some_and(|held| held >= self.setup.limits.held_s)
        {
            self.clear_s = None;
            self.entry = self.entry.map(|_| CodeEntry::default());
            if self.entry.is_none() {
                self.paging.enter_again();
            }
        }
    }

    fn press(&mut self, key: Key) -> Result<(), Refused> {
        // Without its supply no key helps (XPW-008), and off by its own only those of a mode.
        if !self.is_fed || !(self.is_on || matches!(key, Key::Mode(_))) {
            return Err(Refused::KeyInhibited);
        }
        match key {
            Key::Off => {
                self.kept.is_off_by_key = true;
                self.go_dark();
            }
            Key::Mode(mode) => {
                self.is_on = true;
                self.kept.is_off_by_key = false;
                self.kept.mode = mode;
            }
            Key::Visual => self.toggle_visual(),
            Key::Ident => self.identify()?,
            Key::Digit(digit) => self.figure(digit)?,
            // What is done to a code that is being entered goes before all that is on the page.
            Key::Clear => match self.entry {
                Some(entry) => {
                    self.clear_s = Some(0.0);
                    self.entry = entry.back();
                }
                None => self.clear_page()?,
            },
            Key::Cursor => match self.entry.take() {
                Some(_) => {}
                None => self.move_cursor()?,
            },
            Key::Function => self.turn_group(),
            Key::Enter => self.accept()?,
        }
        Ok(())
    }

    fn obey(&mut self, request: TransponderRequest) -> Result<(), Refused> {
        if !self.is_on {
            return Err(Refused::UnitSilent);
        }
        match request {
            TransponderRequest::Code(code) => self.select(code),
            TransponderRequest::VisualCode => self.toggle_visual(),
            TransponderRequest::Mode(mode) => self.kept.mode = mode,
            TransponderRequest::Ident => self.identify()?,
            TransponderRequest::FlightId(id) => self.set_flight_id(id),
            TransponderRequest::Broadcast(on) => self.kept.broadcasts = on,
        }
        Ok(())
    }

    /// Takes the key `digit`: for an entry on the page if one is open, and otherwise for the code
    /// or as one of the two that turn the pages (190-01499-00 Rev. H, sec. 2.3 and 2.4).
    fn figure(&mut self, digit: u8) -> Result<(), Refused> {
        if let Some(entered) = self.enter_on_page(digit) {
            return entered;
        }
        match digit {
            0..=7 => {
                self.enter(digit);
                Ok(())
            }
            8 if self.entry.is_none() => self.go(Way::Up),
            9 if self.entry.is_none() => self.go(Way::Down),
            // XCD-002.
            _ => Err(Refused::KeyInhibited),
        }
    }

    /// Puts `digit` into the next place; the fourth one puts the new code in use (XCD-005).
    fn enter(&mut self, digit: u8) {
        let entry = self.entry.unwrap_or_default().with(digit);
        match entry.code() {
            Some(code) => self.select(code),
            None => self.entry = Some(entry),
        }
    }

    /// Puts `code` in use. That this ends an entry that is open is assumed.
    fn select(&mut self, code: Code) {
        self.kept.code = code;
        self.entry = None;
    }

    /// Selects the code for visual rules, or the one it last replaced when already on it. That
    /// this holds too when that code was entered by hand is assumed.
    fn toggle_visual(&mut self) {
        let visual = self.setup.visual_code;
        if self.kept.code == visual {
            self.select(self.kept.before_visual);
        } else {
            self.kept.before_visual = self.kept.code;
            self.select(visual);
        }
    }

    /// Sends the identification pulse, from its beginning if it is being sent already
    /// (XCD-020, assumed).
    fn identify(&mut self) -> Result<(), Refused> {
        // XCD-019, assumed: in standby nothing is sent.
        if self.kept.mode == TransponderMode::Standby {
            return Err(Refused::KeyInhibited);
        }
        self.ident_s = self.setup.limits.ident_s;
        Ok(())
    }
}
