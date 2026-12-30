//! The answer to what the page asks that the navigator shows.

use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::suite::Suite;
use sim3x_navigator::{Found, PageAnswer};

use super::Stations;
use crate::Stack;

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
        let page = page.or(self.facts(unit, fms, utc_s, db).map(PageAnswer::Facts));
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
        (page, found)
    }
}
