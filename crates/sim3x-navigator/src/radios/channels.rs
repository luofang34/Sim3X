//! What the double knob does to a frequency of either radio.

use sim3x_lines::ComSpacing;
use sim3x_tuning::{com_by_channel, com_by_megahertz, nav_by_channel, nav_by_megahertz};

use crate::frequency::Frequency;

/// Which of the two knobs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ring {
    /// The large one, for the megahertz.
    Large,
    /// The small one, for the kilohertz.
    Small,
}

/// `from` after `clicks` of a knob (NTN-007). Past an end it goes on at the other (NTN-008). A
/// channel from the time of the other spacing stays until its kilohertz are turned (NCM-003).
pub(crate) fn turned(from: Frequency, ring: Ring, clicks: i32, spacing: ComSpacing) -> Frequency {
    match (from, ring) {
        (Frequency::Com(channel), Ring::Large) => Frequency::Com(com_by_megahertz(channel, clicks)),
        (Frequency::Com(channel), Ring::Small) => {
            Frequency::Com(com_by_channel(channel, clicks, spacing))
        }
        (Frequency::Nav(channel), Ring::Large) => Frequency::Nav(nav_by_megahertz(channel, clicks)),
        (Frequency::Nav(channel), Ring::Small) => Frequency::Nav(nav_by_channel(channel, clicks)),
    }
}
