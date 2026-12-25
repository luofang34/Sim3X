//! Modes ending because what they follow has gone.
//!
//! Every mode, active or armed, lives as long as its source. An active one that loses it
//! gives way to the default of its axis: roll hold, wings level, or pitch hold at the last
//! pitch. An armed one is armed no longer. The annunciation of what was lost flashes until
//! the pilot answers.

use crate::navdata::ApproachGuidance;
use crate::suite::fms::Fms;
use crate::suite::nav::{LocalizerSwitch, NavSource, SourceKind, VerticalKind};

use super::laws::State;
use super::{Afcs, AfcsKey, ArmedDescent, FLASH_S, Lateral, Situation, Vertical, descent};

impl Afcs {
    /// Ends every mode whose source has gone.
    pub(super) fn check_modes(&mut self, situation: &Situation<'_>, state: &State) {
        self.arm_switched_localizer(situation);
        // What is armed first: where both are lost the active mode is the one to be told of.
        self.check_armed(situation, state);
        if !self.lateral_holds(situation, state) {
            self.lose_lateral(situation);
        }
        if !self.vertical_holds(situation, state) {
            self.lose_vertical(situation, state);
        }
        self.keep_to_courses(situation, state);
    }

    /// Ends the path whose course is no longer flown.
    pub(super) fn keep_to_courses(&mut self, situation: &Situation<'_>, state: &State) {
        if !self.on_its_course(situation) {
            self.lose_vertical(situation, state);
        }
        self.drop_stray(situation);
    }

    /// When the navigation source changes itself to the localizer of the approach, the
    /// satellite course is followed on until the localizer is captured. One only armed gives
    /// way to the localizer at once.
    fn arm_switched_localizer(&mut self, situation: &Situation<'_>) {
        let switched = situation.nav.localizer_switch == LocalizerSwitch::Automatic;
        let answered = core::mem::replace(&mut self.switch_answered, switched);
        let now = switched && !answered;
        let flown = self.lateral == Lateral::Gps && self.lateral_armed.is_none();
        if now && (flown || self.lateral_armed == Some(Lateral::Gps)) {
            self.lateral_armed = Some(Lateral::Localizer);
        }
    }

    fn lateral_holds(&self, situation: &Situation<'_>, state: &State) -> bool {
        let nav = situation.nav;
        match self.lateral {
            Lateral::Heading => state.heading_deg.is_some(),
            Lateral::Track => state.track_deg.is_some(),
            Lateral::Gps => {
                let past_final = situation.fms.past_final_fix();
                // On the final approach only the localizer may lead to the runway.
                let waits = nav.localizer_switch == LocalizerSwitch::Automatic && !past_final;
                situation.fms.guidance.is_some() && (nav.cdi.kind == SourceKind::Gps || waits)
            }
            Lateral::Vor => received(situation, SourceKind::Vor),
            Lateral::Localizer | Lateral::BackCourse => received(situation, SourceKind::Localizer),
            Lateral::Roll | Lateral::Level | Lateral::Takeoff | Lateral::GoAround => true,
        }
    }

    fn vertical_holds(&self, situation: &Situation<'_>, state: &State) -> bool {
        if state.air.is_none() && !self.vertical.flies_without_air_data() {
            return false;
        }
        let signal = |kind| {
            let vdi = situation.nav.vdi;
            vdi.is_some_and(|vdi| vdi.kind == kind && !vdi.preview && vdi.up.is_some())
        };
        match self.vertical {
            Vertical::Glidepath => signal(VerticalKind::Glidepath),
            Vertical::Glideslope => {
                situation.may_receive().is_ok() && signal(VerticalKind::Glideslope)
            }
            Vertical::Profile => state
                .air
                .as_ref()
                .is_some_and(|air| self.follows_descent(situation, air)),
            _ => true,
        }
    }

    /// Disarms what has lost its source.
    fn check_armed(&mut self, situation: &Situation<'_>, state: &State) {
        let lateral = self.lateral_armed;
        self.lateral_armed = lateral.filter(|mode| may_wait(*mode, situation));
        if let Some(lost) = lateral.filter(|_| self.lateral_armed.is_none()) {
            self.flashing.lost_lateral = Some((lost, FLASH_S));
        }
        let has_air = state.air.is_some();
        let given = Self::approach_path(situation).map(|(_, path)| path);
        let path = self.path_armed;
        self.path_armed = path.filter(|_| has_air && path == given);
        let descent = self.descent_armed;
        self.descent_armed = descent.filter(|_| has_air && descent::is_ahead(situation));
        let descent = descent.map(|_| Vertical::Profile);
        for (mode, waits) in [
            (descent, self.descent_armed.is_some()),
            (path, self.path_armed.is_some()),
        ] {
            if let Some(lost) = mode.filter(|_| !waits) {
                self.flashing.lost_vertical = Some((lost, FLASH_S));
            }
        }
        if !has_air {
            self.altitude_armed = None;
        }
    }

    /// Rolls the wings level because the lateral mode has nothing to follow any more.
    fn lose_lateral(&mut self, situation: &Situation<'_>) {
        let lost = self.lateral;
        self.flashing.lost_lateral = Some((lost, FLASH_S));
        self.flashing.lateral_s = 0.0;
        self.lateral = Lateral::Roll;
        self.reference.roll_deg = 0.0;
        // The station may come back, or be another one; the rest is chosen anew.
        if lost == Lateral::Vor && may_wait(lost, situation) {
            self.lateral_armed = Some(lost);
        }
    }

    /// Holds the pitch because the vertical mode has nothing to follow any more.
    fn lose_vertical(&mut self, situation: &Situation<'_>, state: &State) {
        let lost = self.vertical;
        self.flashing.lost_vertical = Some((lost, FLASH_S));
        self.flashing.vertical_s = 0.0;
        self.vertical = Vertical::Pitch;
        self.reference.pitch_deg = state.pitch_deg;
        self.altitude_armed = state.air.map(|_| Vertical::SelectedCapture);
        // The descent may be met again, but not where it was just given up.
        if lost == Vertical::Profile && state.air.is_some() && descent::is_ahead(situation) {
            self.descent_armed = Some(ArmedDescent::Crossing);
        }
    }

    /// Ends the flashing of the lost mode that `key` selects, and tells whether there was one.
    pub(super) fn answer_loss(&mut self, key: AfcsKey) -> bool {
        let flashing = &mut self.flashing;
        let lateral = flashing
            .lost_lateral
            .take_if(|(mode, _)| mode.key() == Some(key));
        let vertical = flashing
            .lost_vertical
            .take_if(|(mode, _)| mode.key() == Some(key));
        lateral.is_some() || vertical.is_some()
    }

    /// The vertical mode has the lateral mode it is flown with.
    pub(super) fn on_its_course(&self, situation: &Situation<'_>) -> bool {
        course_of(self.vertical, situation).is_none_or(|course| self.lateral == course)
    }

    /// A path is flown only along its course: without that it is not armed either. The path
    /// of an approach may wait together with its course; a descent needs its own flown.
    pub(super) fn drop_stray(&mut self, situation: &Situation<'_>) {
        let (active, armed) = (self.lateral, self.lateral_armed);
        self.path_armed = self.path_armed.filter(|path| {
            course_of(*path, situation)
                .is_none_or(|course| active == course || armed == Some(course))
        });
        let along = course_of(Vertical::Profile, situation).is_none_or(|course| active == course);
        self.descent_armed = self.descent_armed.filter(|_| along);
    }

    /// The crew chose another source than `from`. What followed the old one ends, but an
    /// approach armed on the satellite course goes on waiting for its localizer.
    pub(in crate::suite) fn source_chosen(&mut self, from: NavSource, situation: &Situation<'_>) {
        let Some(state) = situation.state().filter(|_| self.director) else {
            return;
        };
        let ahead = |mode: &Lateral| from == NavSource::Gps && mode.follows_localizer();
        if let Some(lost) = self.lateral_armed.filter(|mode| !ahead(mode)) {
            self.lateral_armed = None;
            self.flashing.lost_lateral = Some((lost, FLASH_S));
        }
        self.check_armed(situation, &state);
        if self.lateral.navigates() {
            self.lose_lateral(situation);
            self.lateral_armed = self.lateral_armed.filter(ahead);
        }
        self.keep_to_courses(situation, &state);
    }

    /// The receiver being followed is tuned to another station.
    pub(in crate::suite) fn station_tuned(&mut self, situation: &Situation<'_>) {
        let Some(state) = situation.state() else {
            return;
        };
        if self.lateral.navigates() && self.lateral != Lateral::Gps {
            self.lose_lateral(situation);
            self.keep_to_courses(situation, &state);
        }
    }
}

/// The selected receiver gives a signal of `kind` that may be flown.
fn received(situation: &Situation<'_>, kind: SourceKind) -> bool {
    let cdi = &situation.nav.cdi;
    situation.may_receive().is_ok() && cdi.kind == kind && cdi.right.is_some()
}

/// `mode` may be armed: the source it is to follow is there, or comes by itself.
fn may_wait(mode: Lateral, situation: &Situation<'_>) -> bool {
    let kind = situation.nav.cdi.kind;
    match mode {
        Lateral::Gps => kind == SourceKind::Gps && situation.fms.guidance.is_some(),
        // A station may be out of reach for a while.
        Lateral::Vor => kind == SourceKind::Vor,
        Lateral::Localizer => {
            received(situation, SourceKind::Localizer)
                || (situation.may_receive().is_ok() && localizer_ahead(situation))
        }
        Lateral::BackCourse => received(situation, SourceKind::Localizer),
        _ => false,
    }
}

/// The source will change itself to the localizer of the approach in the plan.
pub(super) fn localizer_ahead(situation: &Situation<'_>) -> bool {
    let nav = situation.nav;
    nav.source == NavSource::Gps
        && nav.localizer_switch != LocalizerSwitch::ByHand
        && matches!(
            approach_ahead(situation.fms),
            Some(ApproachGuidance::Ils | ApproachGuidance::Localizer)
        )
}

/// The guidance of the approach in the plan, until its missed approach begins.
pub(super) fn approach_ahead(fms: &Fms) -> Option<ApproachGuidance> {
    let loaded = fms.approach().filter(|_| !fms.on_missed());
    loaded.map(|loaded| loaded.guidance)
}

/// The lateral mode that `path` is flown with, where it needs one.
pub(super) fn course_of(path: Vertical, situation: &Situation<'_>) -> Option<Lateral> {
    match path {
        Vertical::Glideslope => Some(Lateral::Localizer),
        Vertical::Glidepath => Some(Lateral::Gps),
        Vertical::Profile => descent::course(situation),
        _ => None,
    }
}
