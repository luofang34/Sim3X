//! What an aircraft has beside its display, and what a host tells of it.

use alloc::vec::Vec;
use core::cmp::Reverse;

use serde::{Deserialize, Serialize};
use sim3x_avionics::sensed::{NavSignal, Satellite, Standby};
use sim3x_lines::SupplyInput;
use sim3x_navigator::{
    Airspaces, Catalog, CourseSource, Found, HazardsFeed, Leg, LegMore, LegsAsked, PageAnswer,
    Plan, SATELLITES, SafeHeights, Sensors, SharedPlans, Sight, SkyAsked, SkyTold, UserStore,
};
use sim3x_second_radio::KnownStation;

/// Which units an aircraft has beside the display, and how its installer has set them up. One
/// that is left out the display has within itself.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Fitting {
    /// The navigator, which has the first radio.
    pub navigator: Option<sim3x_navigator::Setup>,
    /// The second radio.
    pub second_radio: Option<sim3x_second_radio::Setup>,
    /// The transponder.
    pub transponder: Option<sim3x_transponder::Setup>,
    /// The standby display.
    pub standby: Option<sim3x_standby::Setup>,
}

/// What the units keep while they have no power, as far as it is known. A unit of which nothing
/// is known begins with what the display last heard of it.
///
/// The plans in the navigator's memory are not among it: they are many times as long as all the
/// rest, and [`Stack::stored_plans`](crate::Stack::stored_plans) gives them.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Kept {
    /// The navigator.
    pub navigator: Option<sim3x_navigator::Memory>,
    /// The second radio.
    pub second_radio: Option<sim3x_second_radio::Memory>,
    /// The transponder.
    pub transponder: Option<sim3x_transponder::Memory>,
    /// The standby display.
    pub standby: Option<sim3x_standby::Memory>,
}

impl Kept {
    /// It with what was known `earlier` of the units that it knows nothing of: one that an
    /// aircraft does not have forgets nothing meanwhile.
    #[must_use]
    pub fn or(self, earlier: Self) -> Self {
        Self {
            navigator: self.navigator.or(earlier.navigator),
            second_radio: self.second_radio.or(earlier.second_radio),
            transponder: self.transponder.or(earlier.transponder),
            standby: self.standby.or(earlier.standby),
        }
    }
}

/// The supplies of the units, each behind a breaker of its own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Feeds {
    /// That of the navigator.
    pub navigator: SupplyInput,
    /// That of the navigator's radio for speech.
    pub navigator_com: SupplyInput,
    /// That of the second radio.
    pub second_radio: SupplyInput,
    /// That of the transponder.
    pub transponder: SupplyInput,
    /// That of the standby display, which has a battery too.
    pub standby: SupplyInput,
}

impl Feeds {
    /// All of them are the same.
    pub const fn all(supply: SupplyInput) -> Self {
        Self {
            navigator: supply,
            navigator_com: supply,
            second_radio: supply,
            transponder: supply,
            standby: supply,
        }
    }
}

/// What reaches the navigator and not the display.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ToNavigator {
    /// The satellites that its receiver knows of.
    pub seen: [Option<Satellite>; SATELLITES],
    /// The answer to [`Navigator::asks_sky`](sim3x_navigator::Navigator::asks_sky).
    pub predicted: Option<SkyTold>,
    /// The clock of that receiver, which has a battery: seconds since the beginning of 1970.
    pub clock_utc_s: Option<f64>,
    /// The course that is selected at the display for its receiver, degrees.
    pub selected_course_deg: Option<f64>,
    /// The answer to what the page asks that it shows, which
    /// [`Stations::page`](crate::Stations::page) gives.
    pub page: Option<PageAnswer>,
    /// What its databases find under
    /// [`Navigator::looks_up`](sim3x_navigator::Navigator::looks_up).
    pub found: [Option<Found>; 4],
    /// What it shows of its plan, which [`Stack::plan`](crate::Stack::plan) gives.
    pub plan: Option<Plan>,
    /// What it shows of the plans in its memory, which [`Stack::catalog`](crate::Stack::catalog)
    /// gives.
    pub catalog: Option<Catalog>,
    /// The leg of the plan that is flown, which [`Stack::leg`](crate::Stack::leg) gives.
    pub leg: Option<Leg>,
    /// The answer to [`Navigator::asks_legs`](sim3x_navigator::Navigator::asks_legs).
    pub legs: [Option<LegMore>; LegsAsked::COUNT],
    /// What the display has for it of its own plan, which
    /// [`Stack::shared_plans`](crate::Stack::shared_plans) gives.
    pub shared_plans: SharedPlans,
    /// What the needle of the display follows of it, which
    /// [`Stack::course_source`](crate::Stack::course_source) gives.
    pub course_source: Option<CourseSource>,
    /// The airspaces that it
    /// [watches](sim3x_navigator::Navigator::watches_airspaces).
    pub airspaces: Option<Airspaces>,
    /// Magnetic variation where the aircraft is, degrees, east positive.
    pub variation_deg: Option<f64>,
    /// What the display tells it of its sensors, which
    /// [`Stack::sensors`](crate::Stack::sensors) gives.
    pub sensors: Sensors,
    /// What its databases tell while it
    /// [shows safe heights](sim3x_navigator::Navigator::shows_safe_heights).
    pub safe: SafeHeights,
    /// How light the dimmer of the cockpit asks it to be, as a share of its full light. None where it is
    /// wired to none, and while that is turned off.
    pub dimmer: Option<f64>,
    /// The waypoints of the crew, which [`Stack::user_store`](crate::Stack::user_store) gives.
    pub user_store: Option<UserStore>,
    /// Live hazard and service summaries, which [`Stack::hazards`](crate::Stack::hazards) gives.
    pub hazards: HazardsFeed,
}

impl ToNavigator {
    /// It with as many of `satellites` as the unit has places for, in the order of their numbers.
    /// Assumed: those of which its receiver has the least are left out.
    #[must_use]
    pub fn seeing(mut self, satellites: &[Satellite]) -> Self {
        let mut chosen: Vec<&Satellite> = satellites.iter().collect();
        chosen.sort_by_key(|satellite| Reverse(satellite.reception));
        chosen.truncate(SATELLITES);
        chosen.sort_by_key(|satellite| satellite.prn);
        self.seen = [None; SATELLITES];
        for (place, satellite) in self.seen.iter_mut().zip(chosen) {
            *place = Some(*satellite);
        }
        self
    }

    /// It with the answer to what the unit has `asked`: the `satellites` there, of which it is told
    /// those from which a receiver would find its place.
    #[must_use]
    pub fn predicting(mut self, asked: SkyAsked, satellites: &[Satellite]) -> Self {
        let mut seen = [None; SATELLITES];
        let used = satellites.iter().filter(|it| it.gives_distance());
        for (place, satellite) in seen.iter_mut().zip(used) {
            *place = Some(Sight {
                azimuth_deg: satellite.azimuth_deg,
                elevation_deg: satellite.elevation_deg,
            });
        }
        self.predicted = Some(SkyTold { asked, seen });
        self
    }
}

/// What reaches the second radio and not the display.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ToSecondRadio {
    /// The navigator tells it where it is.
    pub has_position: bool,
    /// It has no database of stations.
    pub lacks_database: bool,
    /// What its databases answer to
    /// [`SecondRadio::query`](sim3x_second_radio::SecondRadio::query).
    pub answer: Option<sim3x_second_radio::Answer>,
    /// The database that it searches, while it wants to know which that is.
    pub edition: Option<sim3x_second_radio::Edition>,
    /// The stations on its channels, by the databases and the position.
    pub labels: sim3x_second_radio::Labels,
    /// The range on its active channel for navigation, likewise.
    pub known: Option<KnownStation>,
}

/// What reaches the standby display and not the display.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ToStandby {
    /// What its own sensors measure. Whether it has found its level yet is for the unit to say, and
    /// what its altimeter is set to is its own.
    pub measured: Option<Standby>,
    /// Magnetic variation where the aircraft is, degrees, east positive.
    pub variation_deg: f64,
    /// External navigation guidance for the HSI page, which
    /// [`Stack::standby_nav`](crate::Stack::standby_nav) gives.
    pub nav: Option<sim3x_standby::Nav>,
    /// Wind vector for the HSI page, which
    /// [`Stack::standby_wind`](crate::Stack::standby_wind) gives.
    pub wind: Option<sim3x_standby::Wind>,
    /// Its key is held.
    pub power_is_down: bool,
    /// Its knob is held in.
    pub knob_is_down: bool,
}

/// What a host knows of the units in one step and the display has no reading for.
#[derive(Debug, Clone, PartialEq)]
pub struct Told {
    /// Their supplies.
    pub feeds: Feeds,
    /// For each radio, whether the talk keys of the pilot and the copilot are held and their
    /// audio panel leads them to it.
    pub talk: [[bool; 2]; 2],
    /// What the second radio hears on the standby for navigation, while
    /// [`Listening::nav_standby_khz`](crate::Listening) asks for that.
    pub nav_standby: Option<NavSignal>,
    /// The key of the transponder that takes figures back is down.
    pub clear_is_down: bool,
    /// What reaches the navigator alone.
    pub navigator: ToNavigator,
    /// What reaches the second radio alone.
    pub second_radio: ToSecondRadio,
    /// What reaches the standby display alone.
    pub standby: ToStandby,
}

impl Told {
    /// Nothing but the supplies: nobody talks, and no key is held.
    pub fn only(feeds: Feeds) -> Self {
        Self {
            feeds,
            talk: [[false; 2]; 2],
            nav_standby: None,
            clear_is_down: false,
            navigator: ToNavigator::default(),
            second_radio: ToSecondRadio::default(),
            standby: ToStandby::default(),
        }
    }
}
