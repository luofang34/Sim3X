//! The published service level of satellite approaches.
//!
//! The compiled pack leaves it out. The text file the pack is compiled from has it, on a
//! continuation record of the final approach fix: up to three levels, each with a letter
//! that says whether the approach is authorized for it. The leg to the missed approach point
//! has the angle of the descent, without which there is no glidepath.

use std::collections::HashMap;

use sim3x_avionics::navdata::ApproachGuidance;

use crate::editions::coverage;
use crate::error::NavDataError;

/// Service levels by airport and approach identifier.
#[derive(Debug, Clone, Default)]
pub(crate) struct ServiceLevels {
    levels: HashMap<(String, String), ApproachGuidance>,
    cycle: String,
}

impl ServiceLevels {
    /// Reads the levels out of an ARINC 424 text file.
    pub(crate) fn read(text: &[u8]) -> Result<Self, NavDataError> {
        let lines = || text.split(|byte| *byte == b'\n');
        let mut told: HashMap<(String, String), Told> = HashMap::new();
        for line in lines() {
            let Some((airport, approach, record)) = record(line) else {
                continue;
            };
            let key = (airport.to_owned(), approach.to_owned());
            let known = told.entry(key).or_default();
            match record {
                Record::Level(level) => known.level = known.level.max(level),
                Record::Angle => known.angle = true,
            }
        }
        if told.is_empty() {
            return Err(NavDataError::ServiceLevels {
                lines: lines().count(),
            });
        }
        let header = lines().next().unwrap_or_default();
        let levels = told.into_iter();
        Ok(Self {
            levels: levels.map(|(key, told)| (key, told.guidance())).collect(),
            cycle: Self::cycle_of(header).to_owned(),
        })
    }

    /// Reads the levels as [`read`](Self::read) does, and refuses a text that is cut short.
    /// Its heading has the number of the records that follow the headings.
    pub(crate) fn read_whole(text: &[u8]) -> Result<Self, NavDataError> {
        let read = Self::read(text)?;
        let told = columns(text, 28, 35).and_then(|count| count.parse::<usize>().ok());
        let records = text.split(|byte| *byte == b'\n');
        let records = records.filter(|line| !line.is_empty() && !line.starts_with(b"HDR"));
        let whole = text.ends_with(b"\n") && told == Some(records.count());
        whole.then_some(read).ok_or(NavDataError::CutShort {
            coverage: coverage::PROCEDURES,
        })
    }

    /// The cycle of the text that begins with `head`.
    pub(crate) fn cycle_of(head: &[u8]) -> &str {
        columns(head, 35, 39).unwrap_or_default()
    }

    /// These levels, if they are of the cycle `procedures`.
    pub(crate) fn of_cycle(self, procedures: &str) -> Result<Self, NavDataError> {
        if self.cycle == procedures {
            return Ok(self);
        }
        Err(NavDataError::ServiceLevelCycle {
            levels: self.cycle,
            procedures: procedures.to_owned(),
        })
    }

    /// The best level of the approach `ident` of `airport`, where the file has one.
    pub(crate) fn of(&self, airport: &str, ident: &str) -> Option<ApproachGuidance> {
        let key = (airport.to_owned(), ident.to_owned());
        self.levels.get(&key).copied()
    }
}

/// The levels of minimums an approach can be flown to, the better ones later.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    #[default]
    Lnav,
    Lp,
    LnavVnav,
    Lpv,
}

/// What the records of one approach say together.
#[derive(Debug, Clone, Copy, Default)]
struct Told {
    level: Level,
    /// It has a descent angle to its missed approach point.
    angle: bool,
}

impl Told {
    /// An angle where the level itself has no descent is an advisory glidepath. An LPV
    /// approach has the angle of its path point.
    const fn guidance(self) -> ApproachGuidance {
        match (self.level, self.angle) {
            (Level::Lpv, _) => ApproachGuidance::Lpv,
            (Level::LnavVnav, true) => ApproachGuidance::LnavVnav,
            (Level::Lp, true) => ApproachGuidance::LpPlusV,
            (Level::Lp, false) => ApproachGuidance::Lp,
            (Level::Lnav, true) => ApproachGuidance::LnavPlusV,
            (Level::Lnav | Level::LnavVnav, false) => ApproachGuidance::Lnav,
        }
    }
}

/// What a line tells of its approach.
enum Record {
    Level(Level),
    Angle,
}

/// The airport and the approach of a line, and what it tells of them.
fn record(line: &[u8]) -> Option<(&str, &str, Record)> {
    let is_approach = columns(line, 4, 5)? == "P" && columns(line, 12, 13)? == "F";
    if !is_approach {
        return None;
    }
    let least = match columns(line, 19, 20)? {
        "R" | "P" => Level::Lnav,
        // Every one of these is flown on a barometric glidepath its authorization approves.
        "H" => Level::LnavVnav,
        _ => return None,
    };
    let record = if columns(line, 38, 40)? == "2W" {
        Record::Level(published(line).unwrap_or(least))
    } else if columns(line, 42, 43)? == "M" && has_angle(line) {
        Record::Angle
    } else {
        Record::Level(least)
    };
    Some((columns(line, 6, 10)?, columns(line, 13, 19)?, record))
}

/// Whether a line has a descent angle, in hundredths of a degree below the horizon. Zero says
/// that there is none.
fn has_angle(line: &[u8]) -> bool {
    let angle = columns(line, 102, 106).and_then(|angle| angle.parse::<i32>().ok());
    angle.is_some_and(|angle| angle < 0)
}

/// The best level a level record authorizes.
fn published(line: &[u8]) -> Option<Level> {
    [40, 51, 62]
        .into_iter()
        .filter(|at| columns(line, *at, at + 1) == Some("A"))
        .filter_map(|at| columns(line, at + 1, at + 11))
        .map(|name| match name {
            "LPV" => Level::Lpv,
            "LNAV/VNAV" => Level::LnavVnav,
            "LP" => Level::Lp,
            _ => Level::Lnav,
        })
        .max()
}

/// The text between two columns counted from zero, without the blanks around it.
pub(crate) fn columns(line: &[u8], first: usize, end: usize) -> Option<&str> {
    std::str::from_utf8(line.get(first..end)?)
        .ok()
        .map(str::trim)
}
