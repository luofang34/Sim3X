//! The answer to what the page asks that the navigator shows.

use alloc::string::String;

use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::suite::Suite;
use sim3x_navigator::{Found, LogEntry, LogsAnswer, LogsAsk, PageAnswer, Text};

use super::Stations;
use crate::Stack;

fn logs_answer(suite: &Suite, ask: LogsAsk) -> LogsAnswer {
    let log = &suite.logs.flights;
    let total = usize::from(log.current.is_some()).saturating_add(log.flights.len());
    let cut_ident = |text: &str| {
        let mut trimmed = String::new();
        for ch in text.chars().take(6) {
            trimmed.push(ch);
        }
        Text::<6>::new(&trimmed).unwrap_or(Text::EMPTY)
    };
    let entries = core::array::from_fn(|offset| {
        let idx = ask.from.checked_add(offset)?;
        let (flight, is_active) = match &log.current {
            Some(cur) if idx == 0 => (cur, true),
            Some(_) => (log.flights.get(idx.checked_sub(1)?)?, false),
            None => (log.flights.get(idx)?, false),
        };
        Some(LogEntry {
            from: cut_ident(&flight.from),
            to: cut_ident(&flight.to),
            distance_nm: flight.distance_nm,
            duration_s: flight.lasted_s,
            is_active,
        })
    });
    LogsAnswer {
        total,
        from: ask.from,
        entries,
    }
}

impl Stations {
    /// The answer to what the page of the navigator in `stack` asks at `utc_s`, seconds since the
    /// beginning of 1970, and the stations under its frequencies.
    pub fn page(
        &mut self,
        stack: &Stack,
        suite: &Suite,
        utc_s: Option<f64>,
        db: &dyn NavDb,
    ) -> (Option<PageAnswer>, [Option<Found>; 4]) {
        let Some(unit) = stack.navigator() else {
            return (None, [None; 4]);
        };
        let fms = &suite.fms;
        // All are asked, since some forget what they looked up once their page is gone.
        let (stations, found) = self.answer(unit, &fms.navigator.flown.plan, db);
        let page = stations.map(PageAnswer::Stations);
        let page = page.or(self.places(stack, fms, db).map(PageAnswer::Places));
        let page = page.or(self.airways(unit, db).map(PageAnswer::Airways));
        let page = page.or(self.preview(stack, suite, db).map(PageAnswer::Preview));
        let weather = suite.sensed.weather.as_ref();
        let page = page.or(self
            .facts(unit, fms, weather, utc_s, db)
            .map(PageAnswer::Facts));
        let page = page.or(self.user(unit, fms, db).map(PageAnswer::User));
        let page = page.or(self.procedures(unit, db).map(PageAnswer::Procedures));
        let page = page.or(self.pointed(unit, suite, db).map(PageAnswer::Pointed));
        let page = page.or(stack.plan_in_change().map(PageAnswer::Edited));
        let page = page.or(unit.asks_checklists().and_then(|ask| {
            let state = &stack.navigator.as_ref()?.checklists;
            Some(PageAnswer::Checklists(
                crate::navigator::checklists::answer(suite.checks.lists(), state, ask),
            ))
        }));
        let page = page.or(unit
            .asks_logs()
            .map(|ask| PageAnswer::Logs(logs_answer(suite, ask))));
        (page, found)
    }
}
