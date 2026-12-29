//! Which page stands at the right of the screen (190-01499-00 Rev. H, sec. 3).

use sim3x_lines::Refused;

/// The pages the unit has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PageKey {
    FlightId,
    Broadcast,
    UpCounter,
    DownCounter,
    FlightTimer,
    TripTimer,
    PressureAltitude,
    AltitudeMonitor,
    OutsideAir,
    Backlight,
    Contrast,
    Messages,
    Position,
}

/// The four groups in the order in which the key FUNC goes round them, each from its first page
/// to its last (sec. 2.4 and 3.1 to 3.4).
const GROUPS: [&[PageKey]; 4] = [
    &[PageKey::FlightId, PageKey::Broadcast],
    &[
        PageKey::UpCounter,
        PageKey::DownCounter,
        PageKey::FlightTimer,
        PageKey::TripTimer,
    ],
    &[
        PageKey::PressureAltitude,
        PageKey::AltitudeMonitor,
        PageKey::OutsideAir,
    ],
    // The page of the wireless link is not shown by a unit that is on the fast data line of a
    // navigator (sec. 3.4). That the unit is on one is assumed.
    &[
        PageKey::Backlight,
        PageKey::Contrast,
        PageKey::Messages,
        PageKey::Position,
    ],
];

/// Where the crew is among the pages. Each group has the page that was used last in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Pages {
    group: usize,
    used: [usize; GROUPS.len()],
}

impl Pages {
    /// The first page of the first group, where the unit begins (sec. 3).
    pub(crate) const FIRST: Self = Self {
        group: 0,
        used: [0; GROUPS.len()],
    };

    fn pages(self) -> &'static [PageKey] {
        GROUPS.get(self.group).copied().unwrap_or_default()
    }

    fn nth(self) -> usize {
        self.used.get(self.group).copied().unwrap_or_default()
    }

    /// The page that is shown.
    pub(crate) fn shown(self) -> PageKey {
        let page = self.pages().get(self.nth()).copied();
        page.unwrap_or(PageKey::FlightId)
    }

    /// Which page of its group that is, and how many the group has.
    pub(crate) fn place(self) -> [usize; 2] {
        [self.nth(), self.pages().len()]
    }

    /// Goes to the next group.
    pub(crate) fn turn_group(&mut self) {
        self.group = self.group.wrapping_add(1) % GROUPS.len();
    }

    /// Goes one page up or down in the group. That it does not go on from the last page to the
    /// first is assumed.
    pub(crate) fn turn(&mut self, way: Way) -> Result<(), Refused> {
        let to = way.from(self.nth(), self.pages().len())?;
        if let Some(used) = self.used.get_mut(self.group) {
            *used = to;
        }
        Ok(())
    }

    /// Goes to `page`.
    pub(crate) fn show(&mut self, page: PageKey) {
        for (group, pages) in GROUPS.iter().enumerate() {
            let nth = pages.iter().position(|it| *it == page);
            if let (Some(nth), Some(used)) = (nth, self.used.get_mut(group)) {
                self.group = group;
                *used = nth;
            }
        }
    }
}

/// Where the keys with the arrows lead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Way {
    /// To what stands before, and to more of what is set.
    Up,
    /// To what stands after, and to less.
    Down,
}

impl Way {
    /// The next one from the `nth` of so `many`.
    pub(crate) fn from(self, nth: usize, many: usize) -> Result<usize, Refused> {
        let to = match self {
            Self::Up => nth.checked_sub(1),
            Self::Down => nth.checked_add(1),
        };
        to.filter(|to| *to < many).ok_or(Refused::KeyInhibited)
    }
}
