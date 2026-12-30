//! Procedures as the FAA publishes them.

/// Lines of `FAACIFP18`, cycle 2612, with every place they name.
///
/// Wilmington's ILS 01 holds in place of a procedure turn, and its RNAV 01 has a service
/// level. Lancaster's VOR/DME 08 has arcs, Reedsville's LOC 06 a procedure turn, Trenton's
/// RNAV (RNP) Y 24 radius legs. At Charleston's VOR/DME 21, Duluth's ILS 09 and Helena's
/// ILS Y 27 aircraft turn back at a station that is not on the final segment by that name.
/// Millville's LEEAH SIX is a departure, Philadelphia's BOJID FOUR an arrival. The first leg
/// of Santa Ana's MUSEL EIGHT passes over the localizer that ends it. In the missed approaches
/// of Medford's ILS 14 and Baltimore's ILS 15L a heading leads past the line it is to meet.
/// These three are of cycle 2613. Columbia's RNAV 13, of cycle 2608, has a higher minimum at
/// NAYLU on both ways in, one of them a hold, than the final segment that begins there.
/// The runways of Millville and Philadelphia are of cycle 2608 too.
const EXCERPT: &str = include_str!("faacifp18_excerpt.txt");

/// The records of the excerpt.
pub(crate) fn published_records() -> impl Iterator<Item = &'static str> {
    EXCERPT.lines().filter(|line| !line.starts_with("HDR"))
}

/// A text file of `cycle` with these `records`, which its first line gives the number of.
pub(crate) fn text_file<'a>(cycle: &str, records: impl Iterator<Item = &'a str>) -> String {
    let records: Vec<_> = records.map(|record| format!("{record:<132}\n")).collect();
    let heading = format!("HDR01FAACIFP18      001P0132{:07}{cycle}", records.len());
    format!("{heading:<132}\n") + &records.concat()
}

/// The excerpt as if all of it were of `cycle`.
pub(crate) fn published_text(cycle: &str) -> String {
    text_file(cycle, published_records())
}
