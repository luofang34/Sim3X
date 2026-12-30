//! What still holds of that which was given to be heard once.

use super::Suite;
use super::alerts::{AlertLevel, Sound};

impl Suite {
    /// The sounds whose causes hold now, as they would be given now. Whoever could not play one
    /// at its time plays it later only if it is among them.
    ///
    /// What passes in a moment, as a height does, is not: told later it would be wrong. Nor are
    /// the alerts of the ground, which are given again for as long as they stand.
    pub fn standing(&self) -> impl Iterator<Item = Sound> + '_ {
        let unseen = self.alerts.messages.iter().any(|message| !message.seen);
        let warned = self
            .alerts
            .crew
            .iter()
            .any(|alert| alert.level == AlertLevel::Warning && !alert.acknowledged);
        let speaks = self.sensed.autopilot_speaks();
        let afcs = self.afcs.shown();
        let causes = [
            (speaks && afcs.speed.beyond.is_some(), Sound::Airspeed),
            (warned, Sound::Warning),
            (self.hazards.tells_of_traffic(), Sound::Traffic),
            (self.hazards.lacks_traffic(), Sound::TrafficLost),
            (self.alerts.altitude.is_told(), Sound::Altitude),
            (afcs.yaw_undamped.is_some(), Sound::YawDamper),
            (speaks && afcs.is_engaged, Sound::EngagingAutopilot),
            (unseen, Sound::Chime),
        ];
        let causes = causes.into_iter().filter(|(holds, _)| *holds);
        let of_a_glide = self.standing_of_glide().into_iter().flatten();
        causes.map(|(_, sound)| sound).chain(of_a_glide)
    }
}
