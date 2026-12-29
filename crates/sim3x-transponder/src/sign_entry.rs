//! A flight identification that is being entered on the unit (190-01499-00 Rev. H, sec. 3.1).

use sim3x_lines::{FlightId, Refused};

/// Places there are for signs.
pub(crate) const PLACES: usize = 8;

/// What each key from 0 to 9 enters: its figure, and with more presses the letters that figure
/// 3-2 has over it. That the figure comes first follows from sec. 2.4, where the keys 8 and 9
/// enter their figures; that the letters are reached with more presses is assumed.
const KEYS: [&[u8]; 10] = [
    b"0ABC", b"1DEF", b"2GHI", b"3JKL", b"4MNO", b"5PQR", b"6STU", b"7VWX", b"8YZ", b"9",
];

/// The key that was pressed last, as long as another press would change its sign.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pressed {
    key: u8,
    times: usize,
    for_s: f64,
}

/// The signs entered so far.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct SignEntry {
    places: [Option<u8>; PLACES],
    last: Option<Pressed>,
}

impl SignEntry {
    /// Takes a press of the key `digit`.
    pub(crate) fn press(&mut self, digit: u8) -> Result<(), Refused> {
        let signs = KEYS.get(usize::from(digit)).ok_or(Refused::KeyInhibited)?;
        let again = self.last.filter(|last| last.key == digit);
        let times = again.map_or(0, |last| last.times.wrapping_add(1) % signs.len());
        let place = if again.is_some() {
            self.places.iter_mut().rev().find(|place| place.is_some())
        } else {
            self.places.iter_mut().find(|place| place.is_none())
        };
        *place.ok_or(Refused::KeyInhibited)? = signs.get(times).copied();
        self.last = Some(Pressed {
            key: digit,
            times,
            for_s: 0.0,
        });
        Ok(())
    }

    /// Lets `dt_s` go by. After `limit_s` the same key enters another sign.
    pub(crate) fn pass(&mut self, dt_s: f64, limit_s: f64) {
        self.last = self.last.and_then(|last| {
            let for_s = last.for_s + dt_s;
            (for_s < limit_s).then_some(Pressed { for_s, ..last })
        });
    }

    /// One place back. On the first place there is no entry any more.
    pub(crate) fn back(mut self) -> Option<Self> {
        let last = self.places.iter_mut().rev().find(|place| place.is_some())?;
        *last = None;
        self.last = None;
        Some(self)
    }

    /// The identification that was entered. One without a sign is none.
    pub(crate) fn id(self) -> Result<FlightId, Refused> {
        let mut signs = [0; PLACES];
        let mut count = 0_usize;
        for (sign, place) in signs.iter_mut().zip(self.places.into_iter().flatten()) {
            *sign = place;
            count = count.wrapping_add(1);
        }
        let signs = signs.get(..count).filter(|signs| !signs.is_empty());
        let text = signs.and_then(|signs| str::from_utf8(signs).ok());
        FlightId::new(text.ok_or(Refused::KeyInhibited)?)
    }

    /// The places, of which those that are not filled have none.
    pub(crate) const fn places(self) -> [Option<u8>; PLACES] {
        self.places
    }
}
