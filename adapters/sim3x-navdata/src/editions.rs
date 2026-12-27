//! When each database is current.

#[cfg(test)]
mod tests;

use avionics_base::navdata::Holds;
use flightbag_core::{AiracCycle, AirportDatabase};
use flightdeck_map::airac::{airac_code_at_unix, utc_ymd_from_unix};
use sim3x_avionics::navdata::Edition;

/// What the databases cover, as the crew reads it.
pub(crate) mod coverage {
    pub(crate) const AIRPORTS: &str = "Airports and Runways";
    pub(crate) const WAYPOINTS: &str = "Navaids and Fixes";
    pub(crate) const PROCEDURES: &str = "Procedures and Airways";
    pub(crate) const AIRSPACE: &str = "Airspace";
    pub(crate) const AREAS: &str = "Airspace Areas";
    pub(crate) const DIRECTORY: &str = "Airport Directory";
    pub(crate) const TAXIWAYS: &str = "Airport Taxiways";
    pub(crate) const TERMINAL_CHARTS: &str = "Terminal Charts";
    pub(crate) const OBSTACLES: &str = "Obstacles";
}

const MONTHS: [&str; 12] = [
    "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
];
const SECONDS_PER_DAY: i64 = 86_400;
/// The years a date with two figures for its year counts from.
const CENTURY: u16 = 2_000;

/// The cycle a code such as `2611` names: the eleventh of 2026.
pub(crate) fn cycle_of(code: &str) -> Option<AiracCycle> {
    let year: i32 = code.get(..2)?.parse().ok()?;
    let ordinal: i32 = code.get(2..)?.parse().ok()?;
    // The index counts from cycle 2001. A year has 13 cycles and, now and then, 14, so the
    // cycle is this one or a few after it.
    let earliest = (year - 20) * 13 + ordinal - 1;
    (earliest..=earliest + 8)
        .map(AiracCycle::from_index)
        .find(|cycle| airac_code_at_unix(cycle.effective_unix_seconds().0) == code)
}

/// The edition of a database that follows the 28-day cycle `code`.
pub(crate) fn of_cycle(coverage: &str, code: &str) -> Edition {
    let window = cycle_of(code).map(AiracCycle::effective_unix_seconds);
    Edition {
        holds: Holds::Navigation,
        coverage: coverage.to_owned(),
        cycle: code.to_owned(),
        effective: window.map(|(from, _)| date(from)).unwrap_or_default(),
        effective_utc_s: window.map(|(from, _)| from),
        expires: window.map(|(_, until)| date(until)).unwrap_or_default(),
        expires_utc_s: window.map(|(_, until)| until),
    }
}

/// The edition of a database that is issued for each cycle and says only its day, `12/23/26`.
/// `beside` is the cycle that the manifest it came with names. One that says no day is of that
/// cycle, and without a manifest nobody knows how long it is good.
pub(crate) fn of_issue(coverage: &str, month_day_year: &str, beside: Option<&str>) -> Edition {
    let set = beside.and_then(cycle_of);
    let Some(noon) = noon_of(month_day_year) else {
        let code = set.and(beside).unwrap_or_default();
        return of_cycle(coverage, code);
    };
    let own = AiracCycle::active_at_unix_seconds(noon);
    let (begins, _) = own.effective_unix_seconds();
    // What is made for a cycle can be of a day before it begins. A manifest that names any
    // other cycle came with another set: this file was left behind, or is newer.
    let ahead = noon - begins >= SECONDS_PER_DAY;
    let next = set.filter(|set| ahead && set.index() == own.index() + 1);
    let (first, _) = next.unwrap_or(own).effective_unix_seconds();
    Edition {
        effective: date(noon),
        effective_utc_s: Some(noon),
        ..of_cycle(coverage, &airac_code_at_unix(first))
    }
}

/// The edition of a database issued by date that is good for `days`.
pub(crate) fn good_for(coverage: &str, month_day_year: &str, days: i64) -> Edition {
    let noon = noon_of(month_day_year);
    let until = noon.map(|noon| noon + days * SECONDS_PER_DAY);
    Edition {
        effective: noon.map(date).unwrap_or_default(),
        effective_utc_s: noon,
        expires: until.map(date).unwrap_or_default(),
        expires_utc_s: until,
        ..of_no_date(coverage)
    }
}

/// The edition of a database that says nothing of its age.
pub(crate) fn of_no_date(coverage: &str) -> Edition {
    Edition {
        coverage: coverage.to_owned(),
        ..Edition::default()
    }
}

/// Noon of a day such as `11/26/26`.
fn noon_of(month_day_year: &str) -> Option<i64> {
    let [month, day, year] = numbers(month_day_year, '/')?;
    unix_noon([CENTURY.checked_add(year)?, month, day])
}

/// Seconds from 1970 until a time such as `2026-12-24T09:01:00Z`.
pub(crate) fn unix_time(utc: &str) -> Option<i64> {
    let (day, time) = utc.strip_suffix('Z')?.split_once('T')?;
    let midnight = unix_noon(numbers(day, '-')?)? - SECONDS_PER_DAY / 2;
    let [hour, minute, second] = numbers(time, ':')?.map(i64::from);
    let is_real = hour < 24 && minute < 60 && second < 60;
    is_real.then_some(midnight + (hour * 60 + minute) * 60 + second)
}

/// The three numbers of a day or of a time of day.
fn numbers(text: &str, between: char) -> Option<[u16; 3]> {
    let mut parts = text.split(between).map(str::parse::<u16>);
    match [parts.next(), parts.next(), parts.next(), parts.next()] {
        [Some(Ok(first)), Some(Ok(second)), Some(Ok(third)), None] => Some([first, second, third]),
        _ => None,
    }
}

/// A day such as `2026/11/26` as the FAA writes days, `11/26/26`.
pub(crate) fn month_first(year_first: &str) -> String {
    let mut parts = year_first.splitn(3, '/');
    match [parts.next(), parts.next(), parts.next()] {
        [Some(year), Some(month), Some(day)] => {
            format!("{month}/{day}/{}", year.get(2..).unwrap_or_default())
        }
        _ => String::new(),
    }
}

/// The edition of the airport database: the cycle its newest records belong to.
pub(crate) fn of_airports(airports: &AirportDatabase) -> Option<Edition> {
    let start = airports_effective(airports)?;
    let code = airac_code_at_unix(
        AiracCycle::active_at_unix_seconds(start)
            .effective_unix_seconds()
            .0,
    );
    Some(of_cycle(coverage::AIRPORTS, &code))
}

/// The first day the newest airport records are effective, noon, in seconds from 1970.
pub(crate) fn airports_effective(airports: &AirportDatabase) -> Option<i64> {
    let newest = airports.records().iter().map(|r| r.effective_ymd).max()?;
    unix_noon(newest)
}

/// `29-OCT-2026`.
fn date(unix_s: i64) -> String {
    let (year, month, day) = utc_ymd_from_unix(unix_s);
    let month = MONTHS.get((month as usize).wrapping_sub(1)).copied();
    format!("{day:02}-{}-{year:04}", month.unwrap_or("???"))
}

/// Noon of a calendar day. Cycles change at 09:01, so noon is inside the day's own cycle.
fn unix_noon([year, month, day]: [u16; 3]) -> Option<i64> {
    let wanted = (i32::from(year), u32::from(month), u32::from(day));
    let first = (i64::from(year) - 1970) * 365;
    let since = i64::from(month) * 28 + i64::from(day) - 31;
    // The leap days since 1970 and the longer months, found by trying the days that follow.
    (first + since..first + since + 80)
        .map(|days| days * SECONDS_PER_DAY + SECONDS_PER_DAY / 2)
        .find(|noon| utc_ymd_from_unix(*noon) == wanted)
}
