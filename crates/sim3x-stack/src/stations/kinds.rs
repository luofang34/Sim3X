//! The words of a database in the room that the navigator has for them.

use alloc::string::String;
use alloc::vec::Vec;

use sim3x_avionics::navdata::PointKind;
use sim3x_navigator::{Text, WaypointKind};

/// How services are written under a frequency. The short names are assumed: they are those in
/// common use.
const SHORT: [(&str, &str); 7] = [
    ("Tower", "TWR"),
    ("Ground", "GND"),
    ("Clearance", "CLR"),
    ("Approach", "APP"),
    ("Departure", "DEP"),
    ("Center", "ARTCC"),
    ("ATIS", "ATIS"),
];

/// As much of `text` as there is room for, without the signs that the unit does not have.
pub(crate) fn cut<const N: usize>(text: &str) -> Text<N> {
    let mut signs = [0; N];
    let mut count = 0_usize;
    let known = |sign: &u8| *sign == b' ' || sign.is_ascii_graphic();
    for (place, sign) in signs.iter_mut().zip(text.trim().bytes().filter(known)) {
        *place = sign;
        count = count.saturating_add(1);
    }
    let kept = signs
        .get(..count)
        .and_then(|kept| str::from_utf8(kept).ok());
    Text::new(kept.unwrap_or_default().trim_end()).unwrap_or(Text::EMPTY)
}

/// The kind of a station that offers `service`, before whose name its call sign may stand.
pub(super) fn kind(service: &str) -> Text<8> {
    let short = SHORT.iter().find(|(long, _)| service.contains(long));
    short.map_or_else(
        || Text::new(service).unwrap_or_else(|_| cut(service.split(' ').next().unwrap_or(service))),
        |(_, short)| cut(short),
    )
}

/// What a point is to the navigator. A place that is no waypoint of its own, such as the threshold
/// at which an approach ends, is an intersection to it.
pub(crate) fn waypoint_kind(kind: PointKind) -> WaypointKind {
    named_kind(kind).unwrap_or(WaypointKind::Intersection)
}

/// The same for a point that the crew can call by its identifier. None for one that it cannot.
pub(super) const fn named_kind(kind: PointKind) -> Option<WaypointKind> {
    match kind {
        PointKind::Airport => Some(WaypointKind::Airport),
        PointKind::Vor => Some(WaypointKind::Vor),
        PointKind::Ndb => Some(WaypointKind::Ndb),
        PointKind::Fix => Some(WaypointKind::Intersection),
        PointKind::VisualPoint => Some(WaypointKind::Visual),
        PointKind::User => Some(WaypointKind::User),
        PointKind::Runway | PointKind::City | PointKind::Centre | PointKind::FlightService => None,
    }
}

/// The points of the databases that are waypoints of `kind`.
pub(super) const fn point_kind(kind: WaypointKind) -> PointKind {
    match kind {
        WaypointKind::Airport => PointKind::Airport,
        WaypointKind::Vor => PointKind::Vor,
        WaypointKind::Ndb => PointKind::Ndb,
        WaypointKind::Intersection => PointKind::Fix,
        WaypointKind::Visual => PointKind::VisualPoint,
        WaypointKind::User => PointKind::User,
    }
}

/// What else is published of a frequency, in one line.
pub(super) fn notes<'a>(notes: impl IntoIterator<Item = &'a String>) -> Option<Text<48>> {
    let notes: Vec<&str> = notes.into_iter().map(String::as_str).collect();
    (!notes.is_empty()).then(|| cut(&notes.join(", ")))
}
