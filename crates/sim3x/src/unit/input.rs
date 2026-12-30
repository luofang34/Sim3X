//! Fingers, knobs and keys.

mod ring;

use std::time::Duration;

use sim_glass::{Gesture, Knob, KnobRing, Point, UnitInput, pt};

use sim3x_avionics::command::{Command, Select};
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::suite::afcs::{AfcsKey, Lateral, Vertical};
use sim3x_avionics::suite::alerts::AlertLevel;
use sim3x_avionics::suite::settings::KnobAction;
use sim3x_avionics::{Suite, command::AlertCommand};

use super::act::{
    Act, DraftAct, Dragging, HazardAct, HazardWindow, MapAct, Nearest, Page, Popup, Setup, Tool,
};
use super::level::Level;
use super::popup::{devices_menu, has_menu, position_menu};
use super::state::{ChartAct, instruments_left};
use super::{DisplayUnit, Key, forms};

/// Seconds the knobs keep their other job after they were last used for it.
const OTHER_KNOB_S: f64 = 10.0;
/// Spread of two fingers that changes the range by a step.
const PINCH_STEP: f32 = 1.35;

/// What a knob works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum KnobJob {
    /// Heading and altitude.
    Main,
    /// What the pilot chose for the other set.
    Other(KnobAction),
    /// The page, or the window over it.
    Page,
    /// The slider on top.
    Volume(Level),
    /// The volume and the squelch of the radio being tuned.
    Com(u8),
    /// The volumes of the intercom.
    Intercom,
}

impl DisplayUnit {
    /// Takes one input at `now`, on the clock [`Self::draw`] is given, and returns what
    /// it asks of the avionics.
    pub fn handle(
        &mut self,
        input: &UnitInput<Key>,
        suite: &Suite,
        db: &dyn NavDb,
        now: Duration,
    ) -> Vec<Command> {
        let mut out = Vec::new();
        // Nobody works a knob or a button by a picture that is not there. A key can still
        // leave the page that is in the way.
        if self.blind && !matches!(input, UnitInput::Key(_) | UnitInput::HoldKey(_)) {
            return out;
        }
        if suite.status.display.is_dark() {
            out.extend(super::held::while_dark(input, suite));
            return out;
        }
        let now_s = now.as_secs_f64();
        match *input {
            UnitInput::Touch { finger, phase, at } => {
                if let Some(gesture) = self.touch.touch(finger, phase, at, now) {
                    self.press_navigator(gesture, suite, now);
                    self.gesture(gesture, suite, db, &mut out);
                }
            }
            UnitInput::Turn {
                knob,
                ring,
                detents,
            } => self.turn(Ring { knob, ring }, detents, suite, now_s, &mut out),
            UnitInput::Press(knob) => self.press(knob, suite, db, now_s, &mut out),
            UnitInput::Key(key) => self.key(key, suite, db, &mut out),
            UnitInput::HoldKey(key) => self.hold(key, suite, db, &mut out),
        }
        out
    }

    fn gesture(&mut self, gesture: Gesture, suite: &Suite, db: &dyn NavDb, out: &mut Vec<Command>) {
        match gesture {
            Gesture::Down(at) => {
                self.dragging = self.movable(at);
                self.spread = 1.0;
                self.state.focus = None;
                self.slide(at, suite, out);
            }
            Gesture::Tap(at) => {
                let under = self.hits.iter().rev().find(|hit| hit.rect.contains(at));
                match under.map(|hit| hit.action.clone()) {
                    Some(Act::Map(MapAct::Look)) => self.look_at(at),
                    Some(Act::Draft(DraftAct::Touch)) => self.touch_draft(at, suite, db),
                    Some(act) => self.act(act, suite, db, out),
                    None => {}
                }
            }
            Gesture::Drag { by, at, .. } => {
                self.drag(by, at);
                self.slide(at, suite, out);
            }
            Gesture::Pinch { about, scale } => self.pinch(about, scale),
            Gesture::DragEnd { .. } if matches!(self.dragging, Dragging::Leg(_)) => {
                self.dragging = Dragging::Nothing;
                self.drop_leg(suite, db);
            }
            Gesture::DragEnd { .. } | Gesture::Release | Gesture::Hold(_) => {
                self.dragging = Dragging::Nothing;
            }
        }
    }

    /// What a finger that comes down at `at` can move: the topmost list or map, unless a
    /// window lies over it.
    fn movable(&self, at: Point) -> Dragging {
        for hit in self.hits.iter().rev().filter(|hit| hit.rect.contains(at)) {
            match hit.action {
                Act::Scroll(list, limit) => return Dragging::List(list, limit),
                Act::Slide(slider) => return Dragging::Slider(slider, hit.rect),
                Act::Map(MapAct::Look) => return Dragging::Map,
                Act::Draft(DraftAct::Touch) => {
                    return self.leg_under(at).map_or(Dragging::Map, Dragging::Leg);
                }
                Act::Chart(ChartAct::Look(extent)) => return Dragging::Chart(extent),
                Act::Nothing => return Dragging::Nothing,
                _ => {}
            }
        }
        Dragging::Nothing
    }

    fn drag(&mut self, by: Point, at: Point) {
        match self.dragging {
            Dragging::Leg(leg) => self.pull_leg(leg, at),
            Dragging::List(list, limit) => {
                let along = if list.is_level() { by.x } else { by.y };
                self.state.scroll_by(list, -along, limit);
            }
            Dragging::Chart(extent) => self.state.chart.drag([by.x, by.y], extent),
            Dragging::Map => {
                let Some(map) = self.projection else { return };
                let middle = map.rect.centre();
                let [lat, lon] = map.unproject(pt(middle.x - by.x, middle.y - by.y));
                let centre = LatLon::new(lat, lon);
                self.state.map.centre = Some(centre);
                self.state.map.cursor = Some(centre);
                self.projection = Some(sim_glass::MapProjection {
                    lat_deg: lat,
                    lon_deg: lon,
                    ..map
                });
            }
            Dragging::Slider(..) | Dragging::Nothing => {}
        }
    }

    /// Sets the slider that the finger is on to where the finger is.
    fn slide(&self, at: Point, suite: &Suite, out: &mut Vec<Command>) {
        if let Dragging::Slider(slider, track) = self.dragging {
            out.push(forms::slid(slider, track, at.x, suite));
        }
    }

    fn pinch(&mut self, about: Point, scale: f32) {
        self.spread *= scale;
        let steps = if self.spread > PINCH_STEP {
            1
        } else if self.spread < 1.0 / PINCH_STEP {
            -1
        } else {
            return;
        };
        self.spread = 1.0;
        match self.movable(about) {
            Dragging::Map | Dragging::Leg(_) => self.state.map.zoom(steps),
            Dragging::Chart(_) => self.state.chart.act(ChartAct::Zoom(steps)),
            Dragging::List(..) | Dragging::Slider(..) | Dragging::Nothing => {}
        }
    }

    /// Whether a terminal chart has the whole page.
    pub(super) fn charted(&self) -> bool {
        let is_chart = |act: &Act| matches!(act, Act::Chart(ChartAct::Look(_)));
        self.state.chart.expanded && self.hits.iter().any(|hit| is_chart(&hit.action))
    }

    fn look_at(&mut self, at: Point) {
        let Some(map) = self.projection else { return };
        let [lat, lon] = map.unproject(at);
        // The map stands still while something on it is looked at.
        self.state.map.centre = Some(LatLon::new(map.lat_deg, map.lon_deg));
        self.state.map.cursor = Some(LatLon::new(lat, lon));
        self.state.map.feature = 0;
    }

    /// Whether a press on a knob gave it the work of the other, which lasts for a time.
    fn swapped(&self, now_s: f64) -> bool {
        self.state.other_until_s.is_some_and(|until| now_s < until)
    }

    /// Whether a knob sets the altimeter now.
    pub(super) fn baro_on_knob(&self, suite: &Suite, now_s: f64) -> bool {
        [Knob::Left, Knob::Right].iter().any(|knob| {
            matches!(
                self.job(*knob, suite, now_s),
                KnobJob::Other(KnobAction::CourseBaro | KnobAction::DirectorBaro)
            )
        })
    }

    /// What `knob` works now.
    pub(super) fn job(&self, knob: Knob, suite: &Suite, now_s: f64) -> KnobJob {
        // There is no flight to set anything of.
        if suite.status.display.configuration().is_some() {
            return KnobJob::Page;
        }
        let other = KnobJob::Other(suite.settings.pfd.other_knob);
        let left = instruments_left(suite);
        let main_side = (knob == Knob::Left) == left;
        if let Some(job) = self.radio_job(main_side, suite) {
            return job;
        }
        let windowed = !self.state.popups.is_empty() || self.state.split;
        if !main_side && windowed {
            return KnobJob::Page;
        }
        // A press gives each knob the work of the other.
        let swapped = self.swapped(now_s);
        if main_side == swapped {
            other
        } else {
            KnobJob::Main
        }
    }

    fn turn(
        &mut self,
        ring: Ring,
        detents: i32,
        suite: &Suite,
        now_s: f64,
        out: &mut Vec<Command>,
    ) {
        let job = self.job(ring.knob, suite, now_s);
        if Self::turn_level(job, ring.ring == KnobRing::Inner, detents, suite, out) {
            return;
        }
        if matches!(job, KnobJob::Main | KnobJob::Other(_)) && self.swapped(now_s) {
            self.state.other_until_s = Some(now_s + OTHER_KNOB_S);
        }
        let select = |select| Command::Select(select);
        let inner = ring.ring == KnobRing::Inner;
        // With the autopilot's window open in roll hold the inner knob banks the aircraft.
        let holds_bank = suite.afcs.lateral() == Some(Lateral::Roll);
        let window = self.state.popups.last() == Some(&Popup::ModeController);
        if inner && holds_bank && window {
            out.push(Command::Afcs(AfcsKey::Bank(detents)));
            return;
        }
        match (job, inner) {
            // What these work is done above.
            (KnobJob::Volume(_) | KnobJob::Com(_) | KnobJob::Intercom, _) => {}
            (KnobJob::Page, _) => self.turn_page_knob(inner, detents, suite),
            (KnobJob::Main | KnobJob::Other(KnobAction::HeadingAltitude), true) => {
                out.push(select(Select::TurnHeading(detents)));
            }
            (KnobJob::Main | KnobJob::Other(KnobAction::HeadingAltitude), false) => {
                out.push(select(Select::TurnAltitude(detents)));
            }
            (KnobJob::Other(_), false) => out.push(select(Select::TurnBaro(detents))),
            (KnobJob::Other(KnobAction::CourseBaro), true) => {
                out.push(select(Select::TurnCourse(detents)));
            }
            (KnobJob::Other(KnobAction::DirectorBaro), true) => {
                // The wheel's sense is nose down for a faster airspeed.
                let faster = matches!(
                    suite.afcs.vertical(),
                    Some(Vertical::Airspeed | Vertical::Glide)
                );
                let clicks = if faster { -detents } else { detents };
                out.push(Command::Afcs(AfcsKey::Wheel(clicks)));
            }
        }
    }

    fn turn_page_knob(&mut self, inner: bool, detents: i32, suite: &Suite) {
        if let Some(Popup::Pad(pad)) = self.state.popups.last_mut() {
            if inner {
                pad.turn(detents);
            } else {
                pad.step(detents);
            }
            return;
        }
        let windowed = self.configuring || !self.state.popups.is_empty();
        if self.state.starting && !windowed {
            // The start-up page has nothing to turn to.
            return;
        }
        // Clockwise looks closer, at a chart as at a map.
        let reversed = suite.settings.display.zoom_reversed;
        let steps = if reversed { -detents } else { detents };
        if inner && !windowed && self.charted() {
            self.state.chart.act(ChartAct::Zoom(steps));
        } else if windowed || (inner && !self.maps()) {
            let turned = !windowed && self.turn_tab(detents);
            if !turned {
                self.move_focus(detents);
            }
        } else if inner {
            if self.state.page == Page::Traffic {
                self.state.hazards.act(HazardAct::ZoomTraffic(steps));
            } else {
                self.state.map.zoom(steps);
            }
        } else {
            self.state.turn_page(detents, suite);
        }
    }

    /// Whether the page's inner ring changes a map's range.
    pub(super) fn maps(&self) -> bool {
        matches!(
            self.state.page,
            Page::Map | Page::Charts | Page::Terrain | Page::Traffic | Page::Weather
        )
    }

    fn press(
        &mut self,
        knob: Knob,
        suite: &Suite,
        db: &dyn NavDb,
        now_s: f64,
        out: &mut Vec<Command>,
    ) {
        let job = self.job(knob, suite, now_s);
        if self.press_level(job, suite, out) {
            return;
        }
        if job == KnobJob::Page {
            if matches!(self.state.popups.last(), Some(Popup::Pad(_))) {
                self.act(Act::Key(super::act::KeyCap::Enter), suite, db, out);
                return;
            }
            let at = self.on_knob();
            let focused = at.and_then(|at| self.focusable().nth(at));
            if self.changes_weather() {
                self.change_weather();
            } else if let Some(act) = focused.map(|hit| hit.action.clone()) {
                self.act(act, suite, db, out);
            }
            return;
        }
        if suite.settings.pfd.press_toggles_knob {
            let until = now_s + OTHER_KNOB_S;
            self.state.other_until_s = (!self.swapped(now_s)).then_some(until);
            return;
        }
        let synced = match self.job(knob, suite, now_s) {
            KnobJob::Other(KnobAction::CourseBaro) => Select::CentreCourse,
            KnobJob::Other(KnobAction::DirectorBaro) | KnobJob::Page => return,
            _ => Select::HeadingToCurrent,
        };
        out.push(Command::Select(synced));
    }

    pub(super) fn key(&mut self, key: Key, suite: &Suite, db: &dyn NavDb, out: &mut Vec<Command>) {
        if self.configuring {
            // The key leads from a page to the first one (190-01115-01 Rev. BA, sec. 31.4.16).
            if key == Key::Back && !self.state.popups.is_empty() {
                self.leave_window(suite, out);
            }
            return;
        }
        if self.key_at_power_on(key, suite, out) {
            return;
        }
        let state = &mut self.state;
        if state.starting {
            state.begin(&suite.settings.display);
        }
        match key {
            Key::Nearest => {
                let there = matches!(state.page, Page::Nearest(_)) && state.popups.is_empty();
                let page = if there {
                    state.main_page
                } else if suite.hazards.airspace_alert(&suite.alerts) {
                    Page::Nearest(Nearest::Airspace)
                } else {
                    Page::Nearest(Nearest::Airport)
                };
                state.show(page);
            }
            Key::DirectTo => self.direct_to(suite, db),
            Key::Menu => match state.popups.last_mut() {
                Some(Popup::MainMenu) => state.close(),
                Some(Popup::Tool(Tool::Cleaning { right })) => *right = !*right,
                Some(Popup::Setup(Setup::Position)) => state.open(position_menu()),
                Some(Popup::Setup(Setup::Devices)) => state.open(devices_menu()),
                Some(Popup::Tool(Tool::Databases)) => {
                    state.open(Popup::Tool(Tool::UpdateDatabases));
                }
                Some(open) if let Some(menu) = HazardWindow::menu_of(open) => {
                    state.open(Popup::Hazard(menu));
                }
                Some(window) if has_menu(window) => state.open(Popup::WindowMenu),
                Some(_) => {
                    state.popups.clear();
                    state.open(Popup::MainMenu);
                }
                None if state.split => state.open(Popup::PageMenu),
                None => state.open(Popup::PfdOptions),
            },
            Key::Back => self.back(suite, out),
        }
    }

    pub(super) fn back(&mut self, suite: &Suite, out: &mut Vec<Command>) {
        // The alert of a disconnection comes before anything else the key does.
        let afcs = suite.afcs.shown();
        if afcs.disconnected.is_some() || afcs.yaw_undamped.is_some() {
            out.push(Command::Afcs(AfcsKey::Acknowledge));
            return;
        }
        let state = &mut self.state;
        let crew = suite.alerts.crew.iter();
        let new = crew.filter(|alert| !alert.acknowledged);
        let warned = new.clone().any(|alert| alert.level == AlertLevel::Warning);
        if new.count() > 0 {
            out.push(Command::Alert(AlertCommand::Acknowledge));
        }
        // A warning flashes for the key: it does nothing else then. A caution asks for no
        // key, and must not be the reason that one seems dead.
        if warned {
            return;
        }
        if state.popups.last() == Some(&Popup::Messages) {
            // What came while they were on the screen has been read too.
            out.push(Command::Alert(AlertCommand::SeeMessages));
        }
        if !state.popups.is_empty() {
            self.leave_window(suite, out);
        } else if state.draft.is_some() {
            self.leave_draft();
        } else if state.picking.take().is_some()
            || (state.split && (state.map.centre.is_some() || state.map.points()))
        {
            state.map.act(MapAct::Recentre);
        } else if suite.settings.display.back_splits {
            state.toggle_split();
        } else {
            state.return_to_last();
        }
    }
}

/// A ring of a knob.
#[derive(Debug, Clone, Copy)]
struct Ring {
    knob: Knob,
    ring: KnobRing,
}
