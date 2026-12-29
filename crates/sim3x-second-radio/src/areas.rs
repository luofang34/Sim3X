//! Where things stand on the screen.

/// The front, height and width in inches (RSC-001).
pub const FRONT_IN: [f64; 2] = [1.35, 6.25];
/// The diagonal of the screen, inches (RSC-001).
pub const SCREEN_DIAGONAL_IN: f64 = 3.2;
/// The whole screen. Its size in units is assumed (RSC-002): it is scaled to the lit area.
pub const SCREEN: Area = Area::new([0, 480], [0, 124]);

/// Where the active windows end and the standby windows begin, as in the figures of
/// 190-02766-02, "Data Size & Position": both have room for a name under the frequency.
const MIDDLE: u16 = 56;
/// Where the standby windows end and the bar begins (RSC-005).
const FOOT: u16 = 103;

/// A part of the screen, in units from its upper left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    /// Its left edge.
    pub left: u16,
    /// Its upper edge.
    pub top: u16,
    /// Its right edge.
    pub right: u16,
    /// Its lower edge.
    pub bottom: u16,
}

impl Area {
    const fn new([left, right]: [u16; 2], [top, bottom]: [u16; 2]) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }
}

/// Where the parts of the screen lie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    /// The names of the two soft keys, the upper first.
    pub soft_keys: [Area; 2],
    /// The active window of the radio for speech.
    pub com_active: Area,
    /// Its standby window, below.
    pub com_standby: Area,
    /// The active window of the receiver for navigation, while no page is open.
    pub nav_active: Option<Area>,
    /// The place below it: the standby window or what stands there instead.
    pub nav_lower: Option<Area>,
    /// The open page.
    pub page: Option<Area>,
    /// The bar at the foot.
    pub bar: Area,
}

impl Layout {
    /// The places while a page is open, or while none is (RSC-003, RSC-004, RSC-006).
    pub const fn of(is_page_open: bool) -> Self {
        let whole = [SCREEN.top, SCREEN.bottom];
        let com = if is_page_open { [60, 222] } else { [60, 268] };
        let nav = [275, SCREEN.right];
        let bar = if is_page_open {
            com
        } else {
            [60, SCREEN.right]
        };
        Self {
            soft_keys: [
                Area::new([0, 58], [0, 62]),
                Area::new([0, 58], [62, SCREEN.bottom]),
            ],
            com_active: Area::new(com, [0, MIDDLE]),
            com_standby: Area::new(com, [MIDDLE, FOOT]),
            nav_active: if is_page_open {
                None
            } else {
                Some(Area::new(nav, [0, MIDDLE]))
            },
            nav_lower: if is_page_open {
                None
            } else {
                Some(Area::new(nav, [MIDDLE, FOOT]))
            },
            page: if is_page_open {
                Some(Area::new([224, SCREEN.right], whole))
            } else {
                None
            },
            bar: Area::new(bar, [FOOT, SCREEN.bottom]),
        }
    }
}
