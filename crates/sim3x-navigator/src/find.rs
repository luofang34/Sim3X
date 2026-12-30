//! The keypad page of a radio, and the pages on which a frequency is found.

use sim3x_lines::Refused;

use crate::action::{FindKey, Touch};
use crate::frequency::{Frequency, Side};
use crate::home::{ReminderPage, UtilityPage};
use crate::name::NameEntry;
use crate::navigator::Navigator;
use crate::nearest::NearestPage;
use crate::pages::{Dial, Draft, Page, Pending, Purpose, StartPage};
use crate::plan::{FindPage, PlanPage};
use crate::radios::OwnFrequency;
use crate::radios::dial::FrequencyEntry;
use crate::scroll::Scroll;
use crate::stations::{ENTRIES, Entry, Filter, Offer};
use crate::text::Text;
use crate::user::UserPage;
use crate::view::{LINES_IN_VIEW, Notice};

impl Navigator {
    /// A touch that belongs to the radios.
    pub(crate) fn touch_radio(&mut self, touch: Touch) -> Result<(), Refused> {
        let side = self.session.tuner.side;
        match touch {
            Touch::ActiveWindow
                if self.session.pages.shown != Page::Start(StartPage::Copyright) =>
            {
                self.swap(side)
            }
            Touch::StandbyWindow => self.open_dial(side),
            Touch::Transfer => self.confirm_or(Pending::Transfer),
            Touch::Monitor => self.touch_monitor(),
            Touch::Confirm => self.confirm(),
            Touch::Decline => {
                self.dial()?.asks.take().ok_or(Refused::KeyInhibited)?;
                Ok(())
            }
            Touch::Find => self.open_find(),
            Touch::FindBy(key) => self.find_by(key),
            Touch::Filter(filter) => self.filter_by(filter),
            Touch::Line(line) => self.touch_line(line),
            Touch::MoreInformation(line) => self.open_details(line),
            Touch::DetailedFrequency => self.take_detailed(),
            Touch::AddOwn => self.open_own(None),
            Touch::EditOwn(line) => self.open_own(Some(line)),
            Touch::OwnName => self.open_own_name(),
            Touch::OwnFrequency => self.open_own_frequency(),
            Touch::DeleteOwn => self.delete_own(),
            Touch::Sweep(by)
                if matches!(
                    self.session.pages.shown,
                    Page::OwnName(..)
                        | Page::Plan(PlanPage::Ident(_) | PlanPage::Find(_, FindPage::Words(..)))
                        | Page::Utilities(UtilityPage::Reminders(ReminderPage::Words(_)))
                        | Page::User(UserPage::Name(_) | UserPage::Comment(_))
                ) =>
            {
                let keyboard = self.memory.settings.keyboard;
                self.session.key_set = keyboard.swept(self.session.key_set, by);
                Ok(())
            }
            Touch::Sign(sign) => match &mut self.session.pages.shown {
                Page::OwnName(_, entry) => entry.sign(sign),
                Page::Plan(PlanPage::Find(_, FindPage::Words(_, entry))) => entry.sign(sign),
                // An identifier has no blanks.
                Page::Plan(PlanPage::Ident(page)) if sign != ' ' => page.entry.sign(sign),
                Page::Utilities(page) => page.words_mut().ok_or(Refused::KeyInhibited)?.sign(sign),
                Page::User(UserPage::Name(entry)) if sign != ' ' => entry.sign(sign),
                Page::User(UserPage::Comment(entry)) => entry.sign(sign),
                _ => Err(Refused::KeyInhibited),
            },
            _ => Err(Refused::KeyInhibited),
        }
    }

    /// The keypad page that is shown.
    fn dial(&mut self) -> Result<&mut Dial, Refused> {
        match &mut self.session.pages.shown {
            Page::Dial(dial) => Ok(dial),
            _ => Err(Refused::KeyInhibited),
        }
    }

    /// The standby window opens the keypad page of its radio (NTN-014), from any page that is
    /// not one of the radios already.
    fn open_dial(&mut self, side: Side) -> Result<(), Refused> {
        let shown = self.session.pages.shown;
        if shown == Page::Start(StartPage::Copyright) || shown.side().is_some() {
            return Err(Refused::KeyInhibited);
        }
        if self.has_failed(side) {
            return Err(Refused::UnitFailed);
        }
        let standby = self.memory.radios.channels(side).standby;
        let spacing = self.memory.settings.spacing;
        self.session.pages.open(Page::Dial(Dial {
            entry: FrequencyEntry::new(side, Some(standby), spacing),
            purpose: Purpose::Standby,
            asks: None,
        }));
        Ok(())
    }

    /// 'Enter' and 'XFER': a frequency with a doubtful figure needs a second word (NTN-022).
    pub(crate) fn confirm_or(&mut self, pending: Pending) -> Result<(), Refused> {
        let dial = self.dial()?;
        let is_possible = dial.purpose == Purpose::Standby || pending == Pending::Enter;
        if dial.asks.is_some() || !is_possible || dial.entry.frequency().is_none() {
            return Err(Refused::KeyInhibited);
        }
        if dial.entry.is_doubtful() {
            dial.asks = Some(pending);
            return Ok(());
        }
        self.take_dialled(pending)
    }

    fn confirm(&mut self) -> Result<(), Refused> {
        let pending = self.dial()?.asks.ok_or(Refused::KeyInhibited)?;
        self.take_dialled(pending)
    }

    fn take_dialled(&mut self, pending: Pending) -> Result<(), Refused> {
        let dial = *self.dial()?;
        let frequency = dial.entry.frequency().ok_or(Refused::KeyInhibited)?;
        match (dial.purpose, pending) {
            (Purpose::Standby, Pending::Enter) => self.tune_standby(frequency)?,
            (Purpose::Standby, Pending::Transfer) => self.activate(frequency),
            (Purpose::Own, _) => {}
        }
        self.session.pages.back();
        if let (Purpose::Own, Page::Own(_, draft)) = (dial.purpose, &mut self.session.pages.shown) {
            draft.frequency = Some(frequency);
            draft.is_changed = true;
        }
        Ok(())
    }

    /// 'MON' (NCM-009, NCM-011).
    fn touch_monitor(&mut self) -> Result<(), Refused> {
        let dial = self.dial()?;
        let is_possible = dial.purpose == Purpose::Standby && dial.entry.side() == Side::Com;
        if !is_possible || dial.asks.is_some() {
            return Err(Refused::KeyInhibited);
        }
        let tuner = &mut self.session.tuner;
        tuner.monitors = !tuner.monitors;
        Ok(())
    }

    /// 'Find' (NTN-024). It needs the databases, which can be used only after the start
    /// pages (NPW-016).
    fn open_find(&mut self) -> Result<(), Refused> {
        let dial = *self.dial()?;
        if !self.can_find(&dial) || dial.asks.is_some() {
            return Err(Refused::KeyInhibited);
        }
        let side = dial.entry.side();
        self.session.pages.open(Page::Find(side));
        Ok(())
    }

    /// Whether the keypad page has the key 'Find'.
    pub(crate) fn can_find(&self, dial: &Dial) -> bool {
        self.session.is_started && dial.purpose == Purpose::Standby
    }

    fn find_by(&mut self, key: FindKey) -> Result<(), Refused> {
        let Page::Find(side) = self.session.pages.shown else {
            return Err(Refused::KeyInhibited);
        };
        let scroll = Scroll::default();
        self.session.pages.open(match key {
            FindKey::Recent => Page::Recent(side, scroll),
            FindKey::Nearest => Page::NearestFrequencies(Filter::first(side), scroll),
            FindKey::FlightPlan => Page::PlanFrequencies(side, scroll),
            FindKey::User => Page::OwnList(side, scroll),
        });
        Ok(())
    }

    fn filter_by(&mut self, chosen: Filter) -> Result<(), Refused> {
        match &mut self.session.pages.shown {
            Page::NearestFrequencies(filter, scroll) if filter.side() == chosen.side() => {
                *filter = chosen;
                *scroll = Scroll::default();
                Ok(())
            }
            _ => Err(Refused::KeyInhibited),
        }
    }

    /// The place in its list of the `line`-th entry in view, and which list that is.
    fn place(&self, line: usize) -> Option<usize> {
        let (scroll, rows) = self.list()?;
        let place = scroll.first(rows, LINES_IN_VIEW).checked_add(line)?;
        (line < LINES_IN_VIEW && place < rows).then_some(place)
    }

    /// The entry of the databases in the `line`-th row in view.
    pub(crate) fn entry_in_view(&self, line: usize) -> Option<Entry> {
        let place = self.place(line)?;
        self.entries().into_iter().flatten().nth(place)
    }

    /// Where the list that is shown stands, and how many entries it has.
    pub(crate) fn list(&self) -> Option<(Scroll, usize)> {
        match self.session.pages.shown {
            Page::Recent(side, scroll) => {
                let recent = self.memory.radios.lists(side).recent;
                Some((scroll, recent.iter().flatten().count()))
            }
            Page::OwnList(side, scroll) => {
                let own = self.memory.radios.lists(side).own;
                Some((scroll, own.iter().flatten().count()))
            }
            Page::NearestFrequencies(_, scroll)
            | Page::Station(_, _, scroll)
            | Page::PlanFrequencies(_, scroll)
            | Page::Nearest(NearestPage::Stations(_, scroll)) => {
                Some((scroll, self.entries().iter().flatten().count()))
            }
            _ => None,
        }
    }

    /// What the entry at `place` offers.
    fn offer(&self, place: usize) -> Option<Offer> {
        let one = |frequency| Offer::One(frequency, None);
        match self.session.pages.shown {
            Page::Recent(side, _) => {
                let mut recent = self.memory.radios.lists(side).recent.into_iter();
                recent.nth(place).flatten().map(one)
            }
            Page::OwnList(side, _) => {
                let mut own = self.memory.radios.lists(side).own.into_iter();
                own.nth(place).flatten().map(|own| one(own.frequency))
            }
            _ => {
                let entries: [_; ENTRIES] = self.entries();
                let mut entries = entries.into_iter().flatten();
                entries.nth(place).map(|entry| entry.offer)
            }
        }
    }

    /// A frequency in a list goes into the standby window (NTN-025). That the pages of the
    /// search close then is assumed.
    fn touch_line(&mut self, line: usize) -> Result<(), Refused> {
        let place = self.place(line).ok_or(Refused::KeyInhibited)?;
        match self.offer(place).ok_or(Refused::KeyInhibited)? {
            Offer::One(frequency, _) => self.take_found(frequency),
            Offer::Several => {
                let side = self.session.pages.shown.side();
                let side = side.ok_or(Refused::KeyInhibited)?;
                let mut entries = self.entries().into_iter().flatten();
                let entry = entries.nth(place).ok_or(Refused::KeyInhibited)?;
                let scroll = Scroll::default();
                let page = Page::Station(side, entry.station, scroll);
                self.session.pages.open(page);
                Ok(())
            }
        }
    }

    fn take_found(&mut self, frequency: Frequency) -> Result<(), Refused> {
        let side = self.session.pages.shown.side();
        let frequency = self.tunable(frequency)?;
        if side != Some(frequency.side()) {
            return Err(Refused::FrequencyOutOfRange);
        }
        self.tune_standby(frequency)?;
        while self.session.pages.shown.side().is_some() && self.session.pages.back() {}
        Ok(())
    }

    /// 'More Information' (NTN-032).
    fn open_details(&mut self, line: usize) -> Result<(), Refused> {
        let entry = self.entry_in_view(line).ok_or(Refused::KeyInhibited)?;
        let Offer::One(frequency, Some(_)) = entry.offer else {
            return Err(Refused::KeyInhibited);
        };
        let page = Page::Details(frequency.side(), entry.station, frequency);
        self.session.pages.open(page);
        Ok(())
    }

    fn take_detailed(&mut self) -> Result<(), Refused> {
        match self.session.pages.shown {
            Page::Details(_, _, frequency) => self.take_found(frequency),
            _ => Err(Refused::KeyInhibited),
        }
    }

    /// 'Add User Frequency', or 'Edit' beside one (NTN-037, NTN-040).
    fn open_own(&mut self, line: Option<usize>) -> Result<(), Refused> {
        let Page::OwnList(side, _) = self.session.pages.shown else {
            return Err(Refused::KeyInhibited);
        };
        let place = match line {
            Some(line) => Some(self.place(line).ok_or(Refused::KeyInhibited)?),
            None => None,
        };
        let own = self.memory.radios.lists(side).own;
        let edited = place.and_then(|place| own.get(place).copied().flatten());
        self.session.pages.open(Page::Own(
            side,
            Draft {
                place,
                name: edited.map_or(Text::EMPTY, |own| own.name),
                frequency: edited.map(|own| own.frequency),
                is_changed: false,
            },
        ));
        Ok(())
    }

    fn open_own_name(&mut self) -> Result<(), Refused> {
        let Page::Own(side, draft) = self.session.pages.shown else {
            return Err(Refused::KeyInhibited);
        };
        self.session.key_set = 0;
        let page = Page::OwnName(side, NameEntry::new(draft.name));
        self.session.pages.open(page);
        Ok(())
    }

    fn open_own_frequency(&mut self) -> Result<(), Refused> {
        let Page::Own(side, draft) = self.session.pages.shown else {
            return Err(Refused::KeyInhibited);
        };
        let spacing = self.memory.settings.spacing;
        self.session.pages.open(Page::Dial(Dial {
            entry: FrequencyEntry::new(side, draft.frequency, spacing),
            purpose: Purpose::Own,
            asks: None,
        }));
        Ok(())
    }

    /// 'Enter' on the keyboard. An empty name is refused; that is assumed.
    pub(crate) fn take_own_name(&mut self, name: Text<8>) -> Result<(), Refused> {
        if name.is_empty() {
            return Err(Refused::KeyInhibited);
        }
        self.session.pages.back();
        if let Page::Own(_, draft) = &mut self.session.pages.shown {
            draft.name = name;
            draft.is_changed = true;
        }
        Ok(())
    }

    /// 'Enter' under name and frequency. One more than the list holds is refused with a
    /// window, and nothing is overwritten (NTN-039).
    pub(crate) fn store_own(&mut self, side: Side, draft: Draft) -> Result<(), Refused> {
        let frequency = draft.frequency.filter(|_| !draft.name.is_empty());
        let stored = OwnFrequency {
            name: draft.name,
            frequency: frequency.ok_or(Refused::KeyInhibited)?,
        };
        let own = &mut self.memory.radios.lists_mut(side).own;
        let place = draft.place.or_else(|| own.iter().position(Option::is_none));
        let Some(place) = place.and_then(|place| own.get_mut(place)) else {
            self.session.notice = Some(Notice::OwnListFull);
            return Err(Refused::KeyInhibited);
        };
        *place = Some(stored);
        self.session.pages.back();
        Ok(())
    }

    /// 'Delete' (NTN-040).
    fn delete_own(&mut self) -> Result<(), Refused> {
        let Page::Own(side, Draft { place, .. }) = self.session.pages.shown else {
            return Err(Refused::KeyInhibited);
        };
        let place = place.ok_or(Refused::KeyInhibited)?;
        self.memory.radios.lists_mut(side).forget(place);
        self.session.pages.back();
        Ok(())
    }
}
