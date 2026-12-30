//! What the text file that a pack is compiled from says beyond the pack.
//!
//! The pack keeps the fixes of a procedure and drops what is flown between them: courses,
//! headings, turns, holds, arcs and the altitudes legs end at. It also leaves out the service
//! levels of satellite approaches. The text is read by the core, and asked here by the names
//! that the pack has.

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::ops::ControlFlow;

use avionics_base::navdata::{NavDb as _, NavDbError};
use avionics_navpacks::Procedures as Text;
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{
    ApproachGuidance, PathPoint, ProcedureLeg, PublishedRoute, SatelliteChannel,
};

use crate::error::NavDataError;

/// The sides that parallel runways are told apart by.
const SIDES: [char; 3] = ['L', 'C', 'R'];

/// The procedures of a text file.
#[derive(Debug, Clone)]
pub(crate) struct ProcedureText {
    text: Text,
    cycle: String,
}

impl ProcedureText {
    /// Reads an ARINC 424 text file, and refuses one that is not whole: its first line has the
    /// number of the records behind it.
    pub(crate) fn read(text: &[u8]) -> Result<Self, NavDataError> {
        let cycle = cycle_of(text).to_owned();
        let text = Text::read(text, None)?;
        Ok(Self { text, cycle })
    }

    /// This text, if it is of the cycle `procedures`.
    pub(crate) fn of_cycle(self, procedures: &str) -> Result<Self, NavDataError> {
        if self.cycle == procedures {
            return Ok(self);
        }
        Err(NavDataError::ProcedureTextCycle {
            text: self.cycle,
            procedures: procedures.to_owned(),
        })
    }

    /// The legs of the procedure `ident` of `airport` for `runway`, as the pack calls that, from
    /// or to `transition`. None where the text has no such way.
    pub(super) fn legs(
        &self,
        airport: &str,
        ident: &str,
        [runway, transition]: [Option<&str>; 2],
    ) -> Result<Vec<ProcedureLeg>, NavDataError> {
        for key in keys(ident, runway) {
            if let Some(legs) = self.text.legs(airport, &key, transition)? {
                return Ok(legs);
            }
        }
        Ok(Vec::new())
    }

    /// What guides along the approaches of `airport`, by their identifiers.
    pub(super) fn guidance(&self, airport: &str) -> HashMap<String, ApproachGuidance> {
        let mut told = HashMap::new();
        let found = self.text.procedures(airport, usize::MAX, &mut |head| {
            told.insert(head.key.to_owned(), head.guidance);
            ControlFlow::Continue(())
        });
        readable(airport, found);
        told
    }

    /// The path point of the approach `key` of `airport`.
    pub(super) fn path_point(&self, airport: &str, key: &str) -> Option<PathPoint> {
        readable(airport, self.text.path_point(airport, key))?
    }

    /// The channel of the approach `key` of `airport`.
    pub(super) fn satellite_channel(&self, airport: &str, key: &str) -> Option<SatelliteChannel> {
        let channel = self.text.satellite_channel(airport, key)?;
        Some(SatelliteChannel {
            number: channel.number,
            ident: channel.ident,
        })
    }

    /// Where the antenna of the localizer `ident` nearest to `near` stands.
    pub(super) fn localizer(&self, ident: &str, near: LatLon) -> Option<LatLon> {
        readable(ident, self.text.localizer(ident, near))?
    }
}

/// What was `asked` for, if it can be read. That the text has nothing of it is no fault.
fn readable<T>(asked: &str, answer: Result<T, NavDbError>) -> Option<T> {
    match answer {
        Ok(told) => Some(told),
        Err(NavDbError::NotCovered) => None,
        Err(error) => {
            tracing::warn!(
                asked,
                error = &error as &dyn std::error::Error,
                "not readable"
            );
            None
        }
    }
}

/// The keys of a procedure for `runway` in the text. `RW04B` stands for the runways that lie side
/// by side, and the text answers for each one of them; `RW7` is runway 07. Any other name is that
/// of a branch for every runway.
fn keys(ident: &str, runway: Option<&str>) -> Vec<String> {
    let Some(end) = runway.and_then(|branch| branch.strip_prefix("RW")) else {
        return vec![ident.to_owned()];
    };
    let of = |end: String| PublishedRoute::key(ident, Some(&format!("RW{end}")));
    if let Some(number) = end.strip_suffix('B') {
        return SIDES.map(|side| of(format!("{number}{side}"))).to_vec();
    }
    let digits = end.chars().take_while(char::is_ascii_digit).count();
    let nought = if digits == 1 { "0" } else { "" };
    vec![of(format!("{nought}{end}"))]
}

/// The cycle of the text that begins with `head`.
pub(crate) fn cycle_of(head: &[u8]) -> &str {
    columns(head, 35, 39).unwrap_or_default()
}

/// The text between two columns counted from zero, without the blanks around it.
pub(crate) fn columns(line: &[u8], first: usize, end: usize) -> Option<&str> {
    std::str::from_utf8(line.get(first..end)?)
        .ok()
        .map(str::trim)
}
