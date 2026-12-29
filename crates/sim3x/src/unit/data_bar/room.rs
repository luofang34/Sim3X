//! How the bar shares its room between the receivers, the audio panel and the fields.

use sim_glass::{PageCaps, Theme, Ui};

use sim3x_avionics::Suite;
use sim3x_avionics::command::TunerId;
use sim3x_avionics::suite::settings::{
    BAR_FIELDS, DataField, FlightField, FuelField, PlaceField, PlanField,
};

use super::super::act::Act;
use super::super::forms;
use super::super::style::bold;

use super::audio::Format;

/// Width of the button that stands in the place of a field: its name is longer than any of
/// theirs.
const EMERGENCY_W: f32 = 74.0;
/// What stays free beside the longer of a field's name and value.
const APART: f32 = 6.0;

/// The widest value a field usually has. The boxes of the bar are placed by it, so that they
/// stay where they are while the value changes.
const fn widest(field: DataField) -> (&'static str, &'static str) {
    const TURN: (&str, &str) = ("000", "°M");
    const TIME: (&str, &str) = ("00:00", "");
    const HEIGHT: (&str, &str) = ("00000", "FT");
    const FUEL: (&str, &str) = ("00.0", "GAL");
    const DEGREES: (&str, &str) = ("-00", "°C");
    match field {
        DataField::Plan(plan) => match plan {
            PlanField::Bearing | PlanField::DesiredTrack | PlanField::CourseToSteer => TURN,
            PlanField::Distance | PlanField::DistanceToDestination => ("00.0", "NM"),
            PlanField::RequiredVerticalSpeed => ("-0000", "FPM"),
            PlanField::RouteSafeAltitude => HEIGHT,
            PlanField::Waypoint => ("VPBRG", ""),
            PlanField::CrossTrack => ("0.00", "NM R"),
            PlanField::ArrivalTime
            | PlanField::ArrivalAtDestination
            | PlanField::TimeEnroute
            | PlanField::TimeToDestination
            | PlanField::TimeToProfile => TIME,
        },
        DataField::Flight(flight) => match flight {
            FlightField::Track => TURN,
            FlightField::AboveGround
            | FlightField::CabinAltitude
            | FlightField::DensityAltitude
            | FlightField::GpsAltitude => HEIGHT,
            FlightField::CarbonMonoxide => ("000", ""),
            FlightField::ClimbPercent => ("-00.0", "%"),
            FlightField::ClimbPerMile => ("-000", "FT/NM"),
            FlightField::FlightLevel => ("FL000", ""),
            FlightField::Load => ("+0.0", "G"),
            FlightField::GlideRatio => ("000.0", ":1"),
            FlightField::GroundSpeed => ("000", "KT"),
            FlightField::Mach => ("0.00", "M"),
            FlightField::StandardDeviation
            | FlightField::AirTemperature
            | FlightField::RamTemperature => DEGREES,
            FlightField::VerticalSpeed => ("-0000", "FPM"),
        },
        DataField::Fuel(fuel) => match fuel {
            FuelField::Economy => ("00.0", "MPG"),
            FuelField::Flow => ("00.0", "GPH"),
            FuelField::OverDestination | FuelField::Remaining | FuelField::Used => FUEL,
            FuelField::Endurance | FuelField::FlightTime | FuelField::TankTimer => TIME,
        },
        DataField::Place(place) => match place {
            PlaceField::SafeAltitude | PlaceField::Accuracy => HEIGHT,
            PlaceField::ReportedAltimeter => ("00.00", "IN"),
            PlaceField::ReportedWind => ("000°/00", "KT"),
            PlaceField::ReportedHumidity => ("000", "%"),
            PlaceField::ReportedDewPoint | PlaceField::ReportedTemperature => DEGREES,
            PlaceField::Local
            | PlaceField::Universal
            | PlaceField::Sunrise
            | PlaceField::Sunset => TIME,
        },
        DataField::Emergency => ("", ""),
    }
}

/// A field that is asked for.
#[derive(Clone, Copy)]
pub(super) struct Asked {
    /// Its place in the setup.
    pub(super) place: usize,
    /// What it tells.
    pub(super) field: DataField,
    /// The least width it stands in.
    pub(super) wide: f32,
}

/// What stands between the communication radios beside the transponder and the timer.
pub(super) struct Shares {
    /// Which navigation receivers have their box.
    pub(super) receivers: [bool; 2],
    /// How much of the audio panel there is; nothing of one that is not worked here.
    pub(super) format: Option<Format>,
    /// The fields, of which the last may still find no room.
    pub(super) fields: Vec<Asked>,
}

/// The boxes that may stand on the bar together, the most of them first.
const BOXES: [[bool; 2]; 4] = [[true, true], [true, false], [false, true], [false, false]];

/// Whether there is a navigation receiver at the index that the display knows of.
fn stands(suite: &Suite, index: u8) -> bool {
    index < suite.aircraft.nav_receivers && !suite.sensed.units.is_unheard(TunerId::Nav(index))
}

/// Whether that receiver has something to tell the crew.
pub(super) fn has_to_tell(suite: &Suite, index: u8) -> bool {
    let fault = suite.sensed.units.nav.get(usize::from(index));
    stands(suite, index) && fault.is_some_and(Option::is_some)
}

/// How much of the audio panel `left` pixels hold. One that is not worked at the display has
/// nothing there.
fn audio(suite: &Suite, left: f32) -> Option<Format> {
    if !suite.aircraft.fitted.audio_panel.is_worked_at_display() {
        return None;
    }
    let largest = if suite.aircraft.com_radios == 1 {
        Format::Plain
    } else if suite.settings.data_bar.audio_minimized {
        Format::Minimized
    } else {
        Format::Normal
    };
    Some(Format::fitting(largest, left))
}

/// Shares `free` pixels. As many fields as were set up come first, then the receivers; the
/// audio panel gets smaller before a receiver goes, since its window has all of it. A
/// receiver with something to tell the crew has its box whatever was set up, because the
/// message stands nowhere else on the bar: the last of the fields give way to it, but never
/// the button for an emergency.
pub(super) fn shared(ui: &mut Ui<'_, '_, Act>, suite: &Suite, free: f32, radio_w: f32) -> Shares {
    let told = [0, 1].map(|index| has_to_tell(suite, index));
    let mut fields = asked(ui, suite);
    loop {
        let left = free - fields.iter().map(|asked| asked.wide).sum::<f32>();
        let mut may_stand = BOXES.into_iter().filter(|boxes| {
            let allowed = |index: u8, there: bool, told: bool| {
                if there { stands(suite, index) } else { !told }
            };
            let ([one, other], [one_told, other_told]) = (*boxes, told);
            allowed(0, one, one_told) && allowed(1, other, other_told)
        });
        let fits = may_stand.find_map(|receivers| {
            let left = left - boxes_w(receivers, radio_w);
            let format = audio(suite, left);
            (format.map_or(0.0, Format::width) <= left).then_some((receivers, format))
        });
        if let Some((receivers, format)) = fits {
            return Shares {
                receivers,
                format,
                fields,
            };
        }
        let gives_way = |asked: &Asked| asked.field != DataField::Emergency;
        match fields.iter().rposition(gives_way) {
            Some(last) if told != [false; 2] => {
                fields.remove(last);
            }
            _ => {
                return Shares {
                    receivers: told,
                    format: audio(suite, left - boxes_w(told, radio_w)),
                    fields,
                };
            }
        }
    }
}

/// How wide the boxes of `receivers` are together.
fn boxes_w(receivers: [bool; 2], radio_w: f32) -> f32 {
    let there = receivers.into_iter().filter(|there| *there);
    there.map(|_| radio_w).sum()
}

/// The fields that are asked for: as many as there are, and no more than was set up.
fn asked(ui: &mut Ui<'_, '_, Act>, suite: &Suite) -> Vec<Asked> {
    let setup = &suite.settings.data_bar;
    let most = setup.most_fields.min(BAR_FIELDS);
    let chosen = setup.fields.iter().take(most.into()).enumerate();
    chosen
        .map(|(place, field)| Asked {
            place,
            field: *field,
            wide: needed(ui, *field),
        })
        .collect()
}

/// The least width `field` stands in.
fn needed(ui: &mut Ui<'_, '_, Act>, field: DataField) -> f32 {
    if field == DataField::Emergency {
        return EMERGENCY_W;
    }
    let name = bold(PageCaps::LABEL, Theme::WHITE);
    let name = ui.canvas.width(name, field.label());
    let value = bold(PageCaps::VALUE, Theme::WHITE);
    let value = forms::measured_width(ui, value, widest(field));
    name.max(value) + APART
}
