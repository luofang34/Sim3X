//! What the published text has otherwise than the pack: runways without a record, and headings
//! that the pack has the airport for.

use std::collections::BTreeSet;
use std::ops::Range;

use sim3x_avionics::legs::End;
use sim3x_avionics::navdata::{NavPoint, PointKind, ProcedureLeg, PublishedRoute};

use super::directories;
use crate::Parts;

/// The runways that the text has a record of.
pub(super) struct Recorded(BTreeSet<String>);

impl Recorded {
    pub(super) fn read() -> Self {
        let text = Parts::find(&directories()).service_levels;
        let text = String::from_utf8(text.expect("the text is there")).expect("plain letters");
        // The airport stands in columns 7 to 10 of such a record, the runway in 14 to 18.
        let is_runway = |line: &&str| line.get(4..5) == Some("P") && line.get(12..13) == Some("G");
        let named = text.lines().filter(is_runway).map(|line| {
            let field = |columns: Range<usize>| line.get(columns).expect("a whole record").trim();
            format!("{} {}", field(6..10), field(13..18))
        });
        Self(named.collect())
    }

    /// Whether the procedure `key` is for a runway of `airport` that has a record, or for none.
    pub(super) fn has_runway_of(&self, airport: &str, key: &str) -> bool {
        let (_, Some(runway)) = PublishedRoute::parts(key) else {
            return true;
        };
        let runway = format!("{airport} {}", as_recorded(runway));
        // `RW04B` is for both runways 04.
        match runway.strip_suffix('B') {
            Some(both) => self.0.iter().any(|recorded| recorded.starts_with(both)),
            None => self.0.contains(&runway),
        }
    }
}

/// The name that the record of a runway has, with two figures for the number: a way for `RW7` is
/// for `RW07`.
fn as_recorded(runway: &str) -> String {
    let end = runway.strip_prefix("RW");
    let is_short = |end: &&str| end.chars().take_while(char::is_ascii_digit).count() == 1;
    end.filter(is_short)
        .map_or_else(|| runway.to_owned(), |end| format!("RW0{end}"))
}

/// The fixes of the `published` legs as the pack has them, once where legs behind each other end at
/// one, and how many of them are the airport for a heading.
///
/// A heading that is flown until the controller says otherwise ends at no fix. The pack names the
/// `airport` there, so that is put in at the place of this leg, and nowhere else.
pub(super) fn as_the_pack_has_them(
    published: &[ProcedureLeg],
    pack: &[NavPoint],
    airport: &str,
) -> (Vec<NavPoint>, u32) {
    let mut fixes: Vec<NavPoint> = Vec::new();
    let mut headings = 0_u32;
    for to in published {
        let is_open = to.point.is_none() && *to.leg.end() == End::Crew;
        let is_airport = |fix: &&NavPoint| fix.kind == PointKind::Airport && fix.ident == airport;
        let named = pack.get(fixes.len()).filter(|_| is_open);
        let named = named.filter(is_airport);
        headings = headings.wrapping_add(u32::from(named.is_some()));
        let fix = to.point.as_ref().or(named);
        fixes.extend(
            fix.filter(|fix| fixes.last().is_none_or(|last| last.ident != fix.ident))
                .cloned(),
        );
    }
    (fixes, headings)
}
