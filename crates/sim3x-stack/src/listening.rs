//! Where the receivers listen.

use sim3x_avionics::suite::radios::Radios;
use sim3x_lines::Radio;

use crate::Stack;

/// The frequencies of one radio, kilohertz.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Listening {
    /// The one in use for speech.
    pub com_khz: u32,
    /// The one waiting for speech.
    pub com_standby_khz: u32,
    /// The one in use for navigation.
    pub nav_khz: u32,
    /// The one waiting for navigation, while that is listened to as well.
    pub nav_standby_khz: Option<u32>,
}

impl Stack {
    /// Where the receivers of `radio` listen in an aircraft whose display has `radios`. A unit
    /// of its own is on the frequencies it has itself, whether the display hears of them or not.
    #[must_use]
    pub fn listening(&self, radio: Radio, radios: &Radios) -> Listening {
        let ([com, _], [nav, _]) = (&radios.com, &radios.nav);
        let (com, nav) = match radio {
            Radio::First => {
                if let Some(own) = self.navigator_listens() {
                    return own;
                }
                (com, nav)
            }
            Radio::Second => {
                if let Some(own) = self.second_radio_listens() {
                    return own;
                }
                let ([_, com], [_, nav]) = (&radios.com, &radios.nav);
                (com, nav)
            }
        };
        Listening {
            com_khz: com.active_khz,
            com_standby_khz: com.standby_khz,
            nav_khz: nav.active_khz,
            nav_standby_khz: None,
        }
    }

    /// Its radio for speech goes to the emergency frequency when the rest of the unit is dark.
    fn navigator_listens(&self) -> Option<Listening> {
        let unit = self.navigator()?;
        let radios = unit.memory().radios;
        let com = radios.com.channels;
        Some(Listening {
            com_khz: unit.com_tuned().unwrap_or(com.active).khz(),
            com_standby_khz: com.standby.khz(),
            nav_khz: radios.nav.channels.active.khz(),
            nav_standby_khz: None,
        })
    }

    fn second_radio_listens(&self) -> Option<Listening> {
        let memory = self.second_radio()?.memory();
        let tuning = self.second_radio()?.tuning();
        Some(Listening {
            com_khz: memory.com.channels.active.khz(),
            com_standby_khz: memory.com.channels.standby.khz(),
            nav_khz: memory.nav.channels.active.khz(),
            nav_standby_khz: tuning.and_then(|tuning| Some(tuning.nav_standby?.khz())),
        })
    }
}
