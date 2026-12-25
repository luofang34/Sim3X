//! The glide of an aircraft whose engine has stopped.
//!
//! The external navigator guides the aircraft to the airport that is the best to glide to,
//! the director holds the speed of the best glide, the radio is made ready to call, and the
//! crew hears where to look. Which airport that is, [`Glide`] says; it is asked when the
//! glide begins and when the airport falls out of reach, and in between the crew is not
//! sent elsewhere.

mod calls;
mod chosen;
mod course;
mod ending;
mod failure;
mod measured;
#[cfg(test)]
mod tests;

use alloc::boxed::Box;

use serde::{Deserialize, Serialize};

use crate::aircraft::GlideControl;
use crate::command::{RadioCommand, TunerId};
use crate::earth::wrap_360;
use crate::navdata::{Airport, NavDb, NavPoint};
use crate::refusal::Refusal;
use crate::sensed::NavigatorLink;
use crate::sun::is_down;

use super::Suite;
use super::afcs::GlideModes;
use super::alerts::Sound;
use super::fms::{NavigatorCommand, PlanCommand, PlanSource, Replaced};
use super::glide::{Glide, Known, LandingRunway, Performance, Start};
use super::nav::NavSource;
use super::radios::GUARD_KHZ;
use calls::{Calls, Progress};
pub(super) use ending::Ending;
pub use failure::GlideFailure;
use measured::Measured;

/// The function arms where the aircraft has come this high above the ground, feet.
const ARMS_FT: f64 = 1_000.0;
/// It is armed no longer below this height, feet.
const DISARMS_FT: f64 = 200.0;
/// The servos are left alone this near to the airport, nautical miles.
const HANDS_ON_NM: f64 = 2.0;
/// Above this altitude it is not begun, feet.
const HIGHEST_FT: f64 = 65_000.0;
/// Full-scale deviation on the way to the airport, nautical miles.
const FULL_SCALE_NM: f64 = 0.3;

/// What is asked of the function.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GlideCommand {
    /// Begins it, by a key or a button of the display.
    Activate,
    /// The Direct-To key of the external navigator was held.
    NavigatorKey,
    /// The switch on the panel was pressed, which begins it and ends it.
    Switch,
    /// Ends it.
    Cancel,
    /// Goes to the airport that has come within reach.
    FlyOffered,
}

/// The airport a glide ends at.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Destination {
    /// The airport.
    pub airport: NavPoint,
    /// The runway chosen when the glide to it began.
    pub runway: LandingRunway,
}

/// A glide that is being flown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlownGlide {
    /// Where it goes, if any airport is within reach.
    pub to: Option<Destination>,
    /// Why it cannot be relied on now.
    pub failure: Option<GlideFailure>,
    /// What the navigators flew before they were led to an airport.
    replaced: Option<Box<Replaced>>,
    /// How the aircraft has been gliding of late.
    measured: Measured,
    /// Height left over the airport at the last look around, feet, if it is within reach.
    left_ft: Option<f64>,
    /// The surroundings have been looked at since the last step.
    looked: bool,
    calls: Calls,
}

impl FlownGlide {
    /// How far the aircraft now comes for the height it loses.
    #[must_use]
    pub fn ratio(&self) -> f64 {
        self.measured.ratio()
    }
}

/// The function.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct EmergencyGlide {
    /// The aircraft is, or was and has not come down again, high enough for it.
    pub armed: bool,
    /// The glide that is being flown.
    pub active: Option<FlownGlide>,
}

impl EmergencyGlide {
    /// A glide is flown and no airport is within its reach.
    pub(super) fn leads_nowhere(&self) -> bool {
        self.active.as_ref().is_some_and(|glide| glide.to.is_none())
    }

    fn arm(&mut self, above_ground_ft: Option<f64>, on_ground: bool) {
        self.armed = match above_ground_ft {
            _ if on_ground => false,
            Some(ft) if ft >= ARMS_FT => true,
            Some(ft) if ft < DISARMS_FT => false,
            _ => self.armed,
        };
    }
}

impl Suite {
    /// Whether an emergency glide could be begun now.
    #[must_use]
    pub fn can_begin_glide(&self) -> bool {
        let fitted = self.aircraft.navigators.emergency_glide.is_fitted();
        let ready = self.emergency_glide.armed && self.emergency_glide.active.is_none();
        fitted && ready && self.has_all_for_glide()
    }

    /// Whether everything is there that a glide needs beside the height to begin it at.
    fn has_all_for_glide(&self) -> bool {
        let level = self.sensed.attitude.is_some();
        let low = self.flight.altitude_ft.is_some_and(|ft| ft <= HIGHEST_FT);
        level && low && self.glide_error().is_none()
    }

    /// The airport that has come within reach of a glide that goes to none. The crew takes
    /// it at the external navigator, or does not.
    #[must_use]
    pub fn offered_airport(&self) -> Option<&NavPoint> {
        let active = self.emergency_glide.active.as_ref()?;
        self.glide.best.as_ref().filter(|_| active.to.is_none())
    }

    /// Works out where a glide from `start` ends, and the one that is being flown.
    pub(super) fn look_at_glide(&mut self, start: Start, db: &dyn NavDb) {
        let weather = self.sensed.weather.as_ref();
        let known = Known {
            glides: Performance::of(&self.aircraft),
            limits: self.aircraft.glide_limits,
            dark: self.sensed.utc_s.is_some_and(|utc| is_down(start.at, utc)),
            db,
            reports: weather.map_or(&[], |weather| &weather.metars),
        };
        let Some(active) = &mut self.emergency_glide.active else {
            self.glide = Glide::from(start, known);
            return;
        };
        let to = active.to.as_ref().map(|to| &to.airport);
        (self.glide, active.left_ft) = Glide::flown(start, known, active.ratio(), to);
        active.looked = true;
    }

    pub(super) fn command_glide(
        &mut self,
        command: GlideCommand,
        db: &dyn NavDb,
    ) -> Result<(), Refusal> {
        let control = self.aircraft.navigators.emergency_glide;
        let flown = self.emergency_glide.active.is_some();
        match (command, control) {
            (_, GlideControl::None)
            | (GlideCommand::Switch, GlideControl::Keys)
            | (GlideCommand::NavigatorKey, GlideControl::Switch) => Err(Refusal::NotInstalled),
            (GlideCommand::Switch | GlideCommand::Cancel, _) if flown => {
                self.end_glide(Ending::Cancelled, db);
                Ok(())
            }
            (GlideCommand::Cancel, _) => Err(Refusal::NoSuchItem),
            (GlideCommand::FlyOffered, _) => {
                self.offered_airport().ok_or(Refusal::NoSuchItem)?;
                self.glide_to(self.best_landing(), db);
                Ok(())
            }
            (GlideCommand::Activate, _) => self.begin_glide(db),
            (GlideCommand::NavigatorKey | GlideCommand::Switch, _) => {
                self.begin_glide(db).inspect_err(|_| self.say_why_not())
            }
        }
    }

    /// Answers whoever asked for a glide by a key that is there whether there can be one or
    /// not.
    fn say_why_not(&mut self) {
        if self.fms.navigator.link == NavigatorLink::Silent {
            return;
        }
        // Height does not help where something else is missing.
        self.alerts.play(if self.has_all_for_glide() {
            Sound::GlideTooLow
        } else {
            Sound::GlideDisabled
        });
    }

    fn best_landing(&self) -> Option<Destination> {
        let Glide { best, runway, .. } = &self.glide;
        let (airport, runway) = best.clone().zip(runway.clone())?;
        Some(Destination { airport, runway })
    }

    fn begin_glide(&mut self, db: &dyn NavDb) -> Result<(), Refusal> {
        if self.emergency_glide.active.is_some() {
            return Ok(());
        }
        if !self.can_begin_glide() {
            return Err(Refusal::NotArmed);
        }
        self.emergency_glide.active = Some(FlownGlide {
            to: None,
            failure: None,
            replaced: None,
            measured: Measured::from(self.aircraft.glide_ratio),
            left_ft: None,
            looked: false,
            calls: Calls::default(),
        });
        self.alerts.play(Sound::GlideActive);
        self.glide_to(self.best_landing(), db);
        let to = self
            .emergency_glide
            .active
            .as_ref()
            .and_then(|a| a.to.as_ref());
        // Near the airport the pilot is about to land and keeps the controls.
        let near = to.is_some_and(|to| {
            let nm = self.miles_to(&to.airport);
            nm.is_some_and(|nm| nm <= HANDS_ON_NM)
        });
        if !near && self.status.display.is_on() {
            let mut afcs = self.afcs.clone();
            afcs.engage_for_glide(&self.situation());
            self.go_on_with(afcs);
        }
        Ok(())
    }

    /// Sends the aircraft to `landing`, or straight on with level wings where there is none.
    fn glide_to(&mut self, landing: Option<Destination>, db: &dyn NavDb) {
        let to = landing.filter(|to| self.route_to(&to.airport, db).is_ok());
        // A dark display has no flight director.
        if self.status.display.is_on() {
            let mut afcs = self.afcs.clone();
            let modes = GlideModes {
                along_plan: to.is_some(),
                ias_kt: self.aircraft.glide_kt,
            };
            afcs.begin_glide(modes, &self.situation());
            self.go_on_with(afcs);
        }
        let station = to.as_ref().and_then(|to| db.airport(&to.airport.ident));
        let khz = station.as_ref().and_then(Airport::called).map(|f| f.khz);
        let tune = RadioCommand::Standby(TunerId::Com(0), khz.unwrap_or(GUARD_KHZ));
        // A frequency the radio does not cover leaves the one that everybody watches.
        if self.radios.command(tune, &self.sensed).is_err() {
            let guard = RadioCommand::Standby(TunerId::Com(0), GUARD_KHZ);
            self.radios.command(guard, &self.sensed).ok();
        }
        let progress = self.progress(to.as_ref().map(|to| &to.airport));
        let Some(active) = &mut self.emergency_glide.active else {
            return;
        };
        active.to = to;
        active.left_ft = None;
        active.looked = false;
        let (calls, first) = Calls::beginning(&progress);
        active.calls = calls;
        self.alerts.play(first);
    }

    /// Has the external navigator steer straight to `airport`. Its plan is gone then.
    fn route_to(&mut self, airport: &NavPoint, db: &dyn NavDb) -> Result<(), Refusal> {
        let before = self.fms.flown_now();
        let mut fms = self.fms.clone();
        for plan in [
            PlanCommand::Source(PlanSource::Navigator),
            PlanCommand::Clear,
            PlanCommand::DirectTo(Box::new(airport.clone()), None),
        ] {
            let command = NavigatorCommand::Plan(plan);
            fms.command_navigator(command, self.flight.variation_deg, db)?;
        }
        fms.hold_scale(FULL_SCALE_NM);
        self.go_on_along(fms);
        // Led on from one airport to another, the plan of the crew is the one before the first.
        if let Some(active) = &mut self.emergency_glide.active {
            active.replaced.get_or_insert_with(|| Box::new(before));
        }
        self.nav
            .choose(NavSource::Gps, &self.sensed, &self.fms, Some(db));
        self.navigate();
        Ok(())
    }

    fn miles_to(&self, airport: &NavPoint) -> Option<f64> {
        let here = self.sensed.gps?.at;
        Some(here.distance_nm(airport.at))
    }

    /// Where the aircraft is on the way to `airport`.
    fn progress(&self, airport: Option<&NavPoint>) -> Progress {
        let place = airport.zip(self.sensed.gps).map(|(airport, fix)| {
            let magnetic = self.sensed.attitude.and_then(|a| a.heading_deg);
            let nose = magnetic.map(|deg| wrap_360(deg + self.flight.variation_deg));
            let bearing = fix.at.course_deg(airport.at) - nose.unwrap_or(fix.track_deg);
            (fix.at.distance_nm(airport.at), bearing)
        });
        Progress {
            to: airport.is_some(),
            place,
            above_ground_ft: self.flight.above_ground_ft,
            coupled: self.afcs.engaged,
            left_ft: self.emergency_glide.active.as_ref().and_then(|a| a.left_ft),
        }
    }

    /// What there is to be said of a glide now.
    pub(super) fn standing_of_glide(&self) -> [Option<Sound>; 3] {
        let Some(glide) = &self.emergency_glide.active else {
            return [Some(Sound::GlideCancelled), None, None];
        };
        if glide.failure.is_some() {
            return [Some(Sound::GlideFailed), None, None];
        }
        let airport = glide.to.as_ref().map(|to| &to.airport);
        let progress = self.progress(airport);
        let [first, second] = glide.calls.standing(&progress);
        [Some(Sound::AirportOutOfRange), first, second]
    }

    /// Goes on with a glide that is being flown, and arms the function for another.
    pub(super) fn go_on_gliding(&mut self, dt_s: f64, db: &dyn NavDb) {
        if !self.aircraft.navigators.emergency_glide.is_fitted() {
            return;
        }
        let on_ground = self.sensed.on_ground;
        self.emergency_glide
            .arm(self.flight.above_ground_ft, on_ground);
        // Whoever flies on, the external navigator no longer leads the glide.
        if on_ground || self.fms.navigator.link != NavigatorLink::Working {
            self.end_glide(Ending::Over, db);
        }
        if self.glide_fails() {
            return;
        }
        let Some(active) = &self.emergency_glide.active else {
            return;
        };
        let to = active.to.as_ref().map(|to| &to.airport);
        let progress = self.progress(to);
        let motion = self.sensed.air.zip(self.flight.tas_kt);
        let accel_kt_s = self.flight.accel_kt_s;
        let Some(active) = &mut self.emergency_glide.active else {
            return;
        };
        if let Some((air, tas_kt)) = motion {
            active.measured.step(tas_kt, accel_kt_s, air.vs_fpm, dt_s);
        }
        let looked = core::mem::take(&mut active.looked);
        let landing = active.calls.is_landing();
        let lost = looked && progress.to && active.left_ft.is_none() && !landing;
        if lost {
            self.alerts.play(Sound::AirportOutOfRange);
            self.glide_to(self.best_landing(), db);
            return;
        }
        if let Some(sound) = active.calls.step(&progress, dt_s) {
            self.alerts.play(sound);
        }
        self.lay_course_anew();
    }
}
