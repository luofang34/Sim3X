//! The letters of the points on a map: how high they are, and the names airports have under
//! their identifiers where a map is close enough.

use std::collections::BTreeMap;

use sim_glass::{MapProjection, PageCaps, Point, Rect, pt};

use avionics_base::navdata::{AirportMark, AirportSize, PointKind, Site, Usage};

use super::super::super::symbols::Ground;
use super::Room;

/// Letters a line of a name has at most, unless a single word has more.
const LETTERS: usize = 11;
/// Lines of a name at most.
const LINES: usize = 3;
/// From one line of a name to the next, and from the identifier to the first of them, as
/// parts of the height of the name's letters.
const LINE: f32 = 1.85;
const TO_IDENT: f32 = 2.05;
/// The mean width of a letter, as a part of its height.
const LETTER_WIDE: f32 = 0.9;
/// From the edge of the symbol of an airport to the middle of the letters over it, pixels.
pub(super) const AIRPORT_GAP: f32 = 10.0;
/// The least room a symbol takes across, pixels.
const LEAST_WIDE: f32 = 34.0;

/// The heights of the identifiers of a navaid, and of a fix or a place the pilot stored.
pub(super) const NAVAID_CAP: f32 = PageCaps::SMALL;
pub(super) const PLACE_CAP: f32 = PageCaps::UNIT;

/// How the points of a map are lettered.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Letters {
    /// What they stand on.
    pub(crate) ground: Ground,
    /// How large the crew wants those beside airports and visual reporting points, of the size
    /// that they have by themselves.
    pub(crate) airports: f32,
    /// The same of those beside all other points.
    pub(crate) others: f32,
}

impl Letters {
    const fn factor(&self, kind: PointKind) -> f32 {
        match kind {
            PointKind::Airport | PointKind::VisualPoint => self.airports,
            _ => self.others,
        }
    }
}

/// The height of the identifier of an airport: the more matters, the higher.
pub(super) fn airport_cap(mark: &AirportMark) -> f32 {
    if mark.usage == Usage::Private || mark.site == Site::Heliport {
        return PageCaps::UNIT;
    }
    match mark.size() {
        AirportSize::Large | AirportSize::Medium => PageCaps::LABEL,
        AirportSize::Small => PageCaps::SMALL,
    }
}

/// `cap` as the pilot wants the letters beside a point of `kind`: the height of the table
/// nearest to it. None is smaller than the names.
pub(super) fn chosen(letters: &Letters, kind: PointKind, cap: f32) -> f32 {
    let wanted = cap * letters.factor(kind);
    let off = |cap: &f32| (cap - wanted).abs();
    let caps = PageCaps::ALL.into_iter();
    let caps = caps.filter(|cap| *cap >= PageCaps::UNIT);
    caps.min_by(|a, b| off(a).total_cmp(&off(b))).unwrap_or(cap)
}

/// About how wide `text` is with letters of the height `cap`, and the room its symbol takes
/// at least.
pub(super) fn wide(text: &str, cap: f32) -> f32 {
    let letters = text.chars().count() as f32 * LETTER_WIDE * cap;
    (letters + 2.0).max(LEAST_WIDE)
}

/// How a name stands over its airport.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Name {
    pub(crate) lines: Vec<String>,
    /// Height of its letters, pixels.
    pub(crate) cap: f32,
}

impl Name {
    /// The name `text` in letters of the height `cap`.
    fn of(text: &str, cap: f32) -> Self {
        let mut lines: Vec<String> = Vec::new();
        for word in text.split_whitespace() {
            let full = lines.len() == LINES;
            match lines.last_mut() {
                Some(line) if line.len() + 1 + word.len() <= LETTERS => {
                    line.push(' ');
                    line.push_str(word);
                }
                _ if full => break,
                _ => lines.push(word.to_owned()),
            }
        }
        Self { lines, cap }
    }

    /// The middles of its lines over the middle of the last, the first line first.
    pub(crate) fn heights(&self) -> impl Iterator<Item = f32> + use<> {
        let line = self.cap * LINE;
        (0..self.lines.len())
            .rev()
            .map(move |below| below as f32 * line)
    }

    /// How far the middle of the identifier stands over the middle of the last line.
    pub(crate) fn high(&self) -> f32 {
        let first = self.heights().next().unwrap_or(0.0);
        first + self.cap * TO_IDENT
    }

    /// What it covers together with its identifier `ident` of the height `cap`, when the
    /// middle of its last line is at `foot`.
    fn plate(&self, foot: Point, (ident, cap): (&str, f32)) -> Rect {
        let widths = self.lines.iter().map(|line| wide(line, self.cap));
        let across = widths.fold(wide(ident, cap), f32::max);
        let top = foot.y - self.high() - cap / 2.0 - 1.0;
        let bottom = foot.y + self.cap / 2.0 + 1.0;
        Rect::new(foot.x - across / 2.0, top, across, bottom - top)
    }
}

/// The names of the airports `named` there is a place for in `room`, by the identifiers of their
/// airports. Each takes its place from those after it.
pub(super) fn placed<'a>(
    map: &MapProjection,
    named: impl Iterator<Item = &'a AirportMark>,
    letters: &Letters,
    room: &mut Room,
) -> BTreeMap<String, Name> {
    let mut names = BTreeMap::new();
    for mark in named {
        let point = &mark.point;
        let at = map.project(point.at.lat_deg, point.at.lon_deg);
        let caps = [airport_cap(mark), PageCaps::UNIT];
        let [ident, under] = caps.map(|cap| chosen(letters, point.kind, cap));
        let name = Name::of(&point.name, under);
        let foot = pt(at.x, at.y - super::points::AIRPORT_PX - AIRPORT_GAP);
        let plate = name.plate(foot, (&point.ident, ident));
        let shown = !name.lines.is_empty() && map.rect.contains(at);
        if shown && room.take_name(at, plate) {
            names.insert(point.ident.to_string(), name);
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_broken_between_its_words() {
        let lines = |text| Name::of(text, 8.0).lines;
        assert_eq!(lines("VINLAND VALLEY"), ["VINLAND", "VALLEY"]);
        assert_eq!(lines("JOHNSON CO EXECUTIVE"), ["JOHNSON CO", "EXECUTIVE"]);
        assert_eq!(lines("NEW CENTURY AIRCENTER"), ["NEW CENTURY", "AIRCENTER"]);
        assert_eq!(lines("A B C D E F G H"), ["A B C D E F", "G H"]);
        let long = lines("GEORGE WASHINGTON CARVER MEMORIAL REGIONAL");
        assert_eq!(long, ["GEORGE", "WASHINGTON", "CARVER"]);
        assert!(lines("").is_empty());
    }
}
