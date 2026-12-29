//! Messages that the crew writes for itself and has shown at a time (190-01004-03 Rev. P,
//! sec. 14.8).
//!
//! What the section leaves open is taken from the guides of sister units. 190-02046-01 Rev. A,
//! sec. 8.7: without power a countdown stands still, so that no timer runs out then, an event that
//! falls into that time is told when power comes back, and a message is done with once its list
//! was read and left. 190-02327-03 Rev. H, "Modifying Scheduled Messages": how one is changed,
//! begun again and deleted, and that those that are due stand first.
//!
//! Assumed: how many there are and how long, that a timer which runs out while its message still
//! waits to be read goes on, and that an event which was read does not come back.

mod page;
#[cfg(test)]
mod tests;

use libm::ceil;
use serde::{Deserialize, Serialize};
use sim3x_lines::Seconds;

pub(crate) use page::{ReminderDraft, ReminderPage};
pub use page::{ReminderKey, ReminderTouch};

use super::TimerTime;
use crate::choices::choices;
use crate::text::Text;

/// How many messages there can be.
pub const REMINDERS: usize = 10;
/// Signs of the longest one. The empty field of the figure has fewer places than an example of the
/// section has signs.
pub const REMINDER_PLACES: usize = 20;

choices!(
    /// When a message is shown. The first is the one of the figure (fig. 14-50).
    ReminderKind {
        /// When its timer has run out, and at every start until it is deleted.
        OneTime => "One Time",
        /// Each time that its timer has run out.
        Periodic => "Periodic",
        /// At a day and a time.
        Event => "Event",
    }
);

/// How far a message has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
enum Stage {
    /// Its time has not come.
    #[default]
    Waiting,
    /// It is shown, or waits for it.
    Due,
    /// The crew has read it.
    Read,
}

/// A message, and when it is shown.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Reminder {
    /// Its words.
    pub words: Text<REMINDER_PLACES>,
    /// When it is shown.
    pub kind: ReminderKind,
    /// From where its timer counts down.
    pub timer: TimerTime,
    /// The moment of an event, seconds since the beginning of 1970.
    at_s: Option<f64>,
    /// Where the timer stands, seconds.
    left_s: f64,
    stage: Stage,
}

impl Default for Reminder {
    /// What stands on the page before anything is entered (fig. 14-50).
    fn default() -> Self {
        Self {
            words: Text::EMPTY,
            kind: ReminderKind::default(),
            timer: TimerTime::default(),
            at_s: None,
            left_s: 0.0,
            stage: Stage::Waiting,
        }
    }
}

impl Reminder {
    /// The moment of an event.
    pub(crate) fn at(&self) -> Option<Seconds> {
        self.at_s.and_then(|at_s| Seconds::new(at_s).ok())
    }

    pub(super) const fn set_at(&mut self, at: Seconds) {
        self.at_s = Some(at.get());
    }

    /// Whether it is shown by its timer and not at a moment.
    pub(crate) fn has_timer(&self) -> bool {
        self.kind != ReminderKind::Event
    }

    /// The same message with its timer at its beginning.
    const fn begun(self) -> Self {
        Self {
            left_s: self.timer.seconds(),
            stage: Stage::Waiting,
            ..self
        }
    }

    /// Whether both are shown at the same times.
    fn is_timed_as(&self, other: &Self) -> bool {
        self.kind == other.kind
            && if self.has_timer() {
                self.timer == other.timer
            } else {
                self.at_s == other.at_s
            }
    }

    /// Whether its time is still to come.
    fn has_time_ahead(&self, now: Option<Seconds>) -> bool {
        if self.has_timer() {
            self.timer.seconds() > 0.0
        } else {
            self.at().zip(now).is_some_and(|(at, now)| at > now)
        }
    }

    pub(crate) fn is_due(&self) -> bool {
        self.stage == Stage::Due
    }

    /// What is left until it is shown. None for an event while nobody tells the time.
    pub(crate) fn remaining(&self, now: Option<Seconds>) -> Option<TimerTime> {
        let left_s = if self.has_timer() {
            self.left_s
        } else {
            let (at, now) = self.at().zip(now)?;
            at.get() - now.get()
        };
        Some(TimerTime::over(ceil(left_s)))
    }

    fn pass(&mut self, step_s: f64, now: Option<Seconds>) {
        let left_s = self.left_s - step_s;
        match (self.kind, self.stage) {
            (ReminderKind::Event, Stage::Waiting) => {
                if self.at().zip(now).is_some_and(|(at, now)| at <= now) {
                    self.stage = Stage::Due;
                }
            }
            (ReminderKind::OneTime, Stage::Waiting) => {
                self.left_s = left_s;
                if left_s <= 0.0 {
                    self.stage = Stage::Due;
                }
            }
            (ReminderKind::Periodic, _) if left_s > 0.0 => self.left_s = left_s,
            (ReminderKind::Periodic, _) => {
                // What the step went on over the end belongs to the next count, unless that is
                // shorter.
                let begin_s = self.timer.seconds();
                let next_s = begin_s + left_s;
                self.left_s = if next_s > 0.0 { next_s } else { begin_s };
                self.stage = Stage::Due;
            }
            (ReminderKind::OneTime | ReminderKind::Event, Stage::Due | Stage::Read) => {}
        }
    }
}

/// All of them, each in a place that it keeps.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Reminders([Option<Reminder>; REMINDERS]);

impl Reminders {
    /// The one in `place`.
    pub(crate) fn get(&self, place: usize) -> Option<&Reminder> {
        self.0.get(place)?.as_ref()
    }

    fn get_mut(&mut self, place: usize) -> Option<&mut Reminder> {
        self.0.get_mut(place)?.as_mut()
    }

    pub(crate) fn count(&self) -> usize {
        self.0.iter().flatten().count()
    }

    /// A place for one more.
    pub(crate) fn free(&self) -> Option<usize> {
        self.0.iter().position(Option::is_none)
    }

    fn put(&mut self, place: usize, reminder: Option<Reminder>) {
        if let Some(kept) = self.0.get_mut(place) {
            *kept = reminder;
        }
    }

    /// The places of the list from its beginning: those that are due, and then the others.
    pub(crate) fn listed(&self) -> impl Iterator<Item = (usize, &Reminder)> {
        let places = |is_due| {
            let taken = self.0.iter().enumerate();
            let taken = taken.filter_map(|(place, kept)| Some((place, kept.as_ref()?)));
            taken.filter(move |(_, reminder)| reminder.is_due() == is_due)
        };
        places(true).chain(places(false))
    }

    /// Whether there is one in `place` whose time has come.
    pub(crate) fn is_due(&self, place: usize) -> bool {
        self.get(place).is_some_and(Reminder::is_due)
    }

    /// Power has come. What was to be read once is told again.
    pub(crate) fn begin(&mut self) {
        for reminder in self.0.iter_mut().flatten() {
            if reminder.kind == ReminderKind::OneTime && reminder.stage == Stage::Read {
                reminder.stage = Stage::Due;
            }
        }
    }

    /// `step_s` have gone by with power, and it is `now`.
    pub(crate) fn pass(&mut self, step_s: f64, now: Option<Seconds>) {
        for reminder in self.0.iter_mut().flatten() {
            reminder.pass(step_s, now);
        }
    }

    /// The crew has read the one in `place`.
    pub(crate) fn read(&mut self, place: usize) {
        if let Some(reminder) = self.get_mut(place).filter(|reminder| reminder.is_due()) {
            reminder.stage = match reminder.kind {
                ReminderKind::Periodic => Stage::Waiting,
                ReminderKind::OneTime | ReminderKind::Event => Stage::Read,
            };
        }
    }
}
