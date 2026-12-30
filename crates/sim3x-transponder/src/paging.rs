//! What the crew does on the pages, and what they show.

mod shown;

use sim3x_lines::{FlightId, PressureAltitude, Refused};
use sim3x_units::Notices;

use crate::monitor::Monitor;
use crate::page::{PageKey, Pages, Way};
use crate::sign_entry::SignEntry;
use crate::time_entry::TimeEntry;
use crate::timer::{Countdown, Timer, Timers};
use crate::{FlightIdChoice, Memory, Message, PageMemory, Place, Setup, Transponder};

/// By how much the light and the contrast can be more or less, and by how much with each press,
/// percent. Assumed: the guide has an example of 15.
const OFFSET: (i8, i8) = (50, 5);

/// Where the cursor is.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Cursor {
    /// It is away.
    Away,
    /// On what can be set on the page.
    Field,
    /// On this line of the list of the flight identification.
    FlightIds(usize),
    /// In a new flight identification.
    FlightId(SignEntry),
    /// In a new time for the timer that counts down.
    Time(TimeEntry),
    /// On this one of the messages.
    Message(usize),
    /// On the source of positions.
    Source,
}

/// All that belongs to the pages and is lost with the supply.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Paging {
    pages: Pages,
    cursor: Cursor,
    timers: Timers,
    monitor: Monitor,
    messages: Notices<Message, 3>,
    /// How long ago what flashes has come last.
    flash_s: f64,
    /// The light that suits the cockpit.
    light: Option<f64>,
    /// Raised once when the altitude monitor enters the leaving state.
    leaving_alert: bool,
}

impl Paging {
    /// Those of a unit that comes on with what it has `kept`.
    pub(crate) const fn new(kept: &Memory, restores_last_page: bool) -> Self {
        Self {
            pages: if restores_last_page {
                Pages::from_memory(kept.pages.group, kept.pages.pages)
            } else {
                Pages::FIRST
            },
            cursor: Cursor::Away,
            timers: Timers::new(kept.pages.trip_s),
            monitor: Monitor::Off,
            messages: Notices::of(Message::ALL),
            flash_s: 0.0,
            light: None,
            leaving_alert: false,
        }
    }

    pub(crate) const fn is_leaving_altitude(&self) -> bool {
        self.monitor.is_leaving()
    }

    pub(crate) const fn took_leaving_alert(&mut self) -> bool {
        let raised = self.leaving_alert;
        self.leaving_alert = false;
        raised
    }

    /// Whether an entry is open that takes the figures.
    const fn enters(&self) -> bool {
        matches!(self.cursor, Cursor::FlightId(_) | Cursor::Time(_))
    }

    fn show(&mut self, page: PageKey) {
        self.pages.show(page);
        self.cursor = Cursor::Away;
    }

    /// The first place of what is being entered.
    pub(crate) fn enter_again(&mut self) {
        match &mut self.cursor {
            Cursor::FlightId(entry) => *entry = SignEntry::default(),
            Cursor::Time(entry) => *entry = TimeEntry::default(),
            _ => {}
        }
    }

    /// The timer on the page that is shown, if it is one that counts up.
    fn timer(&mut self) -> Option<&mut Timer> {
        match self.pages.shown() {
            PageKey::UpCounter => Some(&mut self.timers.up),
            PageKey::FlightTimer => Some(&mut self.timers.flight),
            PageKey::TripTimer => Some(&mut self.timers.trip),
            _ => None,
        }
    }
}

/// The lines of the list of the flight identification.
fn choices(kept: PageMemory) -> impl Iterator<Item = FlightIdChoice> {
    let earlier = kept.flight_ids.into_iter().flatten();
    [FlightIdChoice::Edit]
        .into_iter()
        .chain(earlier.map(FlightIdChoice::Earlier))
        .chain([FlightIdChoice::ClearHistory])
}

impl Transponder {
    /// Goes on by `dt_s` where the aircraft `was` when that was known last. What was heard in
    /// this step is there already.
    pub(crate) fn page_on(&mut self, was: Option<Place>, light: Option<f64>, dt_s: f64) {
        let altitude_ft = self.heard.altitude.map(PressureAltitude::get);
        let has_position = self.heard.position.is_some();
        let Setup { pages, limits, .. } = &self.setup;
        let paging = &mut self.paging;
        paging.light = light.filter(|light| light.is_finite());
        paging.flash_s = (paging.flash_s + dt_s) % (2.0 * limits.flash_s);
        paging.timers.follow(was, self.heard.place);
        if paging.timers.pass(dt_s) {
            // The guide says that the end is notified and not how. That the page comes up and
            // flashes is assumed after what is done when an altitude is left.
            paging.show(PageKey::DownCounter);
        }
        self.kept.pages.trip_s = paging.timers.trip.for_s;
        let was_leaving = paging.monitor.is_leaving();
        if paging.monitor.pass(altitude_ft, dt_s, &pages.monitor) {
            paging.show(PageKey::AltitudeMonitor);
        }
        if !was_leaving && paging.monitor.is_leaving() {
            paging.leaving_alert = true;
        }
        paging.messages.follow(|message| match message {
            Message::TrafficAlerting | Message::PositionInput => !has_position,
            Message::PressureAltitude => altitude_ft.is_none(),
        });
        match &mut paging.cursor {
            Cursor::FlightId(entry) => entry.pass(dt_s, limits.sign_again_s),
            // The one that is read can be gone.
            Cursor::Message(nth) if *nth >= paging.messages.standing().count() => {
                paging.cursor = Cursor::Away;
            }
            _ => {}
        }
        self.sync_pages();
    }

    /// Takes `digit` where one is entered, and has nothing to do with it otherwise.
    pub(crate) fn enter_on_page(&mut self, digit: u8) -> Option<Result<(), Refused>> {
        match &mut self.paging.cursor {
            Cursor::FlightId(entry) => Some(entry.press(digit)),
            Cursor::Time(entry) => Some(entry.press(digit)),
            _ => None,
        }
    }

    /// Persists the active menu group and per-group page selection into memory.
    const fn sync_pages(&mut self) {
        let (group, pages) = self.paging.pages.to_memory();
        self.kept.pages.group = group;
        self.kept.pages.pages = pages;
    }

    /// Goes to the next group of pages, and leaves what was begun on this one.
    pub(crate) fn turn_group(&mut self) {
        self.paging.pages.turn_group();
        self.paging.cursor = Cursor::Away;
        self.sync_pages();
    }

    /// Goes one page, one line or one step up or down.
    pub(crate) fn go(&mut self, way: Way) -> Result<(), Refused> {
        let lines = choices(self.kept.pages).count();
        let paging = &mut self.paging;
        match &mut paging.cursor {
            Cursor::Away => {
                paging.pages.turn(way)?;
                self.sync_pages();
                Ok(())
            }
            Cursor::FlightIds(nth) => {
                *nth = way.from(*nth, lines)?;
                Ok(())
            }
            Cursor::Message(nth) => {
                *nth = way.from(*nth, paging.messages.standing().count())?;
                paging.messages.read(*nth);
                Ok(())
            }
            Cursor::Field => {
                let kept = &mut self.kept.pages;
                let offset = match paging.pages.shown() {
                    PageKey::Backlight => &mut kept.light_offset,
                    PageKey::Contrast => &mut kept.contrast_offset,
                    _ => return Err(Refused::KeyInhibited),
                };
                let (most, step) = OFFSET;
                let to = match way {
                    Way::Up => offset.saturating_add(step),
                    Way::Down => offset.saturating_sub(step),
                };
                *offset = to.clamp(-most, most);
                Ok(())
            }
            Cursor::FlightId(_) | Cursor::Time(_) | Cursor::Source => Err(Refused::KeyInhibited),
        }
    }

    /// The cursor key: puts the cursor on what the page has for it, or takes it away.
    pub(crate) fn move_cursor(&mut self) -> Result<(), Refused> {
        let paging = &mut self.paging;
        if paging.cursor != Cursor::Away {
            paging.cursor = Cursor::Away;
            return Ok(());
        }
        let is_allowed = match paging.pages.shown() {
            PageKey::FlightId => return self.list_flight_ids(),
            PageKey::DownCounter => {
                paging.cursor = Cursor::Time(TimeEntry::default());
                return Ok(());
            }
            PageKey::Broadcast => self.setup.pages.switches_broadcast,
            PageKey::Messages => paging.messages.any(),
            PageKey::AltitudeMonitor
            | PageKey::Backlight
            | PageKey::Contrast
            | PageKey::Position => true,
            _ => false,
        };
        if !is_allowed {
            return Err(Refused::KeyInhibited);
        }
        paging.cursor = Cursor::Field;
        Ok(())
    }

    fn list_flight_ids(&mut self) -> Result<(), Refused> {
        if !self.setup.pages.edits_flight_id {
            return Err(Refused::KeyInhibited);
        }
        self.paging.cursor = Cursor::FlightIds(0);
        Ok(())
    }

    /// The key ENT: takes what the cursor is on. Without the cursor it starts and stops a timer,
    /// and opens the list of the flight identification.
    pub(crate) fn accept(&mut self) -> Result<(), Refused> {
        match self.paging.cursor {
            Cursor::Away => self.accept_page(),
            Cursor::Field => self.accept_field(),
            Cursor::FlightIds(nth) => {
                match choices(self.kept.pages)
                    .nth(nth)
                    .ok_or(Refused::KeyInhibited)?
                {
                    FlightIdChoice::Edit => {
                        // One entry at a time, or nobody would know where the figures go.
                        self.entry = None;
                        self.paging.cursor = Cursor::FlightId(SignEntry::default());
                    }
                    FlightIdChoice::Earlier(id) => self.identify_as(id),
                    FlightIdChoice::ClearHistory => {
                        self.kept.pages.flight_ids = Default::default();
                        self.paging.cursor = Cursor::Away;
                    }
                }
                Ok(())
            }
            Cursor::FlightId(entry) => {
                self.identify_as(entry.id()?);
                Ok(())
            }
            Cursor::Time(entry) => {
                self.paging.timers.down = Countdown::from(entry.seconds());
                self.paging.cursor = Cursor::Away;
                Ok(())
            }
            Cursor::Message(_) | Cursor::Source => Err(Refused::KeyInhibited),
        }
    }

    fn identify_as(&mut self, id: FlightId) {
        self.set_flight_id(id);
        self.paging.cursor = Cursor::Away;
    }

    /// Puts `id` in use, whoever entered it.
    pub(crate) fn set_flight_id(&mut self, id: FlightId) {
        self.kept.flight_id = id;
        if !id.is_empty() {
            self.kept.pages.enter(id);
        }
    }

    fn accept_page(&mut self) -> Result<(), Refused> {
        if let Some(timer) = self.paging.timer() {
            timer.start_or_stop();
            return Ok(());
        }
        match self.paging.pages.shown() {
            PageKey::FlightId => self.list_flight_ids(),
            PageKey::DownCounter => self.paging.timers.down.start_or_stop(),
            _ => Err(Refused::KeyInhibited),
        }
    }

    fn accept_field(&mut self) -> Result<(), Refused> {
        let paging = &mut self.paging;
        paging.cursor = match paging.pages.shown() {
            PageKey::Broadcast => {
                self.kept.broadcasts = !self.kept.broadcasts;
                Cursor::Away
            }
            PageKey::AltitudeMonitor => {
                paging.monitor = if paging.monitor == Monitor::Off {
                    let altitude = self.heard.altitude.ok_or(Refused::KeyInhibited)?;
                    let kept_ft = altitude.get();
                    Monitor::Keeping { kept_ft }
                } else {
                    Monitor::Off
                };
                Cursor::Away
            }
            PageKey::Messages => {
                paging.messages.read(0);
                Cursor::Message(0)
            }
            PageKey::Position => Cursor::Source,
            _ => Cursor::Away,
        };
        Ok(())
    }

    /// The key CLR: takes back what was entered last, sets a timer back, ends the flashing, or
    /// leaves the page for the first one.
    pub(crate) fn clear_page(&mut self) -> Result<(), Refused> {
        let paging = &mut self.paging;
        if paging.monitor.is_leaving() {
            paging.monitor.see();
            paging.show(PageKey::AltitudeMonitor);
            self.sync_pages();
            return Ok(());
        }
        if paging.enters() {
            // Held, it goes to the first place, as in a code.
            self.clear_s = Some(0.0);
        }
        match paging.cursor {
            Cursor::Away => {}
            Cursor::FlightId(entry) => {
                paging.cursor = entry.back().map_or(Cursor::Away, Cursor::FlightId);
                return Ok(());
            }
            Cursor::Time(entry) => {
                paging.cursor = entry.back().map_or(Cursor::Away, Cursor::Time);
                return Ok(());
            }
            _ => {
                paging.cursor = Cursor::Away;
                return Ok(());
            }
        }
        if let Some(timer) = paging.timer() {
            timer.reset();
            return Ok(());
        }
        match paging.pages.shown() {
            PageKey::DownCounter => paging.timers.down.reset(),
            PageKey::AltitudeMonitor if paging.monitor.flashes() => paging.monitor.see(),
            PageKey::FlightId => return Err(Refused::KeyInhibited),
            _ => paging.show(PageKey::FlightId),
        }
        self.sync_pages();
        Ok(())
    }
}
