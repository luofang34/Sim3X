//! Values with their units, which stand in smaller letters behind the figures (fig. 1-22, 4-53, 6-7,
//! 12-5, 14-5 to 14-8, 14-14 to 14-36, 14-37 to 14-44 and 15-23), and the dashes for one that is not
//! known, which stand apart (fig. 6-7 to 6-9, 14-25, 14-29 and 14-50).

use sim_glass::{Align, Canvas, PageCaps, Point, Rgba8, Text, Theme, pt};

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

/// The sign for a figure or a letter that is not known.
pub(super) const DASH: char = '_';
/// The edge round letters on a map.
const RIM: (f32, Rgba8) = (1.6, Theme::BLACK);
/// How long a dash is, of the room for one.
const SHORT: f32 = 0.82;

/// Letters `words` in no more than `room`, each unit in them smaller than its figures, and each dash
/// apart from the next.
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
    let is_plain = parts.iter().all(|(_, is_unit)| !is_unit) && !words.contains(DASH);
    if is_plain || canvas.width(fitting, words) > room {
        return canvas.text_fitted(at, style, room, words);
    }
    let runs = in_styles(canvas, fitting, parts);
    canvas.runs(at, style.align, &runs);
}

/// The `parts` of words one after another, each with how it is lettered where the figures have this
/// `style`: units smaller, and dashes apart.
fn in_styles<'a>(
    canvas: &mut Canvas<'_>,
    style: Text,
    parts: &[(&'a str, bool)],
) -> Vec<(Text, &'a str)> {
    let unit = style.sized(below(style.size));
    let dash = of_dashes(canvas, style);
    let mut runs = Vec::new();
    for (words, is_unit) in parts {
        if *is_unit {
            runs.push((unit, *words));
        } else {
            let split = by_dashes(words).into_iter();
            runs.extend(split.map(|(is_dash, words)| (if is_dash { dash } else { style }, words)));
        }
    }
    runs
}

/// Letters `words` as [`measured`] does, with a dark edge round each letter, so that they read over
/// a map.
pub(super) fn rimmed(canvas: &mut Canvas<'_>, at: Point, style: Text, words: &str) {
    let runs = in_styles(canvas, style, &parts(words)).into_iter();
    let runs: Vec<_> = runs
        .map(|(run, words)| (run, canvas.width(run, words), words))
        .collect();
    let whole: f32 = runs.iter().map(|(_, wide, _)| wide).sum();
    let mut x = match style.align {
        Align::Left => at.x,
        Align::Centre => at.x - whole / 2.0,
        Align::Right => at.x - whole,
    };
    for (run, wide, words) in runs {
        // It stands on the line of its figures.
        let y = at.y + (style.size - run.size) / 2.0;
        canvas.rimmed_text(pt(x, y), run.left(), RIM, words);
        x += wide;
    }
}

/// How dashes are lettered that stand for letters of this `style`. Those of a face make one line:
/// smaller ones leave a gap in the same room.
pub(super) fn of_dashes(canvas: &mut Canvas<'_>, style: Text) -> Text {
    let wide = canvas.width(style, DASH.encode_utf8(&mut [0; 4]));
    style.sized(style.size * SHORT).in_cells(wide)
}

/// What stands `behind` figures of this `style`: what belongs to them, and a unit in its own.
pub(super) fn split_unit(style: Text, behind: &str) -> [(Text, &str); 2] {
    let at = unit_in(behind).map_or(behind.len(), |(before, _)| before);
    let (figures, unit) = behind.split_at(at);
    [(style, figures), (style.sized(below(style.size)), unit)]
}

/// `words` cut where dashes begin and end, each part with whether it is of them.
fn by_dashes(words: &str) -> Vec<(bool, &str)> {
    let mut parts = Vec::new();
    let mut rest = words;
    while !rest.is_empty() {
        let is_dash = rest.starts_with(DASH);
        let long = rest.find(|sign| (sign == DASH) != is_dash);
        let (part, behind) = rest.split_at(long.unwrap_or(rest.len()));
        parts.push((is_dash, part));
        rest = behind;
    }
    parts
}

/// The height of a unit behind figures of this `size`.
fn below(size: f32) -> f32 {
    let smaller = PageCaps::ALL.into_iter().rev();
    let mut fitting = smaller.skip_while(|cap| *cap > size * TALL);
    fitting.next().unwrap_or(size)
}

const fn is_figure(sign: char) -> bool {
    sign.is_ascii_digit() || sign == DASH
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
    fn dashes_are_told_from_what_stands_beside_them() {
        let cut = |words| by_dashes(words).into_iter().collect::<Vec<_>>();
        assert_eq!(cut("___\u{b0}"), [(true, "___"), (false, "\u{b0}")]);
        let time = [(true, "__"), (false, ":"), (true, "__")];
        assert_eq!(cut("__:__"), time);
        assert_eq!(cut("KSLE"), [(false, "KSLE")]);
        assert_eq!(cut(""), []);
    }

    #[test]
    fn a_unit_is_smaller_than_every_height_of_figures() {
        for size in PageCaps::ALL.into_iter().skip(2) {
            let unit = below(size);
            assert!((0.6..=TALL).contains(&(unit / size)), "{size}: {unit}");
        }
    }
}
