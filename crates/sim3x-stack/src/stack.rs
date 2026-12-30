//! The units put together.

use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::refusal::Refusal;
use sim3x_avionics::sensed::failures::Failures;
use sim3x_avionics::sensed::power::{LEAST_VOLTS, RIDES_THROUGH_S};
use sim3x_avionics::sensed::{Navigator, Sensed};
use sim3x_avionics::suite::beside::{Beside, BuiltIn};
use sim3x_avionics::suite::fms::{Here, NavigatorView, PlanRequest, Told as Aboard};
use sim3x_avionics::suite::radios::{RadioView, Radios};
use sim3x_lines::{Radio, RadioRequest, Refused, Seconds, SupplyInput};
use sim3x_navigator::Navigator as OwnNavigator;
use sim3x_second_radio::SecondRadio;
use sim3x_standby::StandbyDisplay;
use sim3x_transponder::Transponder;
use sim3x_units::{Supply, SupplyLimits};

use crate::broken::Broken;
use crate::{Fitting, Kept, Told, navigator, second_radio, settings, standby, transponder};

/// A unit works on as few volts, and lives through as long a gap, as the display does. That is
/// assumed: their installation manuals are not at hand.
const LIMITS: SupplyLimits = SupplyLimits {
    least_volts: LEAST_VOLTS,
    rides_through_s: RIDES_THROUGH_S,
};

/// A unit with its own supply.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Fed<U> {
    pub(crate) unit: U,
    supply: Supply,
    /// The display has heard of it since that came on.
    pub(crate) is_known: bool,
}

impl<U> Fed<U> {
    /// `unit` before anybody has told of its supply.
    pub(crate) const fn new(unit: U) -> Self {
        Self {
            unit,
            supply: Supply::Unknown,
            is_known: false,
        }
    }

    /// Whether it has power, now that `supply` is told of it `dt_s` after the last time.
    pub(crate) fn follow(&mut self, supply: SupplyInput, dt_s: f64) -> bool {
        self.supply.follow(supply, dt_s, &LIMITS);
        self.supply.is_feeding()
    }
}

/// The units that an aircraft has beside its display.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Stack {
    pub(crate) navigator: Option<navigator::Own>,
    pub(crate) second_radio: Option<Fed<SecondRadio>>,
    pub(crate) transponder: Option<Fed<Transponder>>,
    pub(crate) standby: Option<Fed<StandbyDisplay>>,
}

impl Stack {
    /// The units of `fitting` with what they have `kept`. What is not known of that is as the
    /// display last had it in `radios`.
    ///
    /// # Errors
    ///
    /// Returns what is wrong with a frequency, a code or a name in `radios` that no unit can
    /// have.
    pub fn new(fitting: &Fitting, kept: &Kept, radios: &Radios) -> Result<Self, Refused> {
        let mut stack = Self::default();
        if let Some(setup) = fitting.navigator {
            let memory = kept.navigator;
            let memory = memory.map_or_else(|| navigator::as_heard(radios), Ok)?;
            stack.navigator = Some(navigator::Own::new(memory, setup));
        }
        if let Some(setup) = fitting.second_radio {
            let memory = kept.second_radio;
            let memory = memory.map_or_else(|| second_radio::as_heard(radios), Ok)?;
            stack.second_radio = Some(Fed::new(SecondRadio::remembered(memory, setup)));
        }
        if let Some(setup) = fitting.transponder {
            let memory = kept.transponder;
            let memory = memory.map_or_else(|| transponder::as_heard(radios), Ok)?;
            stack.transponder = Some(Fed::new(Transponder::new(setup, memory)));
        }
        stack.standby = fitting.standby.map(|setup| {
            let memory = kept.standby.unwrap_or_default();
            Fed::new(StandbyDisplay::new(setup, memory))
        });
        Ok(stack)
    }

    /// What the units keep while they have no power.
    #[must_use]
    pub fn kept(&self) -> Kept {
        Kept {
            navigator: self.navigator().map(OwnNavigator::memory),
            second_radio: self.second_radio().map(SecondRadio::memory),
            transponder: self.transponder().map(Transponder::memory),
            standby: self.standby().map(StandbyDisplay::memory),
        }
    }

    /// The navigator, if the aircraft has one of its own.
    #[must_use]
    pub fn navigator(&self) -> Option<&OwnNavigator> {
        self.navigator.as_ref().map(|own| &own.main.unit)
    }

    /// The same for hands that work it.
    pub fn navigator_mut(&mut self) -> Option<&mut OwnNavigator> {
        self.navigator.as_mut().map(|own| &mut own.main.unit)
    }

    /// The time by which the navigator reminds its crew: that of its own clock, or what the display
    /// was `told` where nobody tells the unit of one.
    pub(crate) fn reminds_by(&self, told: Option<f64>) -> Option<f64> {
        let own = self.navigator().and_then(OwnNavigator::event_clock);
        own.map(Seconds::get).or(told)
    }

    /// The second radio, if the aircraft has one of its own.
    #[must_use]
    pub fn second_radio(&self) -> Option<&SecondRadio> {
        self.second_radio.as_ref().map(|fed| &fed.unit)
    }

    /// The same for hands that work it.
    pub fn second_radio_mut(&mut self) -> Option<&mut SecondRadio> {
        self.second_radio.as_mut().map(|fed| &mut fed.unit)
    }

    /// The transponder, if the aircraft has one of its own.
    #[must_use]
    pub fn transponder(&self) -> Option<&Transponder> {
        self.transponder.as_ref().map(|fed| &fed.unit)
    }

    /// The same for hands that work it.
    pub fn transponder_mut(&mut self) -> Option<&mut Transponder> {
        self.transponder.as_mut().map(|fed| &mut fed.unit)
    }

    /// The standby display, if the aircraft has one of its own.
    #[must_use]
    pub fn standby(&self) -> Option<&StandbyDisplay> {
        self.standby.as_ref().map(|fed| &fed.unit)
    }

    /// The same for hands that work it, and for the display that sets it.
    pub fn standby_mut(&mut self) -> Option<&mut StandbyDisplay> {
        self.standby.as_mut().map(|fed| &mut fed.unit)
    }

    /// The units go on by `dt_s` with what they are `told` and what was `sensed` for the
    /// display, from which `failures` have taken away what they take. What the units say of
    /// themselves then stands in `sensed`.
    pub fn step(&mut self, told: &Told, failures: &Failures, sensed: &mut Sensed, dt_s: f64) {
        let broken = Broken::of(failures, sensed.uptime_s);
        // The transponder has its position from the navigator.
        if let Some(navigator) = &mut self.navigator {
            navigator::step(navigator, told, failures, sensed, dt_s);
        }
        if let Some(radio) = &mut self.second_radio {
            second_radio::step(radio, told, broken, sensed, dt_s);
        }
        if let Some(transponder) = &mut self.transponder {
            transponder::step(transponder, told, broken, sensed, dt_s);
        }
        if let Some(own) = &mut self.standby {
            standby::step(own, told, broken, sensed, dt_s);
        }
    }
}

impl Beside for Stack {
    fn listen(&mut self, heard: &mut RadioView<'_>, sensed: &Sensed, dt_s: f64) {
        match &self.transponder {
            Some(own) => transponder::listen(own, heard, sensed),
            None => BuiltIn.listen(heard, sensed, dt_s),
        }
        if let Some(own) = &self.navigator {
            navigator::listen(own, heard, sensed);
        }
        if let Some(own) = &self.second_radio {
            second_radio::listen(own, heard, sensed);
        }
    }

    fn tune(&mut self, heard: &mut RadioView<'_>, request: RadioRequest) -> Result<(), Refused> {
        match request {
            RadioRequest::Com(radio, _) | RadioRequest::Nav(radio, _) => {
                match (radio, &mut self.navigator, &mut self.second_radio) {
                    (Radio::First, Some(own), _) => navigator::tune(own, heard, request),
                    (Radio::Second, _, Some(own)) => second_radio::tune(own, heard, request),
                    _ => BuiltIn.tune(heard, request),
                }
            }
            RadioRequest::Transponder(asked) => match &mut self.transponder {
                Some(own) => transponder::tune(own, heard, asked),
                None => BuiltIn.tune(heard, request),
            },
        }
    }

    fn guide(&mut self, heard: &mut NavigatorView<'_>, sensed: &Navigator, told: Aboard<'_>) {
        if let Some(own) = &self.navigator {
            settings::told(&own.main.unit, heard);
        }
        let told = Aboard {
            utc_s: self.reminds_by(told.utc_s),
            ..told
        };
        BuiltIn.guide(heard, sensed, told);
    }

    fn ask(
        &mut self,
        heard: &mut NavigatorView<'_>,
        request: PlanRequest<'_>,
        here: Here,
    ) -> Result<(), Refusal> {
        BuiltIn.ask(heard, request, here)?;
        let Some(own) = &mut self.navigator else {
            return Ok(());
        };
        match request {
            PlanRequest::MovePoint(before, point) => {
                own.stored.plans_mut().move_point(before, point);
            }
            PlanRequest::Scale(widest) => settings::choose_scale(&mut own.main.unit, widest),
            _ => {}
        }
        Ok(())
    }

    fn look_up(&mut self, heard: &mut NavigatorView<'_>, db: &dyn NavDb) -> bool {
        let own = self.navigator.as_mut();
        let lost = own.is_some_and(|own| own.stored.plans_mut().look_up_again(heard.flown, db));
        BuiltIn.look_up(heard, db) || lost
    }
}
