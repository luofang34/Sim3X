//! When each message holds.

use super::Message;
use crate::action::Key;
use crate::database::Card;
use crate::home::DescentPhase;
use crate::inputs::{InnerCardFault, SharedPlans};
use crate::navigator::Navigator;
use crate::nearest::AirspaceStatus;
use crate::plan::ParallelLimit;
use crate::position::{Loss, Navigation};
use crate::times::STUCK_S;
use crate::units::NavAngle;

impl Navigator {
    /// Whether the cause of `message` is there now.
    pub(crate) fn has_cause(&self, message: Message) -> bool {
        let (inputs, keys) = (&self.inputs, &self.session.keys);
        let (faults, navigation) = (&inputs.faults, self.session.fix.navigation);
        let angle = self.memory.settings.units.angle;
        match message {
            Message::AngleUser => angle == NavAngle::User,
            Message::AngleTrue => angle == NavAngle::True,
            Message::TalkKeyStuck => self.talk.is_stuck(STUCK_S),
            Message::Flag => faults.flag_output,
            Message::ComWeak => faults.com.is_hot || faults.com.is_low,
            Message::ComInoperative => faults.com.is_silent || !inputs.is_com_fed,
            Message::ComService => faults.com.needs_service,
            Message::ConfigurationModule => faults.configuration,
            Message::Hot => faults.hot,
            Message::Fan => faults.fan,
            Message::CardError => inputs.card == Some(Card::Unreadable),
            Message::CardRemoved => inputs.card.is_none() && self.session.had_card,
            Message::DataLost => self.has_lost_memory,
            Message::Heading => self.setup.has_heading && inputs.heading.is_none(),
            Message::PressureAltitude => {
                self.setup.has_pressure_altitude && inputs.pressure_altitude.is_none()
            }
            Message::GlideslopeFailed => faults.glideslope.is_silent,
            Message::GlideslopeService => faults.glideslope.needs_service,
            Message::ErroneousPosition => navigation == Navigation::Lost(Loss::Erroneous),
            Message::TooFewSatellites => navigation == Navigation::Lost(Loss::TooFewSatellites),
            Message::ReceiverFailed => faults.satellites.is_silent,
            Message::ReceiverService => faults.satellites.needs_service,
            Message::ClockBattery => faults.clock_battery,
            Message::SearchingSky => {
                navigation == Navigation::Acquiring && inputs.satellites.searches_long
            }
            Message::Calibration => faults.calibration,
            Message::InnerCardError => faults.inner_card == Some(InnerCardFault::Error),
            Message::InnerCardRemoved => faults.inner_card == Some(InnerCardFault::Missing),
            Message::DirectToStuck => keys.is_stuck(Key::DirectTo),
            Message::HomeStuck => keys.is_stuck(Key::Home),
            Message::SmallKnobStuck => keys.is_stuck(Key::SmallKnob),
            Message::VolumeKnobStuck => keys.is_stuck(Key::VolumeKnob),
            Message::LossOfIntegrity => navigation == Navigation::WithoutIntegrity,
            Message::Variation => inputs.variation.is_unsure,
            Message::NavFailed => faults.nav.is_silent,
            Message::NavService => faults.nav.needs_service,
            Message::ParallelEnds => self.parallel_end().is_some(),
            Message::ParallelLeg => self.parallel_limit() == Some(ParallelLimit::Leg),
            Message::ParallelTurn => self.parallel_limit() == Some(ParallelLimit::Turn),
            Message::ParallelApproach => self.parallel_limit() == Some(ParallelLimit::Approach),
            Message::AirspaceInside => self.has_airspace(AirspaceStatus::Inside),
            Message::AirspaceAheadAndNear => self.has_airspace(AirspaceStatus::AheadAndNear),
            Message::AirspaceAhead => self.has_airspace(AirspaceStatus::Ahead),
            Message::AirspaceNear => self.has_airspace(AirspaceStatus::Near),
            Message::PlansOff => {
                inputs.shared_plans == SharedPlans::Offered
                    && self.setup.takes_plans.is_some()
                    && !self.takes_plans()
            }
            // One that has not been there since power came may still be starting.
            Message::PlansLost => {
                let is_gone = inputs.shared_plans == SharedPlans::Silent;
                is_gone && self.session.had_display && self.takes_plans()
            }
            Message::HoldExpired => self.plan().is_some_and(|plan| plan.is_hold_expired),
            Message::TimerExpired => self.session.timer.has_expired(),
            Message::DescentNear => self.tells_descent(DescentPhase::Near),
            Message::TargetAltitude => self.tells_descent(DescentPhase::Arrived),
        }
    }

    /// Whether one of the airspaces of which the crew has to know stands to the aircraft so.
    fn has_airspace(&self, status: AirspaceStatus) -> bool {
        self.airspaces().any(|near| near.status == status)
    }
}
