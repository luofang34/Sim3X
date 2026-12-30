//! What its knob and its key open over the page (sec. 1.4.2, 1.5.1, 1.5.2 and 1.6).

/// A main page of the unit (sec. 1.5.1, figs. 1-13 and 1-14).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    /// Attitude, airspeed, altitude and heading strip.
    #[default]
    Pfd,
    /// Rotating compass card with heading/track and selected bug.
    Hsi,
}

/// A box of the menu, in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuItem {
    /// Leaves the menu.
    Back,
    /// Opens the list of messages. It is there while there are any.
    Message,
    /// Goes on to select a heading, or a track where the unit has no heading.
    Heading,
    /// Goes on to select an altitude.
    Altitude,
    /// Switches between the PFD and HSI pages (figs. 1-15 and 1-16).
    Page,
}

impl MenuItem {
    /// All of them, from the left.
    pub const ALL: [Self; 5] = [
        Self::Back,
        Self::Message,
        Self::Heading,
        Self::Altitude,
        Self::Page,
    ];

    /// Those of the menu that has the one for messages or not, and the page switch or not.
    pub fn of(has_message: bool, has_hsi: bool) -> impl DoubleEndedIterator<Item = Self> + Clone {
        let all = Self::ALL.into_iter();
        all.filter(move |item| {
            (has_message || *item != Self::Message) && (has_hsi || *item != Self::Page)
        })
    }

    /// The one that lies `clicks` to the right of this one. At the ends the cursor stops (assumed).
    pub(crate) fn turned(self, clicks: i32, has_message: bool, has_hsi: bool) -> Self {
        let many = usize::try_from(clicks.unsigned_abs()).unwrap_or(usize::MAX);
        let on = |items: &mut dyn Iterator<Item = Self>| {
            let mut last = self;
            for item in items.skip_while(|item| *item != self).skip(1).take(many) {
                last = item;
            }
            last
        };
        if clicks < 0 {
            on(&mut Self::of(has_message, has_hsi).rev())
        } else {
            on(&mut Self::of(has_message, has_hsi))
        }
    }
}

/// What is open.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Window {
    /// The menu, with the cursor on this box.
    Menu(MenuItem),
    /// The list of messages.
    Messages,
    /// A heading, or a track, is selected.
    Heading,
    /// An altitude is selected.
    Altitude,
    /// The light of the screen is set.
    Light,
}

/// The light of the screen as it is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LightLevel {
    /// It follows the light in the cockpit.
    #[default]
    Auto,
    /// The crew has set it to this many percent.
    ByHand(u8),
}

/// The step of the light with each click of the knob, and the least that can be set, percent. Both
/// are assumed; with none at all nobody could see how to set it again.
const LIGHT_STEP: i32 = 5;

impl LightLevel {
    /// It, from none at zero to all at one, in a cockpit where `auto` suits it.
    pub(crate) fn of(self, auto: Option<f64>) -> Option<f64> {
        match self {
            Self::Auto => auto,
            Self::ByHand(percent) => Some(f64::from(percent) / 100.0),
        }
    }

    /// It after so many `clicks` of the knob, which begin where it is now.
    pub(crate) fn turned(self, clicks: i32, auto: Option<f64>) -> Self {
        let now = match self {
            Self::Auto => (auto.unwrap_or(1.0) * 100.0 + 0.5) as i32,
            Self::ByHand(percent) => i32::from(percent),
        };
        let turned = now.saturating_add(clicks.saturating_mul(LIGHT_STEP));
        // What it had by itself need not lie on a step.
        let on_step = turned.saturating_add(LIGHT_STEP / 2) / LIGHT_STEP * LIGHT_STEP;
        let percent = u8::try_from(on_step.clamp(LIGHT_STEP, 100)).unwrap_or(100);
        Self::ByHand(percent)
    }
}
