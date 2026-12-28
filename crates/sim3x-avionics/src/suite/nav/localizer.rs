//! The change of the needle from the satellite course to the localizer of an approach.

use serde::{Deserialize, Serialize};

use crate::navdata::{ApproachGuidance, NavDb};
use crate::sensed::{NavGuidance, Sensed};
use crate::suite::fms::Fms;

use super::{LOCALIZER_FULL_DEG, Nav, NavSource};

/// The change of the source from the satellite course to the localizer of an approach.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LocalizerSwitch {
    /// It happens by itself once the localizer leads along the final course.
    #[default]
    Due,
    /// It has happened by itself.
    Automatic,
    /// The crew chose the source while the localizer led already. The choice stays until the
    /// approach is no longer flown.
    ByHand,
}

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
        let changed = self.localizer_switch == LocalizerSwitch::Automatic;
        if changed || db.is_some_and(|db| localizer_leads(sensed, fms, db)) {
            self.localizer_switch = LocalizerSwitch::ByHand;
        }
        self.source = source;
    }

    /// On an approach with a localizer the needle changes to it once the final course is
    /// being flown and the localizer is received, unless the crew wanted it otherwise.
    pub(in crate::suite) fn switch_to_localizer(
        &mut self,
        sensed: &Sensed,
        fms: &Fms,
        db: &dyn NavDb,
    ) {
        if !flies_by_localizer(fms) {
            self.localizer_switch = LocalizerSwitch::Due;
            return;
        }
        let due = self.localizer_switch == LocalizerSwitch::Due;
        if due && self.source == NavSource::Gps && localizer_leads(sensed, fms, db) {
            self.source = NavSource::Vloc(0);
            self.localizer_switch = LocalizerSwitch::Automatic;
        }
    }
}

/// The final course of an approach with a localizer is being flown.
fn flies_by_localizer(fms: &Fms) -> bool {
    matches!(
        fms.approach_guidance(),
        Some(ApproachGuidance::Ils | ApproachGuidance::Localizer)
    )
}

/// The first receiver has the localizer of the final course being flown, in scale.
fn localizer_leads(sensed: &Sensed, fms: &Fms, db: &dyn NavDb) -> bool {
    let signal = sensed.nav.first().and_then(Option::as_ref);
    let in_scale = signal.is_some_and(|signal| match signal.guidance {
        NavGuidance::Localizer { right_deg, .. } => right_deg.abs() < LOCALIZER_FULL_DEG,
        NavGuidance::Vor { .. } => false,
    });
    in_scale
        && flies_by_localizer(fms)
        && signal.is_some_and(|received| {
            fms.approach().and_then(|loaded| loaded.localizer_khz(db)) == Some(received.khz)
        })
}
