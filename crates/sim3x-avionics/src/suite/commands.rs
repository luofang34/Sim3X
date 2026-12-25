//! Doing what the pilots ask for.
//!
//! A command is done whole or refused whole: a refused one changes nothing but the message
//! that says why. What the command changed is worked into the guidance at once, so the next
//! command finds it, however soon it comes.

use crate::command::{
    AlertCommand, Command, NavCommand, RadioCommand, Select, Setting, TunerId, VnavCommand,
};
use crate::earth::wrap_360;
use crate::navdata::NavDb;
use crate::refusal::{PlanRefusal, Refusal};
use crate::sensed::NavGuidance;
use libm::round;

use super::Suite;
use super::afcs::AfcsKey;
use super::emergency_glide::Ending;
use super::flight::altimeter_for;
use super::fms::{Fms, NavigatorCommand, PlanCommand};
use super::logs::LogCommand;
use super::logs::track::TrackCommand;
use super::messages::Notice;
use super::nav::{NavSource, SourceKind};

/// `value`, if it is a number at all: a command may come over a network.
fn number(value: f64) -> Result<f64, Refusal> {
    value
        .is_finite()
        .then_some(value)
        .ok_or(Refusal::ValueOutOfRange)
}

impl Suite {
    /// Does `command`.
    ///
    /// # Errors
    ///
    /// Returns why it was refused. The crew is told too, and nothing else has changed.
    pub fn command(&mut self, command: Command, db: &dyn NavDb) -> Result<(), Refusal> {
        let steers = matches!(
            command,
            Command::Select(Select::Course(_) | Select::TurnCourse(_) | Select::CentreCourse)
                | Command::Nav(_)
                | Command::Plan(_)
                | Command::Navigator(_)
                | Command::Vnav(_)
        );
        let asked = command.clone();
        let done = self.act(command, db);
        match done {
            Ok(()) if steers => self.navigate(),
            Ok(()) => {}
            Err(refusal) => {
                let notice = Notice::of(refusal, &asked).map(Notice::text);
                if let Some(message) = notice.or(refusal.message()) {
                    self.alerts.tell(message, self.sensed.uptime_s);
                }
            }
        }
        self.nav.measure(&self.sensed, db);
        done
    }

    fn act(&mut self, command: Command, db: &dyn NavDb) -> Result<(), Refusal> {
        if !self.reaches(&command) {
            return Err(Refusal::UnitSilent);
        }
        match command {
            Command::Select(select) => return self.select(select),
            Command::Nav(nav) => return self.command_nav(nav, db),
            Command::Radio(radio) => return self.command_radio(radio),
            Command::Plan(plan) => return self.command_plan(plan, db),
            Command::Navigator(navigator) => return self.command_navigator(navigator, db),
            Command::Afcs(key) => return self.press(key),
            Command::EmergencyGlide(glide) => return self.command_glide(glide, db),
            Command::Check(check) => return self.check(check),
            Command::Load(load) => return self.load.command(load),
            Command::Databases(databases) => return self.updates.command(databases),
            Command::Log(LogCommand::Track(TrackCommand::Export(index))) => {
                let track = self.logs.track.saved.get(index);
                let title = &track.ok_or(Refusal::NoSuchItem)?.name;
                return self.fms.card.export_track(index, title);
            }
            Command::Log(log) => return self.logs.command(log, self.sensed.utc_s),
            Command::Proximity(proximity) => return self.proximity.command(proximity),
            Command::Gps(gps) => return self.receiver.command(gps),
            Command::Vnav(vnav) => return self.command_vnav(vnav),
            Command::Engine(engine) => return self.engine.command(engine, &self.aircraft),
            Command::Alert(AlertCommand::Acknowledge) => {
                self.alerts.acknowledge();
                self.afcs.acknowledge();
            }
            Command::Alert(AlertCommand::SeeMessages) => self.alerts.see_messages(),
            Command::Alert(AlertCommand::SilenceTerrain) => {
                self.hazards.silence_terrain();
            }
            Command::Alert(AlertCommand::SilenceTraffic) => {
                self.hazards.traffic_silenced = self.hazards.traffic_alert().is_some();
            }
            Command::Timer(timer) => self.timers.command(timer),
            Command::Set(Setting::Nearest(nearest)) => {
                number(nearest.criteria.runway_ft)?;
                self.settings.nearest = nearest;
            }
            Command::Set(setting) => self.set(setting),
            Command::MemoryFull(full) => self.status.memory_full = full,
            Command::RestartDisplay => self.restart_display(),
        }
        Ok(())
    }

    /// Whether the director would do something with `key` now.
    #[must_use]
    pub fn would_take(&self, key: AfcsKey) -> bool {
        self.aircraft.has_own_autopilot() && self.afcs.clone().press(key, &self.situation()).is_ok()
    }

    /// Presses a key on a copy of the director, which is kept if the key did something.
    fn press(&mut self, key: AfcsKey) -> Result<(), Refusal> {
        if !self.aircraft.has_own_autopilot() {
            return Err(Refusal::NotInstalled);
        }
        let mut afcs = self.afcs.clone();
        afcs.press(key, &self.situation())?;
        self.go_on_with(afcs);
        if key == AfcsKey::TakeoffGoAround && !self.sensed.on_ground {
            self.go_missed();
        }
        Ok(())
    }

    /// Going around on an approach with guidance starts its missed approach.
    fn go_missed(&mut self) {
        let mut fms = self.fms.clone();
        // Not on the missed approach itself, nor on the way to an approach only loaded.
        let on_approach = fms.approach_active() && !fms.on_missed();
        let steers = self.nav.cdi.is_guided();
        if on_approach && steers && fms.fly_missed(self.here()).is_ok() {
            self.fms = fms;
            self.show(NavSource::Gps, None);
            self.navigate();
        }
    }

    fn here(&self) -> super::fms::Here {
        super::fms::Here {
            at: self.sensed.gps.map(|fix| fix.at),
            variation_deg: self.flight.variation_deg,
        }
    }

    /// Changes a copy of the plan, which is kept if all of it could be done.
    fn command_plan(&mut self, plan: PlanCommand, db: &dyn NavDb) -> Result<(), Refusal> {
        self.may_change_plan(&plan)?;
        let direct = matches!(plan, PlanCommand::DirectTo(..));
        let long = matches!(&plan, PlanCommand::Receive(plan) if plan.is_too_long());
        let mut fms = self.fms.clone();
        fms.command(plan, self.here(), db)?;
        let transferred = fms.card.has_transferred_since(&self.fms.card);
        let long = long || fms.card.has_cut_since(&self.fms.card);
        self.go_on_along(fms);
        if transferred {
            let told = Notice::TransferComplete.text();
            self.alerts.tell(told, self.sensed.uptime_s);
        }
        if long {
            let told = Notice::RouteTruncated.text();
            self.alerts.tell(told, self.sensed.uptime_s);
        }
        if direct {
            self.end_glide(Ending::ElsewhereBound, db);
        }
        Ok(())
    }

    fn command_navigator(
        &mut self,
        command: NavigatorCommand,
        db: &dyn NavDb,
    ) -> Result<(), Refusal> {
        if !self.aircraft.navigators.external {
            return Err(PlanRefusal::NavigatorOff.into());
        }
        if let NavigatorCommand::Plan(plan) = &command {
            self.may_change_plan(plan)?;
        }
        let direct = matches!(command, NavigatorCommand::Plan(PlanCommand::DirectTo(..)));
        if let NavigatorCommand::Plan(PlanCommand::DirectTo(point, _)) = &command
            && self.glides_on_to(point, db)
        {
            return Ok(());
        }
        let mut fms = self.fms.clone();
        fms.command_navigator(command, self.flight.variation_deg, db)?;
        self.go_on_along(fms);
        if direct {
            self.end_glide(Ending::ElsewhereBound, db);
        }
        Ok(())
    }

    /// Takes the plans as the pilot has now made them. The director must not follow another
    /// navigator than it was told to.
    pub(super) fn go_on_along(&mut self, fms: Fms) {
        let switched = fms.source != self.fms.source && self.nav.source == NavSource::Gps;
        let on_approach = self.fms.approach_active() && !self.fms.on_missed();
        self.fms = fms;
        self.check_descent();
        // The missed approach is flown by satellite, whatever led down the approach (navigator's
        // guide, "Automatic CDI Source Selection & Missed Approaches").
        if on_approach && self.fms.on_missed() {
            self.show(NavSource::Gps, None);
        }
        if switched {
            self.navigate();
            let mut afcs = self.afcs.clone();
            afcs.source_chosen(NavSource::Gps, &self.situation());
            self.afcs = afcs;
        }
    }

    /// Ends a descent to a waypoint that is no longer ahead, which has nothing to end at.
    pub(super) fn check_descent(&mut self) {
        let flown = |ident: &str| {
            let leg_end = self.fms.leg.as_ref().map(|leg| &leg.to);
            let mut ahead = self.fms.ahead().iter().chain(leg_end);
            ahead.any(|leg| leg.ends_at().is_some_and(|end| end.ident == ident))
        };
        let profile = self.vnav.profile.as_ref();
        if profile.is_some_and(|profile| !flown(&profile.waypoint)) {
            self.vnav.set(None);
            let cancelled = Notice::VnavCancelled.text();
            self.alerts.tell(cancelled, self.sensed.uptime_s);
        }
    }

    fn command_vnav(&mut self, vnav: VnavCommand) -> Result<(), Refusal> {
        match vnav {
            VnavCommand::Set(Some(profile)) => {
                number(profile.rate_fpm + profile.altitude_ft + profile.before_nm)?;
                self.vnav.set(Some(profile));
            }
            VnavCommand::Set(None) => self.vnav.set(None),
            VnavCommand::Capture => {
                if !self.vnav.capture(self.flight.altitude_ft) {
                    return Err(Refusal::NoVerticalProfile);
                }
            }
            VnavCommand::Messages(on) => self.vnav.messages = on,
        }
        Ok(())
    }

    fn select(&mut self, select: Select) -> Result<(), Refusal> {
        let measured = Refusal::NothingMeasured;
        let selections = &mut self.selections;
        match select {
            Select::Heading(deg) => selections.set_heading(number(deg)?),
            Select::TurnHeading(clicks) => selections.turn_heading(clicks),
            Select::HeadingToCurrent => {
                let heading = self.sensed.attitude.and_then(|a| a.heading_deg);
                selections.set_heading(round(heading.ok_or(measured)?));
            }
            Select::Altitude(ft) => selections.set_altitude(number(ft)?),
            Select::TurnAltitude(clicks) => {
                selections.turn_altitude(clicks, self.flight.altitude_ft)
            }
            Select::AltitudeToCurrent => {
                let altitude = self.flight.altitude_ft.ok_or(measured)?;
                selections.set_altitude(round(altitude / 10.0) * 10.0);
            }
            Select::Baro(inhg) => selections.set_baro(number(inhg)?),
            Select::TurnBaro(clicks) => selections.turn_baro(clicks),
            Select::BaroForField => {
                let field = self.nearest_airport.as_ref().and_then(|a| a.elevation_ft);
                let (field, air) = field.zip(self.sensed.air).ok_or(measured)?;
                let inhg = altimeter_for(air.pressure_alt_ft, field);
                selections.set_baro(round(inhg * 100.0) / 100.0);
            }
            Select::Course(deg) => match self.nav.source {
                NavSource::Vloc(receiver) => {
                    selections.set_course(usize::from(receiver), number(deg)?);
                }
                // Setting a course through a point ends the sequence of the plan, which
                // the pilot asks for by itself.
                NavSource::Gps => {
                    let deg = number(deg)?;
                    return self.fms.turn_held_course(|_| deg);
                }
            },
            Select::TurnCourse(clicks) => return self.turn_course(clicks),
            Select::CentreCourse => return self.centre_course(),
            Select::Minimums(ft) => {
                selections.minimums_ft = ft.map(number).transpose()?;
            }
            Select::ResetG => self.flight.reset_g(),
            Select::GpsSteering(_) if self.aircraft.has_own_autopilot() => {
                return Err(Refusal::NotInstalled);
            }
            Select::GpsSteering(on) => selections.gps_steering = on,
        }
        Ok(())
    }

    fn turn_course(&mut self, clicks: i32) -> Result<(), Refusal> {
        let turned = |deg: f64| round(deg) + f64::from(clicks);
        match self.nav.source {
            NavSource::Vloc(receiver) => {
                let receiver = usize::from(receiver);
                let now = self.selections.course_deg.get(receiver).copied();
                let now = now.ok_or(Refusal::NoSuchRadio)?;
                self.selections.set_course(receiver, turned(now));
            }
            // The course of a leg is the plan's until the pilot holds one through its end.
            NavSource::Gps => {
                return self.fms.turn_held_course(turned);
            }
        }
        Ok(())
    }

    /// The course to the station from where the aircraft is.
    fn centre_course(&mut self) -> Result<(), Refusal> {
        let NavSource::Vloc(receiver) = self.nav.source else {
            return Err(Refusal::NoReference);
        };
        let receiver = usize::from(receiver);
        let signal = self.sensed.nav.get(receiver).and_then(Option::as_ref);
        let Some(NavGuidance::Vor { radial_deg }) = signal.map(|signal| signal.guidance) else {
            return Err(Refusal::NothingMeasured);
        };
        let course = round(wrap_360(radial_deg + 180.0));
        self.selections.set_course(receiver, course);
        Ok(())
    }

    fn command_nav(&mut self, nav: NavCommand, db: &dyn NavDb) -> Result<(), Refusal> {
        let fitted = self.aircraft.nav_receivers;
        match nav {
            NavCommand::NextSource => {
                let mut source = self.nav.source.next();
                while matches!(source, NavSource::Vloc(n) if n >= fitted) {
                    source = source.next();
                }
                self.show(source, Some(db));
            }
            NavCommand::Source(NavSource::Vloc(n)) if n >= fitted => {
                return Err(Refusal::NoSuchRadio);
            }
            NavCommand::Source(source) => self.show(source, Some(db)),
            NavCommand::Bearing(pointer, source) => {
                let chosen = self.nav.bearing_sources.get_mut(usize::from(pointer));
                *chosen.ok_or(Refusal::NoSuchItem)? = source;
            }
        }
        Ok(())
    }

    /// Shows `source` on the needle. The director must not go on along a course that is no
    /// longer the one shown.
    fn show(&mut self, source: NavSource, db: Option<&dyn NavDb>) {
        let before = self.nav.source;
        self.nav.choose(source, &self.sensed, &self.fms, db);
        if self.nav.source != before {
            self.navigate();
            let mut afcs = self.afcs.clone();
            afcs.source_chosen(before, &self.situation());
            self.afcs = afcs;
        }
    }

    fn retuned(&mut self, id: TunerId) {
        if let (TunerId::Nav(n), NavSource::Vloc(selected)) = (id, self.nav.source)
            && n == selected
            && self.nav.cdi.kind != SourceKind::Gps
        {
            let mut afcs = self.afcs.clone();
            afcs.station_tuned(&self.situation());
            self.afcs = afcs;
        }
    }

    fn command_radio(&mut self, radio: RadioCommand) -> Result<(), Refusal> {
        if radio.radio().is_some_and(|id| !self.aircraft.has_radio(id)) {
            return Err(Refusal::NoSuchRadio);
        }
        let tuned = match radio {
            RadioCommand::Swap(id) | RadioCommand::Active(id, _) => Some(id),
            _ => None,
        };
        self.radios.command(radio, &self.sensed)?;
        if let Some(id) = tuned {
            self.retuned(id);
        }
        Ok(())
    }

    fn set(&mut self, setting: Setting) {
        let settings = &mut self.settings;
        match setting {
            Setting::Units(units) => settings.units = units,
            Setting::Pfd(pfd) => settings.pfd = pfd,
            Setting::Display(display) => settings.display = display,
            Setting::Sound(sound) => settings.sound = sound,
            Setting::Time(time) => settings.time = time,
            Setting::Position(position) => settings.position = position,
            Setting::Alarms(alarms) => settings.alarms = alarms,
            Setting::Engine(engine) => settings.engine = engine,
            Setting::DataBar(bar) => settings.data_bar = bar,
            Setting::Map(map) => settings.map = map,
            Setting::Hazards(hazards) => settings.hazards = hazards,
            Setting::Info(fields) => settings.info_fields = fields,
            Setting::Track(track) => settings.track = track,
            Setting::Nearest(nearest) => settings.nearest = nearest,
        }
    }
}
