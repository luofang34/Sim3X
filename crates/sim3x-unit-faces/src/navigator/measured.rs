//! Values with their units, which stand in smaller letters behind the figures (fig. 1-22, 4-53, 6-7,
//! 12-5, 14-5 to 14-8, 14-14 to 14-36, 14-37 to 14-44 and 15-23).

use sim_glass::{Canvas, PageCaps, Point, Text};

/// The units of the values on the pages, and what a time is counted from.
const UNITS: [&str; 22] = [
    "NM", "KM", "SM", "FT", "M", "KT", "KPH", "MPH", "FPM", "MPS", "IN", "HPA", "MB", "GAL", "IG",
    "LT", "LB", "KG", "LCL", "UTC", "AM", "PM",
];
/// The scales of a temperature. The sign before them stands with the figures.
const SCALES: [&str; 2] = ["C", "F"];
const DEGREES: char = '\u{b0}';
/// What makes a flow of an amount of fuel. A unit can also be counted for one of another.
const HOUR: &str = "HR";
/// How tall a unit is at most, of the figures before it.
const TALL: f32 = 0.8;

/// Letters `words` in no more than `room`, each unit in them smaller than its figures.
///
/// A unit is known by the space before it, so that a name such as 15M is not taken for a value.
pub(super) fn measured(canvas: &mut Canvas<'_>, at: Point, style: Text, room: f32, words: &str) {
    lettered(canvas, at, (style, room), (words, &parts(words)));
}

/// The same for what ends a leg that leads to no waypoint: an altitude has no space in it.
pub(super) fn leg_end(canvas: &mut Canvas<'_>, at: Point, style: Text, room: f32, words: &str) {
    let figures = words
        .strip_suffix("FT")
        .filter(|figures| figures.ends_with(is_figure));
    let parts = figures.map_or_else(
        || vec![(words, false)],
        |figures| vec![(figures, false), ("FT", true)],
    );
    lettered(canvas, at, (style, room), (words, &parts));
}

fn lettered(
    canvas: &mut Canvas<'_>,
    at: Point,
    (style, room): (Text, f32),
    (words, parts): (&str, &[(&str, bool)]),
) {
    let fitting = canvas.fitting(style, room, words);
    let has_unit = parts.iter().any(|(_, is_unit)| *is_unit);
    if !has_unit || canvas.width(fitting, words) > room {
        return canvas.text_fitted(at, style, room, words);
    }
    let unit = fitting.sized(below(fitting.size));
    let runs: Vec<_> = parts
        .iter()
        .map(|(words, is_unit)| (if *is_unit { unit } else { fitting }, *words))
        .collect();
    canvas.runs(at, style.align, &runs);
}

/// The height of a unit behind figures of this `size`.
fn below(size: f32) -> f32 {
    let smaller = PageCaps::ALL.into_iter().rev();
    let mut fitting = smaller.skip_while(|cap| *cap > size * TALL);
    fitting.next().unwrap_or(size)
}

const fn is_figure(sign: char) -> bool {
    sign.is_ascii_digit() || sign == '_'
}

/// The parts of `words` one after another, each with whether it is a unit.
fn parts(words: &str) -> Vec<(&str, bool)> {
    let mut parts = Vec::new();
    let mut rest = words;
    while let Some((figures, unit, behind)) = around_unit(rest) {
        parts.extend([(figures, false), (unit, true)]);
        rest = behind;
    }
    if !rest.is_empty() {
        parts.push((rest, false));
    }
    parts
}

/// What stands before the first unit in `words`, that unit with its space, and what is behind it.
fn around_unit(words: &str) -> Option<(&str, &str, &str)> {
    words.match_indices(is_figure).find_map(|(at, _)| {
        let (_, rest) = words.split_at_checked(at + 1)?;
        let (before, long) = unit_in(rest)?;
        let (figures, rest) = words.split_at_checked(at + 1 + before)?;
        let (unit, behind) = rest.split_at_checked(long)?;
        Some((figures, unit, behind))
    })
}

/// How much of the `rest` behind a figure belongs to the figures, and how long the unit after that
/// is with its space.
fn unit_in(rest: &str) -> Option<(usize, usize)> {
    let (before, space, named, units) = match rest.strip_prefix(DEGREES) {
        Some(scale) => (DEGREES.len_utf8(), 0, scale, &SCALES[..]),
        None => (0, 1, rest.strip_prefix(' ')?, &UNITS[..]),
    };
    let long = named.find(|sign: char| !sign.is_alphanumeric());
    let (name, behind) = named.split_at_checked(long.unwrap_or(named.len()))?;
    let whole = name.len() + for_each(behind);
    units.contains(&name).then_some((before, space + whole))
}

/// How long the unit is, with the stroke before it, for one of which the unit before it counts.
fn for_each(behind: &str) -> usize {
    let Some(rest) = behind.strip_prefix('/') else {
        return 0;
    };
    let long = rest.find(|sign: char| !sign.is_alphanumeric());
    let name = rest.split_at(long.unwrap_or(rest.len())).0;
    if name == HOUR || UNITS.contains(&name) {
        name.len() + 1
    } else {
        0
    }
}

/// Whether `words` are a unit as it is lettered behind figures.
#[cfg(test)]
pub(crate) fn is_unit(words: &str) -> bool {
    let words = words.trim_start();
    let [name, behind] = words.find('/').map_or([words, ""], |at| {
        let (name, behind) = words.split_at(at);
        [name, behind]
    });
    let is_whole = for_each(behind) == behind.len();
    is_whole && (UNITS.contains(&name) || SCALES.contains(&name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_unit_is_told_from_a_name() {
        let cut = |words| parts(words).into_iter().collect::<Vec<_>>();
        assert_eq!(cut("12.5 NM"), [("12.5", false), (" NM", true)]);
        assert_eq!(cut("____ NM"), [("____", false), (" NM", true)]);
        let wind = [("256\u{b0} 15", false), (" KT", true)];
        assert_eq!(cut("256\u{b0} 15 KT"), wind);
        let sizes = [
            ("8703", false),
            (" FT", true),
            (" x 150", false),
            (" FT", true),
        ];
        assert_eq!(cut("8703 FT x 150 FT"), sizes);
        assert_eq!(
            cut("0.3 NM L"),
            [("0.3", false), (" NM", true), (" L", false)]
        );
        assert_eq!(cut("29.90 IN"), [("29.90", false), (" IN", true)]);
        assert_eq!(cut("12.5 GAL/HR"), [("12.5", false), (" GAL/HR", true)]);
        assert_eq!(cut("0.2 NM/LB"), [("0.2", false), (" NM/LB", true)]);
        assert_eq!(cut("-7\u{b0}C"), [("-7\u{b0}", false), ("C", true)]);
        let sun = [
            ("14:08", false),
            (" LCL", true),
            (" / 01:53", false),
            (" LCL", true),
        ];
        assert_eq!(cut("14:08 LCL / 01:53 LCL"), sun);
        for name in [
            "15M",
            "KSLE",
            "BTG247 / 17",
            "UTC -7",
            "18 MILES",
            "073\u{b0}T",
            "",
        ] {
            assert!(cut(name).iter().all(|(_, is_unit)| !is_unit), "{name}");
        }
    }

    #[test]
    fn a_unit_is_smaller_than_every_height_of_figures() {
        for size in PageCaps::ALL.into_iter().skip(2) {
            let unit = below(size);
            assert!((0.6..=TALL).contains(&(unit / size)), "{size}: {unit}");
        }
    }
}
