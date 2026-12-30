//! What the pages show.

use sim3x_lines::{PositionKind, PressureAltitude, TransponderMode};

use super::{Cursor, choices};
use crate::monitor::Monitor;
use crate::page::PageKey;
use crate::{Fix, FlightIdChoice, Level, Page, Transponder, Watch};

/// The least light the screen has, so that it can be read at all (assumed).
const LEAST_LIGHT: f64 = 0.05;
/// The contrast without an offset, percent: what the example in 190-01499-00 sec. 3.4 has if its
/// level is one with the offset in it (assumed). The picture does not change with it.
const CONTRAST: i8 = 50;

/// `feet` to the nearest ten, as the examples in sec. 3.3 have it.
fn tens(feet: f64) -> i32 {
    let half = if feet < 0.0 { -0.5 } else { 0.5 };
    (feet / 10.0 + half) as i32 * 10
}

/// Rounds `value` to the nearest integer.
fn whole(value: f64) -> i32 {
    let half = if value < 0.0 { -0.5 } else { 0.5 };
    (value + half) as i32
}

/// ISA density altitude in feet from pressure altitude (ft) and static air temperature (°C).
fn density_altitude_ft(pressure_alt_ft: f64, sat_c: f64) -> f64 {
    let isa_c = 15.0 - 0.001_981_2 * pressure_alt_ft;
    pressure_alt_ft + 118.8 * (sat_c - isa_c)
}

/// Whether there is something before the `nth` of so `many`, and after it.
const fn around(nth: usize, many: usize) -> (bool, bool) {
    (nth > 0, nth.saturating_add(1) < many)
}

impl Transponder {
    /// The light of the screen, as a share of the full one: what suits the cockpit with the
    /// offset of the crew. None if the unit is off or is not told how light the cockpit is.
    pub fn light(&self) -> Option<f64> {
        let offset = f64::from(self.kept.pages.light_offset) / 100.0;
        let light = self.paging.light.filter(|_| self.is_on())?;
        Some((light + offset).clamp(LEAST_LIGHT, 1.0))
    }

    /// The contrast of the screen, percent (0..=100).
    pub(crate) fn contrast_pct(&self) -> u8 {
        CONTRAST
            .saturating_add(self.kept.pages.contrast_offset)
            .clamp(0, 100)
            .unsigned_abs()
    }

    /// Whether the sign stands there that there are messages.
    pub(crate) fn shows_message(&self) -> bool {
        let messages = &self.paging.messages;
        let flashes = self.setup.pages.message_flashes && messages.has_unread();
        messages.any() && (!flashes || self.is_lit())
    }

    /// Whether what flashes is there at the moment.
    fn is_lit(&self) -> bool {
        self.paging.flash_s < self.setup.limits.flash_s
    }

    /// Which page of its group is shown, and how many there are.
    pub(crate) fn place_of_page(&self) -> [usize; 2] {
        self.paging.pages.place()
    }

    /// The page at the right.
    pub(crate) fn page(&self) -> Page {
        let paging = &self.paging;
        if paging.monitor.is_leaving() {
            return Page::LeavingAltitude {
                is_lit: self.is_lit(),
            };
        }
        match paging.cursor {
            Cursor::FlightIds(nth) => {
                let (is_above, is_below) = around(nth, choices(self.kept.pages).count());
                Page::FlightIdChoice {
                    choice: choices(self.kept.pages)
                        .nth(nth)
                        .unwrap_or(FlightIdChoice::Edit),
                    is_above,
                    is_below,
                }
            }
            Cursor::FlightId(entry) => Page::FlightIdEntry(entry.places()),
            Cursor::Time(entry) => Page::DownCounterEntry(entry.places()),
            Cursor::Message(nth) => {
                let (is_above, is_below) = around(nth, paging.messages.standing().count());
                let message = paging.messages.standing().nth(nth);
                message.map_or_else(
                    || self.page_itself(true),
                    |message| Page::Message {
                        message,
                        is_above,
                        is_below,
                    },
                )
            }
            Cursor::Source => Page::PositionSource {
                is_in_use: self.heard.position.is_some(),
            },
            Cursor::Field => self.page_itself(true),
            Cursor::Away => self.page_itself(false),
        }
    }

    fn page_itself(&self, is_chosen: bool) -> Page {
        let paging = &self.paging;
        let timers = &paging.timers;
        let altitude_ft = self.heard.altitude.map(PressureAltitude::get);
        match paging.pages.shown() {
            PageKey::FlightId => Page::FlightId(self.kept.flight_id),
            PageKey::Broadcast => Page::Broadcast {
                is_on: self.kept.broadcasts,
                is_chosen,
            },
            PageKey::UpCounter => Page::UpCounter(timers.up.shown()),
            PageKey::DownCounter => Page::DownCounter {
                left_s: timers.down.shown(),
                is_lit: !timers.down.has_expired || self.is_lit(),
            },
            PageKey::FlightTimer => Page::FlightTimer(timers.flight.shown()),
            PageKey::TripTimer => Page::TripTimer(timers.trip.shown()),
            PageKey::PressureAltitude => Page::PressureAltitude(altitude_ft.map(tens)),
            PageKey::AltitudeMonitor => Page::AltitudeMonitor {
                watch: if paging.monitor == Monitor::Off {
                    Watch::Off
                } else {
                    Watch::By(paging.monitor.deviation_ft(altitude_ft).map(tens))
                },
                is_lit: !paging.monitor.flashes() || self.is_lit(),
                is_chosen,
            },
            PageKey::OutsideAir => {
                let sat_c = self.heard.outside_air_c;
                let dalt_ft = altitude_ft
                    .zip(sat_c)
                    .map(|(alt, oat)| tens(density_altitude_ft(alt, oat)));
                Page::OutsideAir {
                    sat_c: sat_c.map(whole),
                    dalt_ft,
                }
            }
            PageKey::Backlight => {
                let light = self.light().unwrap_or(1.0);
                Page::Backlight(Level {
                    percent: (light * 100.0 + 0.5) as u8,
                    offset: self.kept.pages.light_offset,
                    is_chosen,
                })
            }
            PageKey::Contrast => {
                let offset = self.kept.pages.contrast_offset;
                Page::Contrast(Level {
                    percent: self.contrast_pct(),
                    offset,
                    is_chosen,
                })
            }
            PageKey::Messages => Page::Messages {
                count: paging.messages.standing().count(),
                is_chosen,
            },
            PageKey::Position => Page::Position {
                fix: self.fix(),
                is_chosen,
            },
        }
    }

    fn fix(&self) -> Fix {
        match self.heard.position.map(|position| position.kind) {
            None => Fix::None,
            Some(Some(PositionKind::Differential)) => Fix::Corrected,
            Some(Some(PositionKind::Unaugmented) | None) => Fix::Satellites,
        }
    }

    /// Whether it answers without broadcasting, because the crew has switched that off
    /// (190-01499-00 Rev. H, sec. 7.1). That the words of that section stand there for this too
    /// is assumed: it only says that they do while nothing is broadcast.
    pub(crate) fn is_silent(&self) -> bool {
        self.kept.mode != TransponderMode::Standby && !self.kept.broadcasts
    }
}
