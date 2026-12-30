//! How much of the ground a map shows.

use crate::choices::choices;

choices!(
    /// The length of the scale of a map (table 8-2), the shortest first.
    MapRange = Nm5 {
        /// 250 feet.
        Ft250 => "250 FT",
        /// 400 feet.
        Ft400 => "400 FT",
        /// 500 feet.
        Ft500 => "500 FT",
        /// 750 feet.
        Ft750 => "750 FT",
        /// 1,000 feet.
        Ft1000 => "1000 FT",
        /// 1,500 feet.
        Ft1500 => "1500 FT",
        /// 2,500 feet.
        Ft2500 => "2500 FT",
        /// Half a nautical mile.
        Nm0p5 => "0.5 NM",
        /// Three quarters of one.
        Nm0p75 => "0.75 NM",
        /// One.
        Nm1 => "1 NM",
        /// One and a half.
        Nm1p5 => "1.5 NM",
        /// Two and a half.
        Nm2p5 => "2.5 NM",
        /// Four.
        Nm4 => "4 NM",
        /// Five.
        Nm5 => "5 NM",
        /// Seven and a half.
        Nm7p5 => "7.5 NM",
        /// Ten.
        Nm10 => "10 NM",
        /// Fifteen.
        Nm15 => "15 NM",
        /// Twenty-five.
        Nm25 => "25 NM",
        /// Forty.
        Nm40 => "40 NM",
        /// Fifty.
        Nm50 => "50 NM",
        /// Seventy-five.
        Nm75 => "75 NM",
        /// A hundred.
        Nm100 => "100 NM",
        /// A hundred and fifty.
        Nm150 => "150 NM",
        /// Two hundred and fifty.
        Nm250 => "250 NM",
        /// Four hundred.
        Nm400 => "400 NM",
    }
);

/// In a nautical mile.
const FEET: f64 = 6_076.115_5;

/// A key at the right of a map (fig. 4-70 and 8-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zoom {
    /// 'In'.
    In,
    /// 'Out'.
    Out,
}

impl MapRange {
    /// The ring round the aircraft is as many scales away from it (fig. 8-1, 8-17 and 8-19).
    pub const SCALES_IN_RING: f64 = 2.0;

    /// Each, the shortest first.
    pub fn all() -> impl DoubleEndedIterator<Item = Self> {
        Self::ALL.iter().copied()
    }

    /// The shortest that is as long as `miles`, or the longest there is.
    pub fn of_at_least(miles: f64) -> Self {
        let mut all = Self::all();
        let is_enough = |range: &Self| range.nautical_miles() >= miles;
        all.find(is_enough).unwrap_or(Self::Nm400)
    }

    /// Its length.
    pub const fn nautical_miles(self) -> f64 {
        match self {
            Self::Ft250 => 250.0 / FEET,
            Self::Ft400 => 400.0 / FEET,
            Self::Ft500 => 500.0 / FEET,
            Self::Ft750 => 750.0 / FEET,
            Self::Ft1000 => 1_000.0 / FEET,
            Self::Ft1500 => 1_500.0 / FEET,
            Self::Ft2500 => 2_500.0 / FEET,
            Self::Nm0p5 => 0.5,
            Self::Nm0p75 => 0.75,
            Self::Nm1 => 1.0,
            Self::Nm1p5 => 1.5,
            Self::Nm2p5 => 2.5,
            Self::Nm4 => 4.0,
            Self::Nm5 => 5.0,
            Self::Nm7p5 => 7.5,
            Self::Nm10 => 10.0,
            Self::Nm15 => 15.0,
            Self::Nm25 => 25.0,
            Self::Nm40 => 40.0,
            Self::Nm50 => 50.0,
            Self::Nm75 => 75.0,
            Self::Nm100 => 100.0,
            Self::Nm150 => 150.0,
            Self::Nm250 => 250.0,
            Self::Nm400 => 400.0,
        }
    }

    /// The words on the ring round the aircraft.
    pub const fn of_ring(self) -> &'static str {
        match self {
            Self::Ft250 => "500 FT",
            Self::Ft400 => "800 FT",
            Self::Ft500 => "1000 FT",
            Self::Ft750 => "1500 FT",
            Self::Ft1000 => "2000 FT",
            Self::Ft1500 => "3000 FT",
            Self::Ft2500 => "5000 FT",
            Self::Nm0p5 => "1 NM",
            Self::Nm0p75 => "1.5 NM",
            Self::Nm1 => "2 NM",
            Self::Nm1p5 => "3 NM",
            Self::Nm2p5 => "5 NM",
            Self::Nm4 => "8 NM",
            Self::Nm5 => "10 NM",
            Self::Nm7p5 => "15 NM",
            Self::Nm10 => "20 NM",
            Self::Nm15 => "30 NM",
            Self::Nm25 => "50 NM",
            Self::Nm40 => "80 NM",
            Self::Nm50 => "100 NM",
            Self::Nm75 => "150 NM",
            Self::Nm100 => "200 NM",
            Self::Nm150 => "300 NM",
            Self::Nm250 => "500 NM",
            Self::Nm400 => "800 NM",
        }
    }

    /// The longer one of the two.
    pub(crate) fn longer(self, other: Self) -> Self {
        if (self as usize) < other as usize {
            other
        } else {
            self
        }
    }

    /// The shorter one of the two.
    pub(crate) fn shorter(self, other: Self) -> Self {
        if (self as usize) < other as usize {
            self
        } else {
            other
        }
    }

    /// The next that is shorter or longer, if there is one.
    pub(crate) fn turned(self, zoom: Zoom) -> Option<Self> {
        let place = self as usize;
        let next = match zoom {
            Zoom::In => place.checked_sub(1)?,
            Zoom::Out => place.checked_add(1)?,
        };
        Self::ALL.get(next).copied()
    }
}
