//! The messages to the crew.

use crate::place::moved;
use crate::radio::SecondRadio;
use crate::times::STUCK_S;

/// How many kinds of messages there are, and so how many can stand in the list.
pub const MESSAGES: usize = Message::ALL.len();

/// A message to the crew.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    /// The first talk key was held for too long.
    FirstTalkKeyStuck,
    /// The second one was.
    SecondTalkKeyStuck,
    /// The indicator that selects the course no longer tells it.
    CourseLost,
    /// The timer has counted down to zero.
    TimeIsUp,
}

impl Message {
    const ALL: [Self; 4] = [
        Self::FirstTalkKeyStuck,
        Self::SecondTalkKeyStuck,
        Self::CourseLost,
        Self::TimeIsUp,
    ];

    /// Its words.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FirstTalkKeyStuck => "Talk key 1 held too long, ignored.",
            Self::SecondTalkKeyStuck => "Talk key 2 held too long, ignored.",
            Self::CourseLost => "No course from the indicator. Set it here.",
            Self::TimeIsUp => "The countdown is over.",
        }
    }
}

/// The list. It is empty after a start.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Inbox {
    /// For each of [`Message::ALL`] its number in the order in which they came.
    came: [Option<u32>; MESSAGES],
    last: u32,
    /// One of them came since the crew has last read the list.
    has_new: bool,
    /// How many stand above the page, which the knob has scrolled.
    above: usize,
}

impl Inbox {
    fn place(&mut self, message: Message) -> Option<&mut Option<u32>> {
        let at = Message::ALL.iter().position(|one| *one == message)?;
        self.came.get_mut(at)
    }

    /// `message` comes. One that is there already comes anew.
    pub(crate) fn add(&mut self, message: Message) {
        self.last = self.last.wrapping_add(1);
        self.has_new = true;
        let last = self.last;
        if let Some(place) = self.place(message) {
            *place = Some(last);
        }
    }

    /// What `message` says is so or is not, and it is in the list for as long as it is.
    fn follow(&mut self, message: Message, holds: bool) {
        let is_there = self.place(message).is_some_and(|place| place.is_some());
        if holds && !is_there {
            self.add(message);
        } else if !holds && let Some(place) = self.place(message) {
            *place = None;
            self.scroll(0);
        }
    }

    /// The knob goes along the list by `clicks`, or as far as there are messages.
    pub(crate) fn scroll(&mut self, clicks: i32) {
        self.above = moved(self.above, clicks, self.came.iter().flatten().count());
    }

    /// The crew has seen the list: what does not hold for longer goes.
    pub(crate) fn acknowledge(&mut self) {
        self.has_new = false;
        self.above = 0;
        if let Some(place) = self.place(Message::TimeIsUp) {
            *place = None;
        }
    }

    /// Whether there is any, and whether the crew has not read one yet.
    pub(crate) fn state(&self) -> Option<bool> {
        let is_any = self.came.iter().any(Option::is_some);
        is_any.then_some(self.has_new)
    }

    /// The latest first, without gaps.
    fn list(&self) -> [Option<Message>; MESSAGES] {
        let mut told = [None; MESSAGES];
        let came = self.came.iter().zip(Message::ALL);
        for (place, (came, message)) in told.iter_mut().zip(came) {
            *place = came.map(|came| (self.last.wrapping_sub(came), message));
        }
        told.sort_unstable_by_key(|one| one.map_or(u32::MAX, |(age, _)| age));
        told.map(|one| one.map(|(_, message)| message))
    }
}

impl SecondRadio {
    /// The list from where the knob has scrolled it to. The last message stays on the page; that
    /// is assumed.
    pub(crate) fn scrolled_messages(&self) -> [Option<Message>; MESSAGES] {
        let mut shown = [None; MESSAGES];
        let from = self.messages().into_iter().skip(self.session.inbox.above);
        for (place, message) in shown.iter_mut().zip(from) {
            *place = message;
        }
        shown
    }

    /// What the crew is told now, the latest first and without gaps (190-02766-02, "View System
    /// Messages").
    pub fn messages(&self) -> [Option<Message>; MESSAGES] {
        self.session.inbox.list()
    }

    /// The messages that hold for as long as something is so come and go.
    pub(crate) fn gather_messages(&mut self) {
        let [first, second] = self.session.talk.map(|key| key.is_stuck(STUCK_S));
        for (message, holds) in [
            (Message::FirstTalkKeyStuck, first),
            (Message::SecondTalkKeyStuck, second),
            (Message::CourseLost, self.has_lost_course()),
        ] {
            self.session.inbox.follow(message, holds);
        }
    }
}
