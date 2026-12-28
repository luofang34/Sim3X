//! The radio receivers that find the way: two for ranges and landing systems, each with a
//! distance measuring unit tuned along, and one for marker beacons.
//!
//! They hear what the aircraft's own receivers would in the same place, by the simulator's
//! model of the signals' way over the ground.

use sim_navaids::{
    Field, GLIDE_FULL_SCALE_DDM, LOCALIZER_FULL_SCALE_DDM, Listener, MarkerSensitivity,
    NavReceiver, NavaidError, lamps,
};
use sim_rf::RfScene;
use sim3x_avionics::Suite;
use sim3x_avionics::earth::METRES_PER_NM;
use sim3x_avionics::sensed::{NavGuidance, NavSignal};
use sim3x_avionics::suite::nav::{GLIDESLOPE_FULL_DEG, LOCALIZER_FULL_DEG};
use tracing::warn;

/// Longer than the pause between two strokes of any marker's tone, seconds.
const PAUSE_S: f64 = 0.25;

/// One receiver for ranges and landing systems.
#[derive(Debug, Clone, PartialEq, Default)]
struct Nav {
    receiver: NavReceiver,
    /// The signals could not be worked out, and none has been heard since.
    silent: bool,
}

impl Nav {
    /// The station on `khz`. A receiver whose signals cannot be worked out hears nothing.
    fn hear(&mut self, khz: u32, antenna: &Listener, around: RfScene<'_>) -> Option<NavSignal> {
        match signal(&mut self.receiver, khz, antenna, around) {
            Ok(heard) => {
                // Where no station sends nothing is worked out and nothing fails. Only a
                // station tells that the signals are there again.
                self.silent &= heard.is_none();
                heard
            }
            Err(error) => {
                if !self.silent {
                    warn!(khz, %error, "a navigation receiver is silent");
                }
                self.silent = true;
                None
            }
        }
    }
}

/// The receivers.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Receivers {
    nav: [Nav; 2],
    /// What a radio makes of its standby while that is listened to as well.
    standby: Nav,
    /// The marker beacon heard last, and how long its tone has paused.
    marker: Option<(u8, f64)>,
}

impl Receivers {
    /// What each receiver hears on its frequency of `khz` with its antenna at `antenna` in the
    /// world `around` it.
    pub(crate) fn receive(
        &mut self,
        khz: [u32; 2],
        antenna: &Listener,
        around: RfScene<'_>,
    ) -> [Option<NavSignal>; 2] {
        let mut heard = [None, None];
        for ((heard, nav), khz) in heard.iter_mut().zip(&mut self.nav).zip(khz) {
            *heard = nav.hear(khz, antenna, around);
        }
        heard
    }

    /// What the receiver whose standby is listened to as well hears on that, if it is on `khz`.
    pub(crate) fn receive_standby(
        &mut self,
        khz: Option<u32>,
        antenna: &Listener,
        around: RfScene<'_>,
    ) -> Option<NavSignal> {
        let Some(khz) = khz else {
            self.standby = Nav::default();
            return None;
        };
        self.standby.hear(khz, antenna, around)
    }

    /// The marker beacon that `suite`'s receiver hears at `antenna`, `dt_s` seconds after the
    /// last time: 0 outer, 1 middle, 2 inner.
    pub(crate) fn marker(&mut self, suite: &Suite, antenna: &Listener, dt_s: f64) -> Option<u8> {
        let sensitivity = if suite.radios.audio.marker_high {
            MarkerSensitivity::High
        } else {
            MarkerSensitivity::Low
        };
        let tone = lamps(antenna, sensitivity);
        let sounding = (0_u8..)
            .zip([tone.outer, tone.middle, tone.inner])
            .find_map(|(beacon, sounds)| sounds.then_some(beacon));
        self.marker = match (sounding, self.marker) {
            (Some(beacon), _) => Some((beacon, 0.0)),
            (None, Some((beacon, paused_s))) if paused_s + dt_s < PAUSE_S => {
                Some((beacon, paused_s + dt_s))
            }
            (None, _) => None,
        };
        self.marker.map(|(beacon, _)| beacon)
    }
}

/// What `receiver` makes of the station on `khz`.
fn signal(
    receiver: &mut NavReceiver,
    khz: u32,
    antenna: &Listener,
    around: RfScene<'_>,
) -> Result<Option<NavSignal>, NavaidError> {
    let Some(heard) = receiver.listen(khz, antenna, around)? else {
        return Ok(None);
    };
    let distance = receiver.range(khz, antenna, around)?;
    Ok(Some(NavSignal {
        khz: heard.khz,
        ident: String::from_utf8_lossy(&heard.ident)
            .trim_matches(|c: char| c == '\0' || c.is_whitespace())
            .to_owned(),
        guidance: guidance(heard.field),
        dme_nm: distance.map(|distance| distance.slant_m / METRES_PER_NM),
    }))
}

/// The course measured, in the avionics' terms. A landing system tells how far off the beam
/// the aircraft is by the depth of its tones alone. The avionics have it in degrees of a
/// beam as wide as their scale, so full scale here is full scale there.
fn guidance(field: Field) -> NavGuidance {
    match field {
        Field::Vor { radial_deg } => NavGuidance::Vor { radial_deg },
        Field::Localizer {
            course_deg,
            ddm,
            glide_ddm,
        } => NavGuidance::Localizer {
            course_deg,
            right_deg: ddm / LOCALIZER_FULL_SCALE_DDM * LOCALIZER_FULL_DEG,
            up_deg: glide_ddm.map(|ddm| ddm / GLIDE_FULL_SCALE_DDM * GLIDESLOPE_FULL_DEG),
        },
    }
}
