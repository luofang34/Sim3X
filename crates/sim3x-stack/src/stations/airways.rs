//! What the databases tell the navigator of airways.

use alloc::string::String;
use alloc::vec::Vec;

use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{AirwayLevel, NavDb, NavPoint};
use sim3x_navigator::{AIRWAY_ROWS, AirwayList, AirwayRow, Airways, Navigator, Text, Waypoint};

use super::Stations;
use super::kinds::cut;
use super::places::{SAME_NM, place};

/// More legs of one level than ever end at one waypoint.
const LEGS: usize = 64;

impl Stations {
    /// The part that `unit` wants of [the list it needs](Navigator::airway_list) for an airway.
    pub(crate) fn airways(&mut self, unit: &Navigator, db: &dyn NavDb) -> Option<Airways> {
        let (list, from) = unit.airway_list()?;
        if !matches!(&self.airways, Some((of, _)) if *of == list) {
            self.airways = Some((list, rows(list, db)));
        }
        let (_, all) = self.airways.as_ref()?;
        let mut wanted = all.iter().skip(from);
        Some(Airways {
            list,
            count: all.len(),
            from,
            rows: core::array::from_fn::<_, AIRWAY_ROWS, _>(|_| wanted.next().copied()),
        })
    }
}

fn rows(list: AirwayList, db: &dyn NavDb) -> Vec<AirwayRow> {
    match list {
        AirwayList::Over(waypoint) => over(waypoint, db),
        AirwayList::Exits(airway, entry) => exits(airway.as_str(), entry, db),
    }
}

/// The airways with a leg that ends at `waypoint`, by their numbers.
fn over(waypoint: Waypoint, db: &dyn NavDb) -> Vec<AirwayRow> {
    let at = LatLon::new(waypoint.latitude.get(), waypoint.longitude.get());
    let is_it =
        |end: &NavPoint| cut(&end.ident) == waypoint.ident && end.at.distance_nm(at) < SAME_NM;
    let levels = [AirwayLevel::Low, AirwayLevel::High].into_iter();
    let legs = levels.flat_map(|level| db.airway_legs(at, SAME_NM, level, LEGS));
    let mut names: Vec<String> = legs
        .filter(|leg| leg.ends.iter().any(is_it))
        .map(|leg| leg.route)
        .collect();
    names.sort_by_cached_key(|name| in_order(name));
    names.dedup();
    // A name that the unit has no room for could not be asked for again.
    let named = names.iter().filter_map(|name| Text::new(name).ok());
    named.map(AirwayRow::Airway).collect()
}

/// `V9` stands before `V16`.
fn in_order(name: &str) -> (String, u32, String) {
    let letters: String = name
        .chars()
        .take_while(|sign| !sign.is_ascii_digit())
        .collect();
    let rest = name.get(letters.len()..).unwrap_or_default();
    let figures: String = rest.chars().take_while(char::is_ascii_digit).collect();
    (letters, figures.parse().unwrap_or(0), rest.into())
}

/// The points of `airway` but the one at which it is joined, in the order of the alphabet as in
/// fig. 4-24.
fn exits(airway: &str, entry: Waypoint, db: &dyn NavDb) -> Vec<AirwayRow> {
    let mut points = db.airway_through(airway, entry.ident.as_str());
    points.retain(|point| cut(&point.ident) != entry.ident);
    points.sort_by(|a, b| a.ident.as_str().cmp(b.ident.as_str()));
    points.dedup_by(|b, a| a.ident == b.ident);
    points
        .iter()
        .filter_map(place)
        .map(AirwayRow::Exit)
        .collect()
}
