//! The messages to the crew.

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
}

impl Message {
    const ALL: [Self; 3] = [
        Self::FirstTalkKeyStuck,
        Self::SecondTalkKeyStuck,
        Self::CourseLost,
    ];

    /// Its words.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FirstTalkKeyStuck => "Talk key 1 held too long, ignored.",
            Self::SecondTalkKeyStuck => "Talk key 2 held too long, ignored.",
            Self::CourseLost => "No course from the indicator. Set it here.",
        }
    }
}

impl SecondRadio {
    /// What the crew is told now, without gaps from the first place on.
    pub fn messages(&self) -> [Option<Message>; MESSAGES] {
        let mut list = [None; MESSAGES];
        let told = Message::ALL
            .into_iter()
            .filter(|message| self.holds(*message));
        for (place, message) in list.iter_mut().zip(told) {
            *place = Some(message);
        }
        list
    }

    /// Whether what `message` says is so.
    fn holds(&self, message: Message) -> bool {
        let [first, second] = self.session.talk.map(|key| key.is_stuck(STUCK_S));
        match message {
            Message::FirstTalkKeyStuck => first,
            Message::SecondTalkKeyStuck => second,
            Message::CourseLost => self.has_lost_course(),
        }
    }
}
