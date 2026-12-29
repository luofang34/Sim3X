//! What the crew has selected to fly by (sec. 2.1.3 and 2.1.5). Nothing flies by it here: it is what
//! the display has selected too, and either of them sets it for both.

use avionics_base::readings::{Bearing, Feet, Quantity};
use avionics_base::time::Time;
use avionics_systems::selected::{Clicks, KeptAltitude, SelectedAltitude, SelectedHeading, Stage};

/// What can be selected, feet, as at the display (assumed).
const ALTITUDES_FT: [i32; 2] = [-1_000, 50_000];
/// Each click of the knob, feet, as at the display (assumed).
const CLICK_FT: i32 = 100;
/// The present altitude is taken to the nearest of these, feet, as at the display (assumed).
const PRESENT_FT: f64 = 10.0;

/// What its screen says of the selected altitude.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AltitudeBug {
    /// It, feet.
    pub feet: i32,
    /// The aircraft was there and is so far away again that the figures are yellow (sec. 2.1.3.2).
    pub was_left: bool,
    /// The figures are to be seen: while they flash they come and go.
    pub is_lit: bool,
}

/// The heading and the altitude. Until somebody has selected one there is none.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Bugs {
    heading: Option<SelectedHeading>,
    altitude: SelectedAltitude,
}

/// The whole number next to `value`.
const fn whole(value: f64) -> i32 {
    (if value < 0.0 {
        value - 0.5
    } else {
        value + 0.5
    }) as i32
}

impl Bugs {
    /// The selected heading, or track, from 1 to 360 degrees.
    pub(crate) fn heading_deg(&self) -> Option<u16> {
        self.heading.map(SelectedHeading::degrees)
    }

    /// Selects the heading next to `deg`. North may be told as 360, as it is written.
    pub(crate) fn select_heading(&mut self, deg: f64) {
        let deg = if deg >= 360.0 { deg - 360.0 } else { deg };
        self.heading = SelectedHeading::next_to(Bearing(deg)).or(self.heading);
    }

    /// Turns the heading by so many `clicks` of a degree. The first is counted from where the
    /// aircraft points `now_deg` (assumed).
    pub(crate) fn turn_heading(&mut self, clicks: i8, now_deg: Option<f64>) {
        if clicks != 0 {
            let now = now_deg.and_then(|deg| SelectedHeading::next_to(Bearing(deg)));
            let from = self.heading.or(now).unwrap_or_default();
            self.heading = Some(from.turned(clicks));
        }
    }

    /// The selected altitude, feet.
    pub(crate) const fn altitude_ft(&self) -> Option<i32> {
        self.altitude.feet()
    }

    /// Selects the altitude next to `ft`, which starts the alerter anew if it is another.
    pub(crate) fn select_altitude(&mut self, ft: f64) {
        let [least, greatest] = ALTITUDES_FT;
        let feet = Some(whole(ft).clamp(least, greatest));
        if ft.is_finite() && self.altitude_ft() != feet {
            self.altitude = SelectedAltitude::from(KeptAltitude {
                feet,
                ..KeptAltitude::default()
            });
        }
    }

    /// Selects the altitude where the aircraft is, `now_ft`.
    pub(crate) fn select_present_altitude(&mut self, now_ft: f64) {
        self.select_altitude(f64::from(whole(now_ft / PRESENT_FT)) * PRESENT_FT);
    }

    /// Turns the altitude by so many `clicks`. The first is counted from where the aircraft is,
    /// `now_ft`.
    pub(crate) fn turn_altitude(&mut self, clicks: i8, now_ft: Option<f64>) {
        let by = Clicks {
            clicks,
            each_ft: CLICK_FT,
        };
        self.altitude.turn(by, ALTITUDES_FT, now_ft.map(Feet));
    }

    /// The alerter follows the altitude that the crew sees at `now`.
    pub(crate) fn follow(&mut self, now: Time, altitude_ft: Option<f64>) {
        let altitude = altitude_ft.map(Feet).filter(|ft| Feet::exists(ft.0));
        self.altitude.step(now, altitude);
    }

    /// What is shown of the altitude, where `is_lit` says whether what flashes is to be seen.
    pub(crate) fn altitude(&self, is_lit: bool) -> Option<AltitudeBug> {
        Some(AltitudeBug {
            feet: self.altitude_ft()?,
            was_left: self.altitude.stage() == Stage::Left,
            is_lit: is_lit || !self.altitude.flashes(),
        })
    }
}
