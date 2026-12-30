//! How much of the ground a map shows.

/// The lengths that the scale of a map has: in nautical miles, and as they are written
/// (table 8-2).
const RANGES: [(f64, &str); 25] = [
    (250.0 / FEET, "250 FT"),
    (400.0 / FEET, "400 FT"),
    (500.0 / FEET, "500 FT"),
    (750.0 / FEET, "750 FT"),
    (1_000.0 / FEET, "1000 FT"),
    (1_500.0 / FEET, "1500 FT"),
    (2_500.0 / FEET, "2500 FT"),
    (0.5, "0.5 NM"),
    (0.75, "0.75 NM"),
    (1.0, "1 NM"),
    (1.5, "1.5 NM"),
    (2.5, "2.5 NM"),
    (4.0, "4 NM"),
    (5.0, "5 NM"),
    (7.5, "7.5 NM"),
    (10.0, "10 NM"),
    (15.0, "15 NM"),
    (25.0, "25 NM"),
    (40.0, "40 NM"),
    (50.0, "50 NM"),
    (75.0, "75 NM"),
    (100.0, "100 NM"),
    (150.0, "150 NM"),
    (250.0, "250 NM"),
    (400.0, "400 NM"),
];
/// In a nautical mile.
const FEET: f64 = 6_076.115_5;

/// How long the scale of a map is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MapRange(usize);

/// A key at the right of a map (fig. 4-70 and 8-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zoom {
    /// 'In'.
    In,
    /// 'Out'.
    Out,
}

impl MapRange {
    /// Each, the shortest first.
    pub fn all() -> impl Iterator<Item = Self> {
        (0..RANGES.len()).map(Self)
    }

    /// The shortest that is as long as `miles`, or the longest there is.
    pub fn of_at_least(miles: f64) -> Self {
        let mut all = Self::all();
        let is_enough = |range: &Self| range.nautical_miles() >= miles;
        all.find(is_enough).unwrap_or(Self(RANGES.len() - 1))
    }

    /// Its length.
    pub fn nautical_miles(self) -> f64 {
        RANGES.get(self.0).map_or(1.0, |range| range.0)
    }

    /// How it is written at the scale.
    pub fn as_str(self) -> &'static str {
        RANGES.get(self.0).map_or("", |range| range.1)
    }

    /// The next that is shorter or longer, if there is one.
    pub(crate) fn turned(self, zoom: Zoom) -> Option<Self> {
        let next = match zoom {
            Zoom::In => self.0.checked_sub(1)?,
            Zoom::Out => self.0.checked_add(1)?,
        };
        RANGES.get(next).map(|_| Self(next))
    }
}
