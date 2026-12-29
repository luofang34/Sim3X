//! A time that is being entered for the timer that counts down (190-01499-00 Rev. H, sec. 2.4 and
//! 3.2). The guide says that figures are entered there and not how; it is taken to go as with a
//! code, from the first place on.

use sim3x_lines::Refused;

/// Two places each for hours, minutes and seconds.
pub(crate) const PLACES: usize = 6;

/// What a figure in each place is worth, seconds.
const WORTH_S: [u32; PLACES] = [36_000, 3_600, 600, 60, 10, 1];

/// The figures entered so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct TimeEntry {
    places: [Option<u8>; PLACES],
}

impl TimeEntry {
    /// Puts `digit` into the next place. There are no more than 59 minutes and 59 seconds.
    pub(crate) fn press(&mut self, digit: u8) -> Result<(), Refused> {
        let nth = self.places.iter().position(Option::is_none);
        let most = if matches!(nth, Some(2 | 4)) { 5 } else { 9 };
        let place = self.places.iter_mut().find(|place| place.is_none());
        let place = place.filter(|_| digit <= most);
        *place.ok_or(Refused::KeyInhibited)? = Some(digit);
        Ok(())
    }

    /// One place back. On the first place there is no entry any more.
    pub(crate) fn back(mut self) -> Option<Self> {
        let last = self.places.iter_mut().rev().find(|place| place.is_some())?;
        *last = None;
        Some(self)
    }

    /// The time that was entered, seconds. A place that is not filled counts as zero (assumed).
    pub(crate) fn seconds(self) -> u32 {
        let places = self.places.into_iter().zip(WORTH_S);
        places
            .map(|(digit, worth)| u32::from(digit.unwrap_or(0)) * worth)
            .sum()
    }

    /// The places, of which those that are not filled have none.
    pub(crate) const fn places(self) -> [Option<u8>; PLACES] {
        self.places
    }
}
