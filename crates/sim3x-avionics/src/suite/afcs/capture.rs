//! Armed modes becoming active.

use libm::cos;

use crate::earth::wrap_180;
use crate::suite::nav::{NavSource, SourceKind, VerticalKind};

use super::laws::{AirState, State};
use super::reversion::{approach_ahead, course_of, localizer_ahead};
use super::{Afcs, Lateral, Situation, Vertical};

/// Half of full scale: one dot.
const ONE_DOT: f64 = 0.5;
/// A glide slope or glidepath within this fraction of full scale is captured.
const PATH_CAPTURE: f64 = 0.12;
/// An altitude this close is held rather than captured, feet.
pub(super) const HOLD_WITHIN_FT: f64 = 50.0;
/// Slower than this the aircraft flies level as far as a capture goes, feet per minute.
const LEVEL_FPM: f64 = 200.0;
/// Seconds before reaching an altitude its capture starts.
const CAPTURE_LEAD_S: f64 = 10.0;
/// A localizer is not captured further off its course than this, degrees.
const LOCALIZER_CONE_DEG: f64 = 105.0;

impl Afcs {
    /// The lateral mode the selected source gives. There is none without a signal, nor,
    /// from a receiver, without a position.
    pub(super) fn lateral_for_source(situation: &Situation<'_>, state: &State) -> Option<Lateral> {
        let cdi = &situation.nav.cdi;
        if !cdi.is_guided() {
            return None;
        }
        match cdi.kind {
            SourceKind::Gps => Some(Lateral::Gps),
            SourceKind::Vor => situation.may_receive().is_ok().then_some(Lateral::Vor),
            SourceKind::Localizer => {
                situation.may_receive().ok()?;
                localizer_course(state, cdi.course_deg)
            }
        }
    }

    /// The modes of the approach being flown that has a path of its own.
    pub(super) fn approach_path(situation: &Situation<'_>) -> Option<(Lateral, Vertical)> {
        let nav = situation.nav;
        let heard = nav.cdi.right.is_some();
        if (heard && nav.cdi.kind == SourceKind::Localizer) || localizer_ahead(situation) {
            return Some((Lateral::Localizer, Vertical::Glideslope));
        }
        let guidance = approach_ahead(situation.fms)?;
        let given = nav.source == NavSource::Gps && !situation.fms.glidepath_lost();
        (given && guidance.has_glidepath()).then_some((Lateral::Gps, Vertical::Glidepath))
    }

    /// Captures the armed lateral mode when its course is near: within a dot, or where the
    /// turn onto it has to begin.
    pub(super) fn capture_lateral(&mut self, situation: &Situation<'_>, state: &State) {
        let Some(armed) = self.lateral_armed else {
            return;
        };
        let cdi = &situation.nav.cdi;
        if cdi.kind != SourceKind::Gps && situation.may_receive().is_err() {
            return;
        }
        let mode = match (armed, cdi.kind) {
            (Lateral::Gps, SourceKind::Gps) | (Lateral::Vor, SourceKind::Vor) => armed,
            (Lateral::Localizer | Lateral::BackCourse, SourceKind::Localizer) => {
                let Some(course) = localizer_course(state, cdi.course_deg) else {
                    return;
                };
                // With a glide slope armed only the front course can be meant.
                if self.path_armed == Some(Vertical::Glideslope) {
                    self.lateral_armed = Some(Lateral::Localizer);
                    if course == Lateral::BackCourse {
                        return;
                    }
                } else {
                    // The side that is flown already has nothing left to wait for.
                    self.lateral_armed = (course != self.lateral).then_some(course);
                }
                course
            }
            _ => return,
        };
        if self.lateral_armed.is_none() {
            return;
        }
        let turn_room = cdi
            .across_nm
            .is_some_and(|across| across.abs() < turn_width_nm(state, cdi.course_deg));
        if within_a_dot(situation) || turn_room {
            self.capture_as_lateral(mode);
        }
    }

    /// Captures the armed glide slope, glidepath or descent when it is reached. The path of
    /// the approach comes first: it ends the descent that led to it.
    pub(super) fn capture_path(&mut self, situation: &Situation<'_>, state: &State) {
        let Some(air) = &state.air else { return };
        if let Some(path) = self
            .path_armed
            .filter(|path| self.meets_path(*path, situation))
        {
            self.path_armed = None;
            self.descent_armed = None;
            self.altitude_armed = None;
            self.capture_as_vertical(path);
            return;
        }
        if self.meets_descent(situation, air) {
            self.descent_armed = None;
            self.altitude_armed = None;
            self.capture_as_vertical(Vertical::Profile);
        }
    }

    /// The aircraft, on the course of the approach, reaches its `path`.
    fn meets_path(&self, path: Vertical, situation: &Situation<'_>) -> bool {
        // A course the crew holds stops the sequence of the plan as well.
        let goes_on = !situation.fms.is_suspended() && situation.fms.obs_deg().is_none();
        let kind = match path {
            Vertical::Glidepath if goes_on => VerticalKind::Glidepath,
            Vertical::Glideslope if situation.may_receive().is_ok() => VerticalKind::Glideslope,
            _ => return false,
        };
        course_of(path, situation) == Some(self.lateral) && near_path(situation, kind)
    }

    /// The altitude the vertical mode is heading for, and the mode that captures it: with a
    /// descent flown or armed the first on the way down, its own or the selected one. Where
    /// both are the same it is the selected one.
    fn altitude_ahead(&self, situation: &Situation<'_>, altitude_ft: f64) -> (Vertical, f64) {
        let selected_ft = situation.selected_ft;
        let selected = (Vertical::SelectedCapture, selected_ft);
        let Some(target_ft) = situation.vnav.path.map(|path| path.target_ft) else {
            return selected;
        };
        let comes_first = target_ft > selected_ft;
        let ends_descent = comes_first
            && match self.vertical {
                Vertical::Profile => true,
                // The other modes may be climbing away from both.
                _ => self.descent_armed.is_some() && target_ft <= altitude_ft,
            };
        if ends_descent {
            (Vertical::ProfileCapture, target_ft)
        } else {
            selected
        }
    }

    /// Arms the capture of the altitude the vertical mode is heading for, if to any.
    pub(super) fn arm_altitude(&mut self, situation: &Situation<'_>, state: &State) {
        if let Some(air) = state.air.as_ref().filter(|_| self.director)
            && self.vertical.seeks_altitude()
        {
            let (mode, target) = self.altitude_ahead(situation, air.altitude_ft);
            // Nothing is armed while no altitude is selected.
            self.altitude_armed = target.is_finite().then_some(mode);
        }
    }

    /// Arms and captures the altitude the vertical mode is heading for.
    pub(super) fn capture_altitude(&mut self, situation: &Situation<'_>, state: &State) {
        let Some(air) = &state.air else { return };
        if self.vertical.captures() {
            self.level_off(situation, air, state);
            return;
        }
        if !self.vertical.seeks_altitude() {
            return;
        }
        self.arm_altitude(situation, state);
        let (mode, target) = self.altitude_ahead(situation, air.altitude_ft);
        let away = target - air.altitude_ft;
        // A mode the pilot begins at the altitude is to leave it, so it is not held to it.
        self.began_at_ft = self.began_at_ft.filter(|began| {
            away.abs() <= HOLD_WITHIN_FT && (target - began).abs() <= HOLD_WITHIN_FT
        });
        let closing_ft = (air.vs_fpm / 60.0 * CAPTURE_LEAD_S).abs();
        let approaching = away * air.vs_fpm > 0.0 && away.abs() <= closing_ft;
        let level = air.vs_fpm.abs() < LEVEL_FPM;
        let there = approaching || (level && away.abs() < 20.0);
        let leaving = level && self.began_at_ft.is_some();
        if there && !leaving {
            self.reference.altitude_ft = target;
            self.altitude_armed = Some(Vertical::Altitude);
            // The altitude of the descent is where it ends.
            if mode == Vertical::ProfileCapture {
                self.descent_armed = None;
            }
            self.capture_as_vertical(mode);
        }
    }

    /// Goes from the capture of an altitude to holding it.
    fn level_off(&mut self, situation: &Situation<'_>, air: &AirState, state: &State) {
        let selected_ft = situation.selected_ft;
        let target = self.reference.altitude_ft;
        // Another altitude selected meanwhile is a new one to look for.
        if self.vertical == Vertical::SelectedCapture && selected_ft != target {
            self.select_vertical(Vertical::Pitch, state);
            self.began_at_ft = None;
            self.arm_altitude(situation, state);
            return;
        }
        if (target - air.altitude_ft).abs() <= HOLD_WITHIN_FT {
            self.altitude_armed = None;
            self.reference.altitude_begun_ft = target;
            self.capture_as_vertical(Vertical::Altitude);
        }
    }
}

/// The course of a localizer the present heading leads onto; none without a heading.
fn localizer_course(state: &State, front_deg: f64) -> Option<Lateral> {
    let off = wrap_180(state.heading_deg? - front_deg).abs();
    Some(if off <= LOCALIZER_CONE_DEG {
        Lateral::Localizer
    } else {
        Lateral::BackCourse
    })
}

/// The course is less than a dot away.
pub(super) fn within_a_dot(situation: &Situation<'_>) -> bool {
    let cdi = &situation.nav.cdi;
    // For a heading there is nothing to wait for.
    cdi.on_heading || cdi.right.is_some_and(|right| right.abs() < ONE_DOT)
}

/// The aircraft is on the course and reaches the path of `kind`.
fn near_path(situation: &Situation<'_>, kind: VerticalKind) -> bool {
    let nav = situation.nav;
    let on_course = nav.cdi.right.is_some_and(|right| right.abs() < 1.0);
    let near = nav.vdi.is_some_and(|vdi| {
        vdi.kind == kind && !vdi.preview && vdi.up.is_some_and(|up| up.abs() < PATH_CAPTURE)
    });
    on_course && near
}

/// Width of the turn onto a course from the present track, nautical miles.
fn turn_width_nm(state: &State, course_deg: f64) -> f64 {
    let Some(track) = state.track_deg.or(state.heading_deg) else {
        return 0.0;
    };
    let turn = wrap_180(course_deg - track).abs().min(90.0).to_radians();
    // A standard-rate turn covers a circle in two minutes.
    let radius = state.speed_kt() / 60.0 * 2.0 / core::f64::consts::TAU;
    radius * (1.0 - cos(turn)) * 1.2
}
