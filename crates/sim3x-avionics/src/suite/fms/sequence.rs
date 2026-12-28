//! Whether a plan goes on by itself from one leg to the next.

use serde::{Deserialize, Serialize};

/// What becomes of the plan at the end of the active leg.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub enum Sequence {
    /// The next leg follows.
    #[default]
    Running,
    /// The pilot holds this course through the active point, degrees magnetic, and the plan
    /// waits for its release.
    Held(f64),
    /// The pilot has stopped it on the active leg, which is flown on beyond its end.
    Stopped,
    /// It waits at the missed approach point for the pilot to fly on.
    Suspended,
    /// The final course was chosen from beyond its fix: it waits until that is ahead.
    Beyond,
}

/// Something that starts or stops the sequence.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum SequenceEvent {
    /// The pilot chooses a course through the active point, degrees magnetic.
    Hold(f64),
    /// The pilot lets that course go.
    Release,
    /// The aircraft is at the missed approach point.
    ReachedMissedApproach,
    /// The pilot stops the plan on the active leg.
    Suspend,
    /// The pilot lets it go on.
    Resume,
    /// Another leg is flown, by the pilot's choice or because its turn has come.
    NewLeg,
    /// The final course is chosen, and its fix lies behind.
    BegunBeyond,
    /// The aircraft is before that fix again, and near the course.
    CameBefore,
}

impl Sequence {
    /// What it is after `event`.
    pub(super) const fn after(self, event: SequenceEvent) -> Self {
        match (self, event) {
            // A course is held from wherever the plan is, and turned while it is held.
            (_, SequenceEvent::Hold(course)) => Self::Held(course),
            (_, SequenceEvent::NewLeg) | (Self::Held(_), SequenceEvent::Release) => Self::Running,
            (Self::Running, SequenceEvent::Suspend) => Self::Stopped,
            (Self::Running | Self::Stopped, SequenceEvent::ReachedMissedApproach) => {
                Self::Suspended
            }
            (Self::Stopped, SequenceEvent::Resume)
            | (Self::Beyond, SequenceEvent::Resume | SequenceEvent::CameBefore) => Self::Running,
            (Self::Running, SequenceEvent::BegunBeyond) => Self::Beyond,
            (Self::Beyond, SequenceEvent::Suspend) => Self::Stopped,
            // What is not held cannot be let go, what waits already goes on waiting, and from
            // the missed approach point only another leg leads on.
            (
                Self::Running | Self::Stopped | Self::Suspended | Self::Beyond,
                SequenceEvent::Release,
            )
            | (Self::Running | Self::Held(_) | Self::Suspended, SequenceEvent::Resume)
            | (Self::Stopped | Self::Held(_) | Self::Suspended, SequenceEvent::Suspend)
            | (
                Self::Held(_) | Self::Suspended | Self::Beyond,
                SequenceEvent::ReachedMissedApproach,
            )
            | (
                Self::Stopped | Self::Held(_) | Self::Suspended | Self::Beyond,
                SequenceEvent::BegunBeyond,
            )
            | (
                Self::Running | Self::Stopped | Self::Held(_) | Self::Suspended,
                SequenceEvent::CameBefore,
            ) => self,
        }
    }
}
