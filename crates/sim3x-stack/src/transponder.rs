//! The transponder and the display.

use sim3x_avionics::sensed::Sensed;
use sim3x_avionics::sensed::failures::Failure;
use sim3x_avionics::sensed::units::TransponderFault;
use sim3x_avionics::suite::radios::{RadioView, Radios};
use sim3x_lines::{Code, FlightId, PressureAltitude, Refused, ToTransponder, TransponderRequest};
use sim3x_transponder::{FlightSigns, Inputs, Memory, Order, PageMemory, Place, Transponder};

use crate::Told;
use crate::broken::{Broken, silence};
use crate::heard;
use crate::light::light;
use crate::stack::Fed;

/// What it is taken to have kept where the display last had it in `radios`.
pub(crate) fn as_heard(radios: &Radios) -> Result<Memory, Refused> {
    let last = &radios.transponder;
    Ok(Memory {
        code: Code::new(last.code)?,
        before_visual: Code::new(last.before_vfr)?,
        mode: last.mode.into(),
        flight_id: FlightId::new(&last.flight_id)?,
        broadcasts: last.broadcasts,
        is_off_by_key: false,
        pages: PageMemory::NEW,
    })
}

/// Whether what it says does not reach the display, or the other way round.
fn is_cut_off(sensed: &Sensed) -> bool {
    sensed.units.transponder == Some(TransponderFault::Silent)
}

/// Gives it what reaches it, and tells the display's readings if it says nothing.
pub(crate) fn step(
    own: &mut Fed<Transponder>,
    told: &Told,
    broken: Broken,
    sensed: &mut Sensed,
    dt_s: f64,
) {
    let has_power = own.follow(told.feeds.transponder, dt_s) && !broken.transponder_power;
    let measured = sensed
        .air
        .and_then(|air| PressureAltitude::new(air.pressure_alt_ft).ok());
    let place = if sensed.on_ground {
        Place::Ground
    } else {
        Place::Air
    };
    let fix = sensed.navigator.fix.as_ref();
    let inputs = Inputs {
        is_fed: has_power,
        display: (!is_cut_off(sensed)).then_some(ToTransponder {
            pressure_altitude: measured,
        }),
        position: fix.and_then(|fix| heard::position(fix, sensed.utc_s)),
        flight: FlightSigns {
            reported: Some(place),
            ..FlightSigns::NONE
        },
        has_answered: sensed.units.replying && !broken.replies,
        hears_station: sensed.data_link.uplink,
        cockpit_light: light(sensed),
        outside_air_c: (!is_cut_off(sensed))
            .then_some(sensed.air.and_then(|air| air.oat_c))
            .flatten(),
        clear_is_down: told.clear_is_down,
    };
    own.unit.step(&inputs, dt_s);
    if !own.unit.is_on() {
        silence(sensed, [Failure::TransponderPower]);
    }
}

/// Brings `heard` to what it says over its line, as long as `sensed` has that whole.
pub(crate) fn listen(own: &Fed<Transponder>, heard: &mut RadioView<'_>, sensed: &Sensed) {
    if !is_cut_off(sensed) {
        tell(&own.unit, heard);
    }
}

fn tell(unit: &Transponder, heard: &mut RadioView<'_>) {
    if let Some(state) = unit.state() {
        heard.hear_transponder(&state);
    }
}

/// Has it do `request`, and brings `heard` to what it says of that.
pub(crate) fn tune(
    own: &mut Fed<Transponder>,
    heard: &mut RadioView<'_>,
    request: TransponderRequest,
) -> Result<(), Refused> {
    own.unit.work(Order::Line(request))?;
    tell(&own.unit, heard);
    Ok(())
}
