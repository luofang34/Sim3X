//! The change of the needle from the satellite course to the localizer of an approach.

use avionics_plan::{FinalCourse, LocalizerReach};

use crate::navdata::NavDb;
use crate::sensed::{NavGuidance, Sensed};
use crate::suite::fms::Fms;

use super::{Nav, NavSource};

/// Where the needle changes by itself: navigator's guide, "ILS Approaches".
const REACH: LocalizerReach = LocalizerReach {
    across_nm: 1.2,
    nearest_nm: 2.0,
    farthest_nm: 15.0,
};

impl Nav {
    /// The crew chooses `source`. A choice made before the localizer leads does not keep the
    /// source from changing itself later; one made after that stays.
    pub(in crate::suite) fn choose(
        &mut self,
        source: NavSource,
        sensed: &Sensed,
        fms: &Fms,
        db: Option<&dyn NavDb>,
    ) {
        if source == self.source {
            return;
        }
        let flown = db.and_then(|db| final_course(sensed, fms, db));
        self.localizer_switch.choose(flown.as_ref(), &REACH);
        self.source = source;
    }

    /// On an approach with a localizer the needle changes to it on the way to the final fix,
    /// unless the crew wanted it otherwise or keeps the navigator from it.
    pub(in crate::suite) fn switch_to_localizer(
        &mut self,
        sensed: &Sensed,
        fms: &Fms,
        db: &dyn NavDb,
    ) {
        let flown = final_course(sensed, fms, db);
        let is_left = self.source == NavSource::Gps && fms.navigator.captures_localizer;
        if self.localizer_switch.step(flown.as_ref(), is_left, &REACH) {
            self.source = NavSource::Vloc(0);
        }
    }
}

/// How the aircraft stands to the final course of the approach with a localizer being flown.
fn final_course(sensed: &Sensed, fms: &Fms, db: &dyn NavDb) -> Option<FinalCourse> {
    let heard = sensed.nav.first().and_then(Option::as_ref);
    let heard = heard.filter(|signal| matches!(signal.guidance, NavGuidance::Localizer { .. }));
    let wanted = fms.approach().and_then(|loaded| loaded.localizer_khz(db));
    let is_received = heard.is_some_and(|signal| Some(signal.khz) == wanted);
    fms.final_course(sensed.gps.map(|fix| fix.at), is_received)
}
