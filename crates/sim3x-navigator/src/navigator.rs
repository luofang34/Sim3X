//! The unit.

use sim3x_lines::PositionReport;
use sim3x_tuning::TalkKey;

use crate::action::Key;
use crate::database::{Databases, in_use};
use crate::elapsed::counted;
use crate::home::{
    AirPlan, Arrival, ChecklistAt, ChecklistRequest, Descent, FuelPlan, ReminderDraft, Timer, Trip,
    TripPlan,
};
use crate::inputs::{Inputs, SharedPlans};
use crate::keys::Keys;
use crate::map::MapLook;
use crate::memory::Memory;
use crate::message::{Messages, Told};
use crate::pages::{Page, Pages, StartPage};
use crate::plan::{HoldTimer, PlanRequest};
use crate::position::{Fix, Navigation};
use crate::radios::tuner::Tuner;
use crate::scroll::Scroll;
use crate::setup::Setup;
use crate::times::{HOME_HOLD_S, KEYS_LIT_S, TEST_S};
use crate::user::UserDraft;
use crate::view::Notice;

/// The navigator.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Navigator {
    pub(crate) setup: Setup,
    pub(crate) memory: Memory,
    pub(crate) power: Power,
    pub(crate) session: Session,
    /// What reached it in the last step.
    pub(crate) inputs: Inputs,
    /// The radio for speech has a supply of its own, and with it the time of the talk key.
    pub(crate) talk: TalkKey,
    /// What it had kept could not be read when power came.
    pub(crate) has_lost_memory: bool,
}

/// What the unit is doing with its supply.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Power {
    /// Nobody has told of its supply yet. It is taken to have been working all along.
    Untold,
    /// It has none.
    Off,
    /// It has been on for so long, seconds.
    On {
        /// The time.
        for_s: f64,
    },
}

/// What is forgotten without power.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Session {
    pub(crate) keys: Keys,
    pub(crate) pages: Pages,
    /// The start pages are over.
    pub(crate) is_started: bool,
    /// The small knob was held down when power came (NPW-014).
    pub(crate) offers_every_update: bool,
    pub(crate) messages: Messages,
    pub(crate) fix: Fix,
    pub(crate) had_card: bool,
    /// The display that shares its plans was there.
    pub(crate) had_display: bool,
    pub(crate) notice: Option<Notice>,
    pub(crate) tuner: Tuner,
    /// Where the keyboard was swept to.
    pub(crate) key_set: usize,
    /// What is asked to be done to the plan, until somebody takes it.
    pub(crate) request: Option<PlanRequest>,
    /// The number of the plan in the catalogue to which that is to be done.
    pub(crate) request_for: Option<u32>,
    /// The crew has had an approach activated, and is asked about a hold in it.
    pub(crate) asks_hold: bool,
    /// Only the rows of the airways are shown and not their points. That it holds until power
    /// goes is assumed.
    pub(crate) collapses_airways: bool,
    /// That what it has counted goes with the power is assumed.
    pub(crate) timer: Timer,
    /// And so is it of the trip and the departure.
    pub(crate) trip: Trip,
    /// How the crew has the map.
    pub(crate) map: MapLook,
    /// What the crew has set to work out the density altitude.
    pub(crate) air: AirPlan,
    /// The descent that it plans.
    pub(crate) descent: Descent,
    /// How it plans its fuel.
    pub(crate) fuel: FuelPlan,
    /// Where and when it wants to know whether satellites are there.
    pub(crate) arrival: Arrival,
    pub(crate) trip_plan: TripPlan,
    /// The message that it writes for itself.
    pub(crate) draft: ReminderDraft,
    /// The waypoint that the crew makes or changes.
    pub(crate) own_waypoint: Option<UserDraft>,
    /// Active filter in the user waypoints menu.
    pub(crate) user_filter: crate::user::UserFilter,
    /// Outbound hold timer (sec. 6.7).
    pub(crate) hold_timer: HoldTimer,
    /// Selected checklist group and list (sec. 14.9). Cleared on power cycle.
    pub(crate) checklist_at: ChecklistAt,
    /// Pending checklist tick mutation request (sec. 14.9).
    pub(crate) checklist_request: Option<ChecklistRequest>,
}

impl Session {
    /// The session of a unit that has been working all along.
    fn running() -> Self {
        Self {
            pages: Pages::first(Page::Home(Scroll::default())),
            is_started: true,
            ..Self::starting(Keys::default())
        }
    }

    fn starting(keys: Keys) -> Self {
        Self {
            keys,
            pages: Pages::first(Page::Start(StartPage::Copyright)),
            is_started: false,
            offers_every_update: keys.is_down(Key::SmallKnob),
            messages: Messages::NONE,
            fix: Fix::default(),
            had_card: false,
            had_display: false,
            notice: None,
            tuner: Tuner::default(),
            key_set: 0,
            request: None,
            request_for: None,
            asks_hold: false,
            collapses_airways: false,
            timer: Timer::default(),
            trip: Trip::default(),
            map: MapLook::USUAL,
            air: AirPlan::default(),
            descent: Descent::default(),
            fuel: FuelPlan::default(),
            arrival: Arrival::default(),
            trip_plan: TripPlan::default(),
            draft: ReminderDraft::default(),
            own_waypoint: None,
            user_filter: crate::user::UserFilter::All,
            hold_timer: HoldTimer::default(),
            checklist_at: ChecklistAt::default(),
            checklist_request: None,
        }
    }
}

impl Navigator {
    /// The unit with what it kept, before anybody tells of its supply. If that is there in the
    /// first step the unit has been working all along; it comes on with its start pages only
    /// after it was off.
    pub fn remembered(memory: Memory, setup: Setup) -> Self {
        Self {
            setup,
            memory,
            power: Power::Untold,
            session: Session::running(),
            inputs: Inputs::only(false),
            talk: TalkKey::default(),
            has_lost_memory: false,
        }
    }

    /// The unit when what it had kept cannot be read: with `defaults`, and a message that says
    /// so until its supply goes (NPW-038).
    pub fn without_memory(defaults: Memory, setup: Setup) -> Self {
        Self {
            has_lost_memory: true,
            ..Self::remembered(defaults, setup)
        }
    }

    /// What it keeps while it has no power. A host stores it and gives it back.
    pub const fn memory(&self) -> Memory {
        self.memory
    }

    /// Whether it has power.
    pub const fn is_on(&self) -> bool {
        matches!(self.power, Power::On { .. })
    }

    /// Whether its start pages are over too.
    pub const fn is_started(&self) -> bool {
        self.is_on() && self.session.is_started
    }

    /// `inputs` reach the unit, `dt_s` seconds after the last time. A time that is negative or
    /// not finite counts as none.
    pub fn step(&mut self, inputs: &Inputs, dt_s: f64) {
        let step_s = counted(dt_s);
        self.inputs = *inputs;
        self.talk.follow(inputs.talks && inputs.is_com_fed, step_s);
        if !inputs.is_fed {
            self.lose_power();
            return;
        }
        self.power = match self.power {
            Power::On { for_s } => Power::On {
                for_s: for_s + step_s,
            },
            Power::Untold => Power::On { for_s: TEST_S },
            Power::Off => {
                self.session = Session::starting(self.session.keys);
                self.memory.reminders.begin();
                Power::On { for_s: 0.0 }
            }
        };
        self.session.had_card |= inputs.card.is_some();
        self.session.had_display |= inputs.shared_plans != SharedPlans::Silent;
        let is_silent = inputs.faults.satellites.is_silent;
        let fix = &mut self.session.fix;
        fix.follow(&inputs.satellites, is_silent, step_s);
        fix.follow_dead_reckoning(&inputs.satellites, inputs.leg.as_ref(), step_s);
        self.session.keys.pass(step_s);
        self.session.timer.pass(step_s, self.memory.timer);
        self.pass_trip(step_s);
        self.burn_fuel(step_s);
        self.pass_reminders(step_s);
        self.pass_radios(step_s);
        self.hold_keys();
        self.follow_map();
        self.follow_descent();
        self.follow_prediction();
        self.follow_messages();
        self.follow_hold();
        let hold = inputs.leg.as_ref().and_then(|leg| leg.hold);
        self.session.hold_timer.follow(hold, step_s);
    }

    fn lose_power(&mut self) {
        let mut keys = self.session.keys;
        keys.lose_power();
        self.session = Session::starting(keys);
        if self.is_on() {
            self.has_lost_memory = false;
        }
        self.power = Power::Off;
    }

    /// Keys that are held do their second meaning. HOME does nothing on the start pages; that
    /// is assumed.
    fn hold_keys(&mut self) {
        let has_held_home = self.session.keys.takes_hold(Key::Home, HOME_HOLD_S);
        if has_held_home && self.session.is_started {
            self.open_guidance();
        }
        self.session.keys.ignore_stuck();
    }

    /// The tests go on for as long as there is power: what they find is told then (NPW-029).
    pub(crate) fn follow_messages(&mut self) {
        let is_open = matches!(self.session.pages.shown, Page::Messages(_));
        let mut messages = self.session.messages;
        if !is_open {
            for place in messages.read_by_crew() {
                self.memory.reminders.read(place);
            }
        }
        messages.follow(|told| match told {
            Told::Unit(message) => self.has_cause(message),
            Told::Crew(place) => self.reminders().is_due(usize::from(place)),
        });
        if is_open {
            messages.read();
        }
        self.session.messages = messages;
    }

    /// Whether a message waits that nobody has read, which the display is told (NMS-009).
    pub fn has_unread_message(&self) -> bool {
        self.session.messages.has_unread()
    }

    /// How navigation by satellite stands. None without power.
    pub fn navigation(&self) -> Option<Navigation> {
        self.is_on().then_some(self.session.fix.navigation)
    }

    /// The position as it is lent to others. None while navigation is lost, though a position
    /// may still be there; that is assumed.
    pub fn position(&self) -> Option<PositionReport> {
        let is_usable = self.is_on() && self.session.fix.is_usable();
        self.inputs.satellites.report.filter(|_| is_usable)
    }

    /// Whether dead reckoning is active after a loss of GPS position in ENR or OCN (sec. 1.10).
    pub fn is_dead_reckoning(&self) -> bool {
        self.is_on() && self.session.fix.is_dead_reckoning()
    }

    /// The position used by the map: the satellite fix when usable, or the projected DR position.
    pub(crate) fn map_position(&self) -> Option<PositionReport> {
        self.position()
            .or_else(|| self.session.fix.dead_reckoning_report())
            .filter(|_| self.is_on())
    }

    /// The databases it can use now. A navigation database that is out of date goes on being
    /// used (NDB-004), obstacles only for a time (NDB-005). None of them before the crew has seen them at the start (NPW-016).
    pub fn databases(&self) -> Option<Databases> {
        let today = self.today();
        self.is_started().then(|| {
            self.installed()
                .map(|place| place.filter(|database| database.is_usable(today)))
        })
    }

    pub(crate) fn installed(&self) -> Databases {
        in_use(&self.memory.databases, self.inputs.card)
    }

    /// Whether the tests of the start still show their annunciations (NPW-002).
    pub(crate) fn is_testing(&self) -> bool {
        matches!(self.power, Power::On { for_s } if for_s < TEST_S)
    }

    /// Whether the keys of the frame are lit for the start (NPW-003).
    pub fn has_keys_lit_for_test(&self) -> bool {
        matches!(self.power, Power::On { for_s } if for_s < KEYS_LIT_S)
    }
}
