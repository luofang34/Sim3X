//! What the points of an approach are for.

/// What a point of an approach is for. It stands with the point wherever the unit shows that.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ApproachFix {
    /// The approach begins there.
    Initial,
    /// The final approach begins there.
    Final,
    /// The approach ends there, and the missed approach begins.
    MissedPoint,
    /// The missed approach ends there, in a hold.
    MissedHold,
}

impl ApproachFix {
    /// All of them, in the order in which they are flown.
    pub const ALL: [Self; 4] = [
        Self::Initial,
        Self::Final,
        Self::MissedPoint,
        Self::MissedHold,
    ];

    /// The word for it beside the point in the plan: the first two as in fig. 4-47, the third as
    /// wide as in fig. 6-22, where it is cut off. The last is assumed, from what the text calls it.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Initial => "iaf",
            Self::Final => "faf",
            Self::MissedPoint => "map",
            Self::MissedHold => "mahp",
        }
    }

    /// The letter for it where there is less room (fig. 6-20 and 8-48).
    pub const fn letter(self) -> &'static str {
        match self {
            Self::Initial => "i",
            Self::Final => "f",
            Self::MissedPoint => "m",
            Self::MissedHold => "h",
        }
    }
}
