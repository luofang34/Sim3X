//! Navigation source and wind data shown on the HSI page (190-01112-12 Rev. M, sec. 2.2 and 2.3).

/// Which navigation source drives the HSI course deviation indicator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NavKind {
    /// Satellite navigation (magenta symbology).
    #[default]
    Gps,
    /// Ground-based VOR receiver (green symbology).
    Vor,
    /// Localizer receiver (green symbology).
    Loc,
}

/// Sense of the TO/FROM indicator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToFrom {
    /// The selected course leads toward the active waypoint or station.
    To,
    /// The selected course leads away from the active waypoint or station.
    From,
}

/// Source feeding a bearing pointer on the HSI page (sec. 2.2.1.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BearingKind {
    /// Active GPS waypoint.
    Gps,
    /// Tuned VOR station.
    Vor,
    /// Tuned localizer.
    Loc,
    /// Nearest airport.
    NearestAirport,
    /// Best airport within gliding distance.
    BestAirport,
}

/// One bearing pointer reading on the HSI page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BearingPointer {
    /// Source driving this pointer.
    pub kind: BearingKind,
    /// Magnetic bearing toward the target, degrees; `None` while unavailable.
    pub bearing_deg: Option<f64>,
    /// Distance to the target, nautical miles, when known.
    pub distance_nm: Option<f64>,
}

/// Course deviation and waypoint guidance from the external navigator (sec. 2.2 and 2.3.1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Nav {
    /// Selected navigation source.
    pub kind: NavKind,
    /// Selected course or desired track, degrees magnetic.
    pub course_deg: Option<f64>,
    /// Lateral deviation as a fraction of full scale, right positive; `None` while invalid.
    pub deviation: Option<f64>,
    /// TO/FROM flag when valid.
    pub to_from: Option<ToFrom>,
    /// Distance to the active waypoint or station, nautical miles, when known.
    pub distance_nm: Option<f64>,
    /// GPS CDI scale/mode annunciation (for example `"ENR"`, `"TERM"`, `"LPV"`), when active.
    pub scale: Option<&'static str>,
    /// Bearing pointers 1 (single-line) and 2 (double-line).
    pub bearings: [Option<BearingPointer>; 2],
}

/// Wind speed and magnetic direction from which the wind blows (fig. 2-33).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wind {
    /// Wind speed, knots.
    pub speed_kt: f64,
    /// Magnetic direction the wind blows from, degrees.
    pub from_deg: f64,
}
