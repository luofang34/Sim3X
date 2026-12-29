//! What stands on the pages for the messages that the crew writes for itself (sec. 14.8).

use crate::clock::ToTheMinute;
use crate::day::Day;
use crate::home::{
    REMINDER_PLACES, ReminderKey, ReminderKind, ReminderPage, TimeOf, TimerTime, UtilityKey,
};
use crate::keyboard::KeySet;
use crate::name::NameEntry;
use crate::navigator::Navigator;
use crate::number::NumberEntry;
use crate::text::Text;

use super::LINES_IN_VIEW;

/// One of the pages.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RemindersView {
    /// The list.
    List(ReminderList),
    /// The menu of a message.
    Menu(ReminderMenu),
    /// The question whether the one with these words is deleted.
    Asks(Text<REMINDER_PLACES>),
    /// What is being written.
    Draft(DraftView),
    /// The keyboard for the words, with the keys in view.
    Words(NameEntry<REMINDER_PLACES>, KeySet),
    /// The list of the ways to show a message, of which this one is chosen.
    Kinds(ReminderKind),
    /// The keypad for the timer, whose number has the figures of hours, minutes and seconds in a
    /// row.
    Timer(NumberEntry),
}

impl RemindersView {
    /// The question, which is ours.
    pub const QUESTION: &str = "Delete Message?";
}

/// The list (fig. 14-49).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReminderList {
    /// The messages in view.
    pub lines: [Option<ReminderLine>; LINES_IN_VIEW],
    /// There is room for one more. That the key is grey otherwise is assumed.
    pub can_create: bool,
}

impl ReminderList {
    /// The name of the page behind that of the utilities.
    pub const TITLE: &str = UtilityKey::ScheduledMessages.as_str();
    /// What stands over the lines.
    pub const HEADS: [&str; 2] = ["Message", "Remaining"];
}

/// A line of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReminderLine {
    /// The place in which the unit keeps the message.
    pub place: usize,
    /// Its words.
    pub words: Text<REMINDER_PLACES>,
    /// What is left until it is shown. None stands for dashes.
    pub remaining: Option<TimerTime>,
}

/// The menu of a message (190-02327-03 Rev. H, "Modifying Scheduled Messages").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReminderMenu {
    /// Its words.
    pub words: Text<REMINDER_PLACES>,
    /// Its keys, and whether each does something.
    pub keys: [(ReminderKey, bool); ReminderKey::ALL.len()],
}

impl ReminderMenu {
    /// Its title (190-02046-01 Rev. A, sec. 8.7).
    pub const TITLE: &str = "Message Options";
}

/// The page on which a message is written (fig. 14-50 and 14-51).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DraftView {
    /// It is not in the list yet.
    pub is_new: bool,
    /// Its words.
    pub words: Text<REMINDER_PLACES>,
    /// When it is shown.
    pub kind: ReminderKind,
    /// The timer or the moment for that.
    pub time: ReminderTime,
    /// 'Enter' takes it. The key is lit before that too (fig. 14-50).
    pub is_whole: bool,
}

impl DraftView {
    /// The names of the keys for the words, for the way to show them and for the timer.
    pub const NAMES: [&str; 3] = ["Message", "Type", "Timer"];

    /// The key that leads to it, and its title for a new message.
    pub const CREATE: &str = "Create Scheduled Message";

    /// The title. That over a message of the list is ours.
    pub const fn title(&self) -> &'static str {
        if self.is_new {
            Self::CREATE
        } else {
            "Edit Scheduled Message"
        }
    }
}

/// What a message waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReminderTime {
    /// The end of a timer.
    Timer(TimerTime),
    /// A day and a time. None while nobody tells the time.
    Moment(Option<(Day, ToTheMinute)>),
}

impl Navigator {
    /// The words of the message that is kept in `place`.
    pub(super) fn words_of(&self, place: usize) -> Text<REMINDER_PLACES> {
        let kept = self.reminders().get(place);
        kept.map_or(Text::EMPTY, |reminder| reminder.words)
    }

    pub(super) fn reminders_view(&self, page: ReminderPage) -> RemindersView {
        match page {
            ReminderPage::List(scroll) => {
                let first = scroll.first(self.reminders().count(), LINES_IN_VIEW);
                let mut listed = self.reminders().listed().skip(first);
                let now = self.event_clock();
                RemindersView::List(ReminderList {
                    lines: core::array::from_fn(|_| {
                        let (place, reminder) = listed.next()?;
                        Some(ReminderLine {
                            place,
                            words: reminder.words,
                            remaining: reminder.remaining(now),
                        })
                    }),
                    can_create: self.reminders().free().is_some(),
                })
            }
            ReminderPage::Menu(place) => {
                let kept = self.reminders().get(place);
                let has_timer = kept.is_some_and(|reminder| reminder.has_timer());
                RemindersView::Menu(ReminderMenu {
                    words: self.words_of(place),
                    keys: ReminderKey::ALL.map(|key| (key, key != ReminderKey::Reset || has_timer)),
                })
            }
            ReminderPage::Asks(place) => RemindersView::Asks(self.words_of(place)),
            ReminderPage::Draft => RemindersView::Draft(self.draft_view()),
            ReminderPage::Words(entry) => {
                let keyboard = self.memory.settings.keyboard;
                RemindersView::Words(entry, keyboard.keys(self.session.key_set))
            }
            ReminderPage::Kinds => RemindersView::Kinds(self.session.draft.reminder.kind),
            ReminderPage::Timer(entry) => RemindersView::Timer(entry),
        }
    }

    fn draft_view(&self) -> DraftView {
        let draft = &self.session.draft;
        let reminder = &draft.reminder;
        DraftView {
            is_new: draft.place.is_none(),
            words: reminder.words,
            kind: reminder.kind,
            time: if reminder.has_timer() {
                ReminderTime::Timer(reminder.timer)
            } else {
                let utc = self.chosen_time(TimeOf::Reminder);
                let clock = utc.map(|utc| self.written_as_time(utc));
                ReminderTime::Moment(clock.map(|clock| (clock.day, ToTheMinute(clock))))
            },
            is_whole: self.can_keep_draft(),
        }
    }
}
