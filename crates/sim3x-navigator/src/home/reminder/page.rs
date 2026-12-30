//! The pages for the messages that the crew writes for itself (190-01004-03 Rev. P, sec. 14.8,
//! fig. 14-49 to 14-51), and the menu of one (190-02327-03 Rev. H, "Modifying Scheduled
//! Messages").
//!
//! Assumed: 'Enter' does nothing until there are words and a time that is still to come, a message
//! whose time nobody has changed goes on counting under its new words, and an event has no timer to
//! begin again.

use sim3x_lines::{Refused, Seconds};

use super::{REMINDER_PLACES, Reminder, ReminderKind, Reminders};
use crate::home::{TimerTime, UtilityPage};
use crate::name::NameEntry;
use crate::navigator::Navigator;
use crate::number::NumberEntry;
use crate::pages::Page;
use crate::scroll::Scroll;
use crate::text::Text;

/// A key in the menu of a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReminderKey {
    /// Leads to the page on which it was written.
    Edit,
    /// Has its timer begin again.
    Reset,
    /// Deletes it, once the crew has confirmed that.
    Delete,
}

impl ReminderKey {
    /// All, from the top.
    pub const ALL: [Self; 3] = [Self::Edit, Self::Reset, Self::Delete];

    /// Its words.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Edit => "Edit Message",
            Self::Reset => "Reset Timer",
            Self::Delete => "Delete Message",
        }
    }
}

/// What is touched on one of these pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReminderTouch {
    /// 'Create Scheduled Message'.
    Create,
    /// The message that the unit keeps in this place.
    Open(usize),
    /// A key of its menu.
    Key(ReminderKey),
    /// 'OK' under the question whether it is deleted.
    Accept,
    /// The key with the words.
    Words,
    /// The key that tells when it is shown.
    Kind,
    /// One of the ways in the list behind that.
    Choose(ReminderKind),
    /// The key with the timer.
    Timer,
}

/// One of these pages.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ReminderPage {
    /// The list.
    List(Scroll),
    /// The menu of the one in this place.
    Menu(usize),
    /// The question whether that is deleted.
    Asks(usize),
    /// What is being written.
    Draft,
    /// The keyboard for its words.
    Words(NameEntry<REMINDER_PLACES>),
    /// The list of the ways to show it.
    Kinds,
    /// The keypad for its timer.
    Timer(NumberEntry),
}

/// What is being written.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct ReminderDraft {
    /// The place of the message that is changed. None for a new one.
    pub(crate) place: Option<usize>,
    pub(crate) reminder: Reminder,
}

impl Navigator {
    /// The present moment by the clock in its receiver, which goes on without satellites. What is
    /// to be told at a time is told by it.
    pub fn event_clock(&self) -> Option<Seconds> {
        self.inputs.satellites.clock
    }

    pub(crate) const fn reminders(&self) -> &Reminders {
        &self.memory.reminders
    }

    const fn reminders_mut(&mut self) -> &mut Reminders {
        &mut self.memory.reminders
    }

    /// `step_s` have gone by with power.
    pub(crate) fn pass_reminders(&mut self, step_s: f64) {
        let now = self.event_clock();
        self.reminders_mut().pass(step_s, now);
    }

    pub(in crate::home) fn touch_reminders(
        &mut self,
        page: ReminderPage,
        touch: ReminderTouch,
    ) -> Result<(), Refused> {
        match (page, touch) {
            (ReminderPage::List(_), ReminderTouch::Create) => {
                self.reminders().free().ok_or(Refused::KeyInhibited)?;
                self.write_reminder(ReminderDraft::default());
            }
            (ReminderPage::List(_), ReminderTouch::Open(place)) => {
                let kept = self.reminders().get(place);
                kept.ok_or(Refused::KeyInhibited)?;
                self.open_reminders(ReminderPage::Menu(place));
            }
            (ReminderPage::Menu(place), ReminderTouch::Key(key)) => {
                return self.touch_reminder(place, key);
            }
            (ReminderPage::Asks(place), ReminderTouch::Accept) => {
                self.reminders_mut().put(place, None);
                self.back_to_reminders();
            }
            (ReminderPage::Draft, touch) => return self.touch_draft(touch),
            (ReminderPage::Kinds, ReminderTouch::Choose(kind)) => {
                self.session.draft.reminder.kind = kind;
                self.session.pages.back();
            }
            _ => return Err(Refused::KeyInhibited),
        }
        Ok(())
    }

    fn touch_reminder(&mut self, place: usize, key: ReminderKey) -> Result<(), Refused> {
        let kept = self.reminders().get(place).copied();
        let reminder = kept.ok_or(Refused::KeyInhibited)?;
        match key {
            ReminderKey::Edit => self.write_reminder(ReminderDraft {
                place: Some(place),
                reminder,
            }),
            ReminderKey::Reset if reminder.has_timer() => {
                self.reminders_mut().put(place, Some(reminder.begun()));
                self.back_to_reminders();
            }
            ReminderKey::Reset => return Err(Refused::KeyInhibited),
            ReminderKey::Delete => self.open_reminders(ReminderPage::Asks(place)),
        }
        Ok(())
    }

    fn touch_draft(&mut self, touch: ReminderTouch) -> Result<(), Refused> {
        let reminder = self.session.draft.reminder;
        let page = match touch {
            ReminderTouch::Words => {
                self.session.key_set = 0;
                ReminderPage::Words(NameEntry::new(reminder.words))
            }
            ReminderTouch::Kind => ReminderPage::Kinds,
            ReminderTouch::Timer if reminder.has_timer() => {
                let timer = reminder.timer.in_a_row();
                ReminderPage::Timer(NumberEntry::of_time(Some(timer), 3))
            }
            _ => return Err(Refused::KeyInhibited),
        };
        self.open_reminders(page);
        Ok(())
    }

    fn write_reminder(&mut self, draft: ReminderDraft) {
        self.session.draft = draft;
        self.open_reminders(ReminderPage::Draft);
    }

    fn open_reminders(&mut self, page: ReminderPage) {
        self.open_utility(UtilityPage::Reminders(page));
    }

    /// Back over the pages of one message.
    fn back_to_reminders(&mut self) {
        let is_list = |page| {
            matches!(
                page,
                Page::Utilities(UtilityPage::Reminders(ReminderPage::List(_)))
            )
        };
        while !is_list(self.session.pages.shown) && self.session.pages.back() {}
    }

    /// Whether 'Enter' takes what is written.
    pub(crate) fn can_keep_draft(&self) -> bool {
        self.kept_draft().is_some()
    }

    /// The place for what is written, and what would be kept there.
    fn kept_draft(&self) -> Option<(usize, Reminder)> {
        let ReminderDraft { place, reminder } = self.session.draft;
        if reminder.words.as_str().trim().is_empty() {
            return None;
        }
        let kept = place.and_then(|place| self.reminders().get(place));
        if let Some(kept) = kept.filter(|kept| kept.is_timed_as(&reminder)) {
            let words = reminder.words;
            return Some((place?, Reminder { words, ..*kept }));
        }
        let place = place.or_else(|| self.reminders().free())?;
        reminder
            .has_time_ahead(self.event_clock())
            .then(|| (place, reminder.begun()))
    }

    /// 'Enter' on one of these pages.
    pub(in crate::home) fn enter_reminder(&mut self, page: ReminderPage) -> Result<(), Refused> {
        match page {
            ReminderPage::Draft => {
                let (place, reminder) = self.kept_draft().ok_or(Refused::KeyInhibited)?;
                self.reminders_mut().put(place, Some(reminder));
                self.back_to_reminders();
                return Ok(());
            }
            ReminderPage::Words(entry) => {
                let words: Text<REMINDER_PLACES> = entry.text();
                if words.as_str().trim().is_empty() {
                    return Err(Refused::KeyInhibited);
                }
                self.session.draft.reminder.words = words;
            }
            ReminderPage::Timer(entry) => {
                let row = entry.value().ok_or(Refused::KeyInhibited)?;
                let timer = TimerTime::of_row(row as u32).ok_or(Refused::ValueOutOfRange)?;
                self.session.draft.reminder.timer = timer;
            }
            _ => return Err(Refused::KeyInhibited),
        }
        self.session.pages.back();
        Ok(())
    }
}
